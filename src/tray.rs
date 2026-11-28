//! StatusNotifierItem (system tray) icon for spotifyd.
//!
//! Shows the playback state as an icon in any SNI host (swaybar, waybar,
//! KDE, ...) and lets the user control playback without a GUI client:
//!
//! - left click: play / pause
//! - middle click: next track
//! - vertical scroll: volume up / down
//! - horizontal scroll: previous / next track
//! - menu (hosts that render dbusmenu, e.g. waybar): track info and controls
//!
//! swaybar does not render tooltips or dbusmenu menus, so the click and
//! scroll bindings above are the main interface there.

use std::sync::Arc;

use ksni::{Icon, MenuItem, Orientation, Status, ToolTip, TrayMethods, menu::StandardItem};
use librespot_connect::Spirc;
use librespot_metadata::audio::{AudioItem, UniqueFields};
use librespot_playback::player::PlayerEvent;
use log::{debug, warn};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PlayState {
    #[default]
    Idle,
    Playing,
    Paused,
}

enum TrayMsg {
    Session(Option<Arc<Spirc>>),
    Event(PlayerEvent),
}

/// Cheap, non-async handle used by the main loop to feed the tray.
pub(crate) struct TrayHandle {
    tx: UnboundedSender<TrayMsg>,
}

impl TrayHandle {
    /// Spawns the tray icon on the session bus. If the bus or the
    /// StatusNotifierWatcher is unavailable, a warning is logged and all
    /// further updates are silently dropped.
    pub(crate) fn spawn(device_name: String) -> Self {
        let (tx, mut rx) = unbounded_channel::<TrayMsg>();
        tokio::spawn(async move {
            let tray = SpotifydTray {
                device_name,
                ..Default::default()
            };
            // The bar may start after us (or restart): register whenever a
            // watcher shows up instead of failing at startup.
            let handle = match tray.assume_sni_available(true).spawn().await {
                Ok(handle) => handle,
                Err(err) => {
                    warn!("tray icon unavailable: {err}");
                    return;
                }
            };
            while let Some(msg) = rx.recv().await {
                if handle.update(|tray| tray.apply(msg)).await.is_none() {
                    break;
                }
            }
            handle.shutdown().await;
        });
        Self { tx }
    }

    pub(crate) fn set_spirc(&self, spirc: Option<Arc<Spirc>>) {
        let _ = self.tx.send(TrayMsg::Session(spirc));
    }

    pub(crate) fn player_event(&self, event: PlayerEvent) {
        let _ = self.tx.send(TrayMsg::Event(event));
    }
}

#[derive(Default)]
struct SpotifydTray {
    device_name: String,
    spirc: Option<Arc<Spirc>>,
    state: PlayState,
    track: Option<String>,
    artist: Option<String>,
    volume_pct: Option<u8>,
}

impl SpotifydTray {
    fn apply(&mut self, msg: TrayMsg) {
        match msg {
            TrayMsg::Session(spirc) => {
                if spirc.is_none() {
                    self.state = PlayState::Idle;
                    self.track = None;
                    self.artist = None;
                }
                self.spirc = spirc;
            }
            TrayMsg::Event(event) => match event {
                PlayerEvent::Playing { .. } => self.state = PlayState::Playing,
                PlayerEvent::Paused { .. } => self.state = PlayState::Paused,
                PlayerEvent::Stopped { .. } => {
                    self.state = PlayState::Idle;
                    self.track = None;
                    self.artist = None;
                }
                PlayerEvent::TrackChanged { audio_item } => {
                    self.track = Some(audio_item.name.clone());
                    self.artist = artist_line(&audio_item);
                }
                PlayerEvent::VolumeChanged { volume } => {
                    self.volume_pct = Some(((u32::from(volume) * 100 + 32767) / 65535) as u8);
                }
                _ => {}
            },
        }
    }

    fn now_playing(&self) -> Option<String> {
        match (&self.artist, &self.track) {
            (Some(artist), Some(track)) if !artist.is_empty() => {
                Some(format!("{artist} – {track}"))
            }
            (_, Some(track)) => Some(track.clone()),
            _ => None,
        }
    }

    fn with_spirc(&self, what: &str, f: impl FnOnce(&Spirc) -> Result<(), librespot_core::Error>) {
        match &self.spirc {
            Some(spirc) => {
                if let Err(err) = f(spirc) {
                    warn!("tray: {what} failed: {err}");
                }
            }
            None => debug!("tray: {what} ignored, no active session"),
        }
    }
}

