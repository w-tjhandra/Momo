# Momo

**Ultra-fast cross-platform Rust system monitor for Windows, KDE Plasma 6, and any Linux DE/WM.**

Momo keeps KVitals' lightweight aesthetic, customizable metrics, accordion popup, click-to-pin controls, threshold colors, and profiles — powered by one shared Rust core (`momo-core`) with zero-syscall on-demand sensor gating.

The Living Notch embeds Nunito for labels and animated mood titles, and Manrope with equal-width digits for readings and the clock. Changing values won't push adjacent labels around. No font installation is required. Both families are distributed under the SIL Open Font License 1.1 (see `crates/momo-app/fonts/` or `licenses/` in release archives).

## Supported Platforms & Frontends

| Platform / DE | How to run |
|---|---|
| **KDE Plasma 6** | Native panel widget (`plasmoid/` + `qml-plugin/`) |
| **Any Linux DE / WM** (GNOME, XFCE, Hyprland, Sway, i3, Cinnamon, COSMIC) | Living Notch / floating monitor + tray (`momo-app`) **or** bar integrations (`momo waybar`, `momo bar`, `momo stream`) |
| **Windows 10 / 11** | **Living Notch** + floating mode + system tray icon (`momo-app.exe`) + CLI (`momo.exe`) |

## Project Structure

```text
Momo/
├── Cargo.toml                  # Rust workspace
├── crates/
│   ├── momo-core/              # Cross-platform engine (Linux /proc+/sys, Windows Win32/PDH/NVML)
│   ├── momo-ffi/               # C-ABI staticlib (libmomo_ffi.a)
│   ├── momo-cli/               # CLI & bar streaming binary (momo)
│   └── momo-app/               # Standalone GUI + tray app (egui/eframe, Linux & Windows)
├── qml-plugin/                 # Qt6 QML extension plugin (org.momo.monitor 1.0)
├── plasmoid/                   # KDE Plasma 6 widget (org.kde.plasma.momo)
├── integrations/               # Ready-to-use configs (Waybar, Polybar, XFCE GenMon, .desktop)
├── .github/workflows/ci.yml    # Automated Linux + Windows build & test CI
├── install.sh
└── uninstall.sh
```

## Build & Install

### KDE Plasma 6 (widget + CLI + standalone app)

```bash
bash install.sh            # User-local install
bash install.sh --system   # Immediate availability without relogin (sudo)
```

### Other Linux DEs / WMs (CLI + standalone `momo-app` only, no Qt6/KDE needed)

```bash
bash install.sh --app-only
```

Launch **Momo System Monitor** from the applications menu, not a terminal. The installer writes an absolute executable path, so the desktop does not need `~/.local/bin` on its PATH. For a portable build, run `mkdir -p ~/.local/share/applications` then `./momo-app --print-desktop-entry > ~/.local/share/applications/momo-app.desktop` from its permanent location.

**Start automatically (Linux & Windows):** right-click the pill → Settings → General → Start Momo at login. Off by default. Uses the current user's XDG autostart directory on Linux (requires a desktop that processes XDG autostart) or the current user's Run entry on Windows. Extract Windows builds to a permanent folder and double-click `momo-app.exe`. Turn the option off before moving or deleting a portable build. Quit ends the current session without disabling login startup.

For panel integrations, check `integrations/` for **Waybar**, **Polybar**, and **XFCE GenMon** snippets.

### Windows 10 / 11

On Windows with Rust installed (or download prebuilt binaries from GitHub Releases / Actions artifacts):

```powershell
cargo build --release --workspace
.\target\release\momo-app.exe
```

## Momo Living Notch

