use cocoa::appkit::{NSApp, NSApplication, NSApplicationActivationPolicyAccessory};

/// Registers this process as a real (backgrounded, dock-less) Cocoa
/// application. Without this, spotifyd is just a bare process making raw
/// `MPNowPlayingInfoCenter` calls -- it can win the Now Playing slot on a
/// cold start when nothing else is claiming it, but macOS's MediaRemote
/// arbitration won't let a non-app process reclaim the slot once it's lost
/// it to a real app (e.g. Music.app, another Spotify Connect client). This
/// must run once, before any other AppKit/MediaRemote call.
pub(crate) fn ensure_nsapplication() {
    unsafe {
        let app = NSApp();
        app.setActivationPolicy_(NSApplicationActivationPolicyAccessory);
    }
}

/// Runs the Cocoa event loop on the calling thread, forever. Must be called
/// from the real OS main thread, after `ensure_nsapplication`. This is what
/// actually keeps spotifyd's Now Playing claim reclaimable -- without a live
/// run loop behind it, `MPNowPlayingInfoCenter` registration is a dead claim
/// macOS won't hand back once another app takes it. All of spotifyd's actual
/// work (tokio runtime, Spotify Connect, playback) runs on a separate thread
/// spawned before this is called; this thread never returns.
pub(crate) fn run_event_loop() -> ! {
    unsafe {
        let app = NSApp();
        app.run();
    }
    unreachable!("NSApplication::run never returns")
}