fn artist_line(item: &AudioItem) -> Option<String> {
    match &item.unique_fields {
        UniqueFields::Track { artists, .. } => Some(
            artists
                .iter()
                .map(|artist| artist.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        UniqueFields::Episode { show_name, .. } => Some(show_name.clone()),
        UniqueFields::Local { artists, .. } => artists.clone(),
    }
}

impl ksni::Tray for SpotifydTray {
    fn id(&self) -> String {
        "spotifyd".into()
    }

    fn title(&self) -> String {
        match self.now_playing() {
            Some(np) => format!("{}: {np}", self.device_name),
            None => self.device_name.clone(),
        }
    }

    fn status(&self) -> Status {
        Status::Active
    }

    // Drawn in-process so the icon does not depend on the host's icon theme
    // (swaybar only searches hicolor unless `icon_theme` is configured).
    fn icon_pixmap(&self) -> Vec<Icon> {
        ICON_SIZES
            .iter()
            .map(|&size| render_icon(self.state, size))
            .collect()
    }

    fn tool_tip(&self) -> ToolTip {
        let state = match self.state {
            PlayState::Playing => "Playing",
            PlayState::Paused => "Paused",
            PlayState::Idle => "Idle",
        };
        let mut description = state.to_string();
        if let Some(np) = self.now_playing() {
            description = format!("{np}\n{description}");
        }
        if let Some(vol) = self.volume_pct {
            description.push_str(&format!(" · volume {vol}%"));
        }
        ToolTip {
            title: format!("spotifyd ({})", self.device_name),
            description,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.with_spirc("play/pause", Spirc::play_pause);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.with_spirc("next", Spirc::next);
    }

    fn scroll(&mut self, delta: i32, orientation: Orientation) {
        // swaybar sends negative deltas for scroll up / left.
        match (orientation, delta < 0) {
            (Orientation::Vertical, true) => self.with_spirc("volume up", Spirc::volume_up),
            (Orientation::Vertical, false) => self.with_spirc("volume down", Spirc::volume_down),
            (Orientation::Horizontal, true) => self.with_spirc("previous", Spirc::prev),
            (Orientation::Horizontal, false) => self.with_spirc("next", Spirc::next),
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let header = self
            .now_playing()
            .unwrap_or_else(|| format!("{} (idle)", self.device_name));
        let toggle = if self.state == PlayState::Playing {
            ("Pause", "media-playback-pause")
        } else {
            ("Play", "media-playback-start")
        };
        let connected = self.spirc.is_some();
        vec![
            StandardItem {
                label: header,
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: toggle.0.into(),
                icon_name: toggle.1.into(),
                enabled: connected,
                activate: Box::new(|t: &mut Self| t.with_spirc("play/pause", Spirc::play_pause)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Next".into(),
                icon_name: "media-skip-forward".into(),
                enabled: connected,
                activate: Box::new(|t: &mut Self| t.with_spirc("next", Spirc::next)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Previous".into(),
                icon_name: "media-skip-backward".into(),
                enabled: connected,
                activate: Box::new(|t: &mut Self| t.with_spirc("previous", Spirc::prev)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

const ICON_SIZES: [i32; 3] = [22, 32, 64];
const SUPERSAMPLE: i32 = 4;
const GREEN: [u8; 3] = [0x1d, 0xb9, 0x54];
const GREY: [u8; 3] = [0x6a, 0x6a, 0x6a];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// Renders the state icon as ARGB32 (network byte order), as SNI expects.
/// Shapes are defined in unit coordinates and anti-aliased by supersampling.
fn render_icon(state: PlayState, size: i32) -> Icon {
    let background = if state == PlayState::Idle {
        GREY
    } else {
        GREEN
    };
    let glyph = |x: f32, y: f32| -> bool {
        match state {
            PlayState::Playing => in_triangle(x, y, (0.39, 0.28), (0.39, 0.72), (0.75, 0.5)),
            PlayState::Paused => {
                in_rect(x, y, 0.33, 0.28, 0.45, 0.72) || in_rect(x, y, 0.55, 0.28, 0.67, 0.72)
            }
            // eighth note: head, stem, flag
            PlayState::Idle => {
                let (dx, dy) = ((x - 0.43) / 0.12, (y - 0.66) / 0.09);
                dx * dx + dy * dy <= 1.0
                    || in_rect(x, y, 0.51, 0.25, 0.56, 0.66)
                    || in_rect(x, y, 0.51, 0.25, 0.69, 0.33)
            }
        }
    };

    let samples = (SUPERSAMPLE * SUPERSAMPLE) as f32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut bg_hits, mut fg_hits) = (0u32, 0u32);
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let x = (px as f32 + (sx as f32 + 0.5) / SUPERSAMPLE as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SUPERSAMPLE as f32) / size as f32;
                    let (cx, cy) = (x - 0.5, y - 0.5);
                    if cx * cx + cy * cy <= 0.48 * 0.48 {
                        if glyph(x, y) {
                            fg_hits += 1;
                        } else {
                            bg_hits += 1;
                        }
                    }
                }
            }
            let covered = (bg_hits + fg_hits) as f32;
            if covered == 0.0 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let mix = |c: usize| {
                ((background[c] as f32 * bg_hits as f32 + WHITE[c] as f32 * fg_hits as f32)
                    / covered)
                    .round() as u8
            };
            let alpha = (covered / samples * 255.0).round() as u8;
            data.extend_from_slice(&[alpha, mix(0), mix(1), mix(2)]);
        }
    }
    Icon {
        width: size,
        height: size,
        data,
    }
}

fn in_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn in_triangle(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let side = |p: (f32, f32), q: (f32, f32)| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
    let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_have_expected_size_and_transparent_corners() {
        for state in [PlayState::Idle, PlayState::Playing, PlayState::Paused] {
            for size in ICON_SIZES {
                let icon = render_icon(state, size);
                assert_eq!(icon.data.len(), (size * size * 4) as usize);
                assert_eq!(icon.data[0], 0, "top-left corner must be transparent");
                let center = ((size / 2) * size + size / 2) as usize * 4;
                assert_eq!(icon.data[center], 255, "center must be opaque");
            }
        }
    }
}
