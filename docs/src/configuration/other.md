# Other settings

## Appearance

You can customize, how your device is displayed in clients with `--device-name` / `device_name` and `--device-type` / `device_type` options.

## Caching

You can enable audio data caching by setting a `--cache-path` / `cache_path` and limit its size with `--max-cache-size` / `max_cache_size`.

## MPRIS

On linux desktop systems, you can enable `--use-mpris` / `use_mpris` (if your version has enabled that feature). This will give your desktop environment or tools like `playerctl` the option to display information about and control `spotifyd`.

## Tray icon

If your version was built with the `tray` feature, `spotifyd` shows an icon in any StatusNotifierItem host (e.g. swaybar, waybar, KDE Plasma) that reflects the playback state. Left click toggles play/pause, middle click skips to the next track, vertical scrolling changes the volume and horizontal scrolling skips backward / forward. Hosts that render tray menus additionally show the current track and playback controls. It can be disabled with `--use-tray=false` / `use_tray = false`.