`momo-app` now opens as a black pill centered seven logical pixels below the top of the primary screen. The Windows taskbar overlay has been removed. Click the readings or song to expand the pill; click the face, mood title or minus button to collapse. Escape closes the card too. **Pin open** keeps the card expanded when focus moves elsewhere. **Settings → General → Always on top** keeps both the pill and card above normal windows by default. The choice survives restarts. On X11/XWayland, Momo restores a lost keep-above hint without requesting keyboard focus. Exclusive fullscreen windows and compositor policies may still take precedence. Right-click the pill for Settings. General controls the notch, desktop integration and previews; System contains polling and memory settings. Metrics, Thresholds and Profiles retain their own tabs. Each panel sizes to its contents and scrolls on smaller displays.

- **Widget mode** is on by default. Momo requests no taskbar or pager entry on X11/XWayland and asks KDE KWin to exclude it from Alt+Tab. Other switchers may ignore these hints. Windows uses a tool window; restart Momo after changing this option on Windows. A native Wayland compositor or custom dock may require its own window rule. This does not remove the launcher or unpin existing shortcuts. Use the tray menu to show/hide Momo or open Settings. To exit, right-click the island, select **Quit Momo**, then **Confirm quit**. The tray has no Quit item. Linux needs a StatusNotifier host for tray access.
- **Show desktop notifications** is off by default, independent of mascot speech and charging. Preview works without connecting to notification services. With the option enabled, new notifications briefly expand the compact pill for 3.5 seconds. Outside fullscreen, click to dismiss only the Momo banner. Bursts share a counter. Alerts do not open a hidden window or interrupt Settings, the expanded card or a charging pop.
- **Privacy and compatibility:** Linux requests a filtered session-bus monitor for freedesktop Notify calls. The bus delivers the call including its payload; Momo reads only the app-name argument. Native notification suppression (including Do Not Disturb) may not suppress these calls. Windows requests UserNotificationListener access and displays a generic Windows label, not message text. The portable EXE may lack the required package identity or capability; check the status under Notifications. No bypass is attempted. Momo does not save notification history, replace the notification daemon, or dismiss native notifications.

- By default the pill shows one reading from each of the first three available panel groups, usually CPU, RAM and temperature. Star individual sensors in the accordion to show those instead. Unstar them to restore the summary.
- The card plots CPU, RAM, peak GPU utilization and combined network throughput over the last minute. It keeps at most one sample per second, using the configured sensor interval (not the animation frame rate). The network bar is relative to the recent peak; missing samples are not interpolated as zero. Use **Rescan**, **Monitor** or the profile selector without leaving the card.
- The pill compresses on press, then springs open. Width and height settle separately. The header, charts and sensor rows appear in sequence. Numeric transitions and scrolling plots are visual only: alerts use the unmodified telemetry. Rendering speeds up during interaction and slows down at rest without changing the configured polling interval.
- **Settings → Style**: choose **Cute** (original face, petting and optional speech), **Cool** (reactive visor without hearts or chatter), or **Minimal** (a status indicator without idle character animation). Click the Cool or Minimal icon to expand. The choice applies immediately and is saved as `persona`. Old configs default to Cute. Turning off Show Momo hides the icon without forgetting the selected style. Changing style leaves sensor thresholds, notification settings and polling alone.
- **Pet Momo** by clicking its face in the compact pill. Hearts float up without opening the card. A click on the expanded face still collapses it. **Settings → General → Speech bubbles** toggles short contextual messages. Automatic remarks have a 60-second cooldown. Petting is an explicit interaction, not an automatic notification.
- **Idle sleep**: when calm, in compact mode, and not playing detected media, Momo naps after 90 seconds of inactivity. Mouse or keyboard activity wakes it. Set `sleep_after_secs` to `0` to disable sleep, then restart. Momo reads idle duration or notifications only (Wayland `ext-idle-notify`, X11 Screen Saver, Windows last-input time). Unsupported desktops keep Momo awake.
- **Smart alerts**: open System to see the strongest CPU, GPU or system temperature/load alert, its reading and its configured limit. Critical alerts win over warnings. When the trigger disappears, Last alert keeps the last reading visible for six seconds; missing data does not imply recovery. No extra desktop notifications or disk history.
- **Battery saver** (Settings → System, off by default) slows background animation without changing sensor polling or thresholds. Direct interactions still use the fast refresh path.
- **One island per session**: launching the app again with the same config directory and desktop session exits the second copy. The OS releases the lock on exit or crash. Leave the lock file in place.
- **Config recovery**: if Momo cannot parse `config.json`, it starts with defaults. On the next save it preserves the original bytes in `config.json.corrupt` (numbered if needed) before replacing the config.
- Nighttime (23:00–05:00 local) makes yawns more likely. Winks and sneezes join the idle gestures. Music adds a sideways sway to the head nod. Temperature and battery alerts take priority over decorative reactions.
- Momo is drawn with vector shapes. Its gaze leads the head tilt, and idle gestures include occasional double blinks, ear flicks and yawns. It blinks, breathes, smiles on hover and follows the pointer inside the window. CPU load from 40% looks busy; configured CPU, GPU and temperature warnings take priority, with a pulsing amber or critical red border. Discharging below 20% makes Momo sleepy. A transition to charging shows a 2.5-second celebration; wattage appears only when the battery reports it, not as an estimate of the adapter rating.
- In **Settings → General**, choose **Floating** to drag the pill or the card title. `--floating` starts in this mode; `--minimized` starts in the tray. **Hide over fullscreen apps** (General, on by default) hides Momo when the foreground game or video is fullscreen on the primary display. This is separate from manually hiding via the tray. With notifications enabled, a transient click-through banner can appear during fullscreen and then disappear. Momo returns when fullscreen ends. Manually hiding Momo stops its listener. Windows checks foreground bounds; X11 checks EWMH fullscreen state, and KDE Plasma also reports native Wayland windows through its window-management protocol when available. Native Wayland apps outside Plasma may not expose their fullscreen state. Exclusive games and compositor policies can prevent overlays.
- Linux prefers X11 or XWayland for absolute placement. Desktop panels and tiling rules may adjust the requested position. On native Wayland the compositor controls placement and stacking; use its window rules if necessary. Tray actions require a StatusNotifier host.

