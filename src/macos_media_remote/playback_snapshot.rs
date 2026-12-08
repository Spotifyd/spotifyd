use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(crate) struct PlaybackSnapshot {
    pub(crate) is_playing: bool,
    /// Track position as of `captured_at`. For a playing track this is
    /// extrapolated forward by elapsed wall-clock time in
    /// `extrapolated_position`; for a paused track it's used as-is, since
    /// position doesn't advance.
    pub(crate) position: Duration,
    pub(crate) captured_at: Instant,
}

impl PlaybackSnapshot {
    /// Current track position, extrapolated forward by elapsed wall-clock
    /// time if playing. Paused snapshots don't advance.
    pub(crate) fn extrapolated_position(&self) -> Duration {
        if self.is_playing {
            self.position + self.captured_at.elapsed()
        } else {
            self.position
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playing_snapshot_extrapolates_position_forward() {
        let captured_at = Instant::now() - Duration::from_millis(500);
        let snapshot = PlaybackSnapshot {
            is_playing: true,
            position: Duration::from_secs(10),
            captured_at,
        };

        let position = snapshot.extrapolated_position();

        assert!(position >= Duration::from_millis(10_500));
    }

    #[test]
    fn paused_snapshot_position_does_not_advance() {
        let snapshot = PlaybackSnapshot {
            is_playing: false,
            position: Duration::from_secs(10),
            captured_at: Instant::now() - Duration::from_secs(5),
        };

        assert_eq!(snapshot.extrapolated_position(), Duration::from_secs(10));
    }
}
