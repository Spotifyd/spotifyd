# Other settings

## Appearance

You can customize, how your device is displayed in clients with `--device-name` / `device_name` and `--device-type` / `device_type` options.

## Caching

You can enable audio data caching by setting a `--cache-path` / `cache_path` and limit its size with `--max-cache-size` / `max_cache_size`.

## Daemon logging

On Unix, the daemon logs to syslog by default. If your system has no syslog service, start it with `spotifyd --no-syslog` to run without daemon logs. Use `spotifyd --no-daemon` instead to see logs in the terminal.

## MPRIS

On linux desktop systems, you can enable `--use-mpris` / `use_mpris` (if your version has enabled that feature). This will give your desktop environment or tools like `playerctl` the option to display information about and control `spotifyd`.