The standalone app reads these optional keys from the shared `config.json` (defaults shown). Older files, including those with `windows_taskbar_embed`, do not need conversion. The CLI and Plasma widget retain their existing sensor output formats.

```json
{
  "ui_mode": "island",
  "show_mascot": true,
  "persona": "cute",
  "hover_to_expand": false,
  "show_clock": true,
  "compact_music": true,
  "always_on_top": true,
  "widget_mode": true,
  "show_notifications": false,
  "show_lyrics": true,
  "lyrics_offset_ms": 0,
  "speech_bubbles": true,
  "sleep_after_secs": 90,
  "battery_saver": false,
  "auto_hide_fullscreen": true
}
```

`ui_mode` accepts `island` or `floating`.

### Now Playing

Click the pill to open the page matching its current content. Use **← / →** on the focused card, the on-screen chevrons or the **System** and **Music** tabs to slide between pages. System keeps its charts, sensor groups and profile selector. Music has its own wide visualizer, cover, title, transport controls and timeline. The card resizes for each page. With no compatible player, Music displays a waiting message.

**Show Lyrics** on the Music page toggles the synchronized lyrics panel. The active line slides into the center. Standard LRC highlights whole lines; Enhanced LRC highlights individual words with absolute timestamps, e.g. `[00:01.00]<00:01.00>Signal <00:01.60>check`. Momo never guesses word timings. **Lyrics timing** adjusts the display globally in 100 ms steps (±5 s). `+` shows lyrics earlier, `−` later, and Reset returns to zero. This changes `lyrics_offset_ms`, not playback or your files.

Exact filenames win. If none match, Momo checks the local lyrics folder for a unique artist/title match, ignoring case, punctuation, common video suffixes like `(Official Audio)`, and the ` - Topic` channel suffix. Ambiguous matches are skipped. Parsed lyrics stay in memory for the current track. Without matching lyrics or playback position, the visualizer and transport remain available. No account or network access is needed for lyric matching.

The preference is saved as `show_lyrics` (default `true`).

- Linux: uses MPRIS on the session bus. For live levels install `parec` (`libpulse` on Arch or `pulseaudio-utils` on Debian) with PulseAudio or PipeWire-Pulse. Without it the controls still work.
- Windows: uses the current Windows media session and the default audio endpoint peak meter.
- While playing, the pill alternates between the song (7 s) and system readings (5 s). Middle-click to switch immediately. Turn off **Settings → General → Music in compact pill** for a metrics-only pill. Charging still takes priority.
- Momo wears headphones and nods to rising output levels. The bars show recent levels, not frequency bands. Other sounds on the same output can affect them. The meter runs during playback in the expanded card or with compact music enabled. No microphone, recording or uploads.
- Scroll over the playing pill or media row to change **system output volume**, not player volume (3 percentage points per step, capped at 100%; Linux uses `pactl`). Scroll over sensors to browse instead. Click or drag the timeline to seek; dragging commits on release. Streams without seek support remain read-only.
- Covers use local MPRIS artwork on Linux or the Windows session thumbnail. To override, put `Artist - Title.png` or `.jpg` in `covers/` beside `config.json` (same naming as lyrics, up to 5 MiB and 4096 × 4096). No remote artwork downloads. If unavailable, the visualizer keeps its default colors.
- Synced lyrics: put your own UTF-8 `Artist - Title.lrc` in `lyrics/` beside `config.json` (`momo-app --help` shows its location). Match the player’s metadata, using `Title.lrc` if there is no artist. Replace filename characters `/ \ : * ? " < > |` with `_`. Use `[mm:ss.xx]` timestamps, up to 256 KiB per file. Momo detects local edits on the next media refresh. It does not upload files or download lyrics. Spotify and YouTube Music playback metadata does not provide synchronized lyrics through the media sessions used here. When a file is missing the panel shows the expected path. Synchronization requires a player that reports playback position.

## CLI Usage

```bash
momo status          # One-line bar + detailed metrics
momo watch 1000      # Live terminal monitor
momo bar --once      # Single-line output (XFCE GenMon / tmux)
momo bar 2000        # Persistent single-line stream (Polybar)
momo waybar 2000     # Waybar JSON stream (text, tooltip, class)
momo stream 2000     # Newline-delimited JSON stream (Eww, AGS, custom UIs)
momo sensors         # Dump discovered hardware sensors (JSON)
momo bench           # Measure cold discovery + first snapshot + steady-state latency
momo json            # Export formatted compact & popup JSON
momo config-path     # Print shared config.json location
```

Add `--default` to any command to ignore `config.json` and use built-in defaults.

## Shared Configuration

- **Linux:** `$XDG_CONFIG_HOME/momo/config.json` (default `~/.config/momo/config.json`)
- **Windows:** `%APPDATA%\Momo\config.json`
- Profiles are stored alongside `config.json` as `profiles.json`.
- Changes made in `momo-app` persist immediately to disk and apply to `momo` CLI/bar modes.

## Sensor Support Notes

- **Linux:** Full `/proc` & `/sys` (`hwmon`, `drm`, `power_supply`, `thermal`) + `libnvidia-ml.so.1` (runtime-suspended hybrid NVIDIA dGPUs stay asleep in D3cold).
- **Windows:** Native Win32/PDH/IP Helper (`GetSystemTimes`, `CallNtPowerInformation`, `GlobalMemoryStatusEx`, `GetSystemPowerStatus`, `GetIfTable2`, `GetAdaptersAddresses`, `GetDiskFreeSpaceExW`, `GetTickCount64`), `nvml.dll` for NVIDIA GPUs, PDH fallback for non-NVIDIA GPU 3D usage & disk read/write rates, and ACPI thermal zones where exposed. Note: CPU/motherboard/fan temps on Windows require a kernel driver if not exposed by ACPI; unavailable sensors are omitted cleanly.

## Uninstall

```bash
bash uninstall.sh
```

## License

GPL-3.0-or-later