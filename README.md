<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="crates/momo-app/assets/momo-dark.svg">
    <img alt="Momo" width="280" src="crates/momo-app/assets/momo-light.svg">
  </picture>
</h1>

<p align="center">Created by <strong>daemonode</strong> · <a href="https://yapp.ink/daemonode">Support daemonode on Yapp</a></p>

**Momo is a desktop system monitor for Windows 10/11 and Linux.** Keep CPU load, memory use and temperature in a small strip at the top of your screen. Click it to see the last minute of activity, check which sensor crossed a limit, control music or start a focus timer.

[Install](#installation) · [First steps](#first-steps) · [Controls](#controls) · [CLI](#cli-usage) · [Settings](#shared-configuration) · [Troubleshooting](#troubleshooting) · [Development](#development)

| System readings | Now playing |
| :---: | :---: |
| ![Cool persona with CPU usage, RAM usage, temperature and clock](docs/screenshots/pill.png) | ![Cute persona with headphones, local cover art and output levels](docs/screenshots/playing.png) |

## Quick start

| I want to… | Start here |
| --- | --- |
| Use the desktop app on Windows | [Install or run the portable app](#windows-x86-64), then open **Momo System Monitor** or run `momo-app.exe`. |
| Use the desktop app on Linux | [Install the Linux package](#linux-x86-64), then open **Momo System Monitor** from the application menu. |
| Add Momo to a KDE panel | [Build the Plasma 6 widget](#linux-desktop), then choose **Add Widgets → Momo**. |
| Monitor from a terminal | Run `momo status` for a snapshot or `momo watch 1000` for live updates. See [CLI usage](#cli-usage). |
| Add readings to an existing bar | Follow the setup guide for [Waybar](integrations/waybar/), [Polybar](integrations/polybar/) or [XFCE GenMon](integrations/xfce-genmon/). |

The desktop app (`momo-app`), terminal client (`momo`) and Plasma widget share the same Rust sensor engine. You can run the CLI on its own. The following screenshots show the standalone app.

## Screenshots

<table>
<tr><th>System</th><th>Music</th></tr>
<tr>
<td valign="top" width="50%"><img src="docs/screenshots/system.png" alt="System card with live graphs, expanded CPU and RAM groups, pin stars and profile selector"><br>Expand a group and star the readings you want in the pill. The profile selector stays below the sensor list.</td>
<td valign="top" width="50%"><img src="docs/screenshots/music.png" alt="Music card with level meter, playback controls, timeline and synchronized local test lyrics"><br>Control the current player, seek through a track and adjust lyric timing. The card shrinks to fit the shorter page.</td>
</tr>
</table>

## First steps

1. **Choose your readings.** Click the compact strip (the pill), open **System** and expand a group. Click a star beside a reading to keep it in the pill. Clear all stars to restore the automatic summary.
2. **Set a warning.** Right-click the pill, choose **Limits** and set a threshold for a sensor you can see. [Smart alerts](#smart-alerts) show the reading and the limit together.
3. **Make it stay visible.** The pill shrinks to a small tab after three seconds by default. Hover over the tab to bring it back, or select **Settings → Visibility → Always visible**. For a draggable window, enable **General → Floating**.
4. **Try another page.** Start playback in a [compatible player](#player-support-and-controls) and choose **Music**, or open [Focus](#focus-timer) for a timed session. Press `Esc` to collapse the card.

You can also [change Momo’s appearance](#personas), [automate fullscreen behavior](#smart-profiles), [add local lyrics](#local-lyrics-and-artwork) or [review notification privacy](#fullscreen-tray-and-privacy).

## Installation

### Prebuilt packages

Open a successful [CI workflow run](https://github.com/w-tjhandra/Momo/actions/workflows/ci.yml) for the revision you want. Sign in to GitHub, download the matching **Artifact** and extract the outer ZIP. The workflow retains artifacts for 14 days. If the download has expired, [build from source](#get-the-source).

Run the checks below from the extracted folder. Stop if a checksum differs. A matching checksum helps detect a damaged download but cannot verify the publisher.

#### Windows x86-64

Download **`momo-windows-x86_64`**. In PowerShell, compare each file you plan to use with the matching line in the checksum file.

```powershell
Get-Content .\SHA256SUMS-windows
Get-FileHash .\momo-setup-x86_64.exe, .\momo-windows-x86_64.zip -Algorithm SHA256
```

- **Installer** — Run `momo-setup-x86_64.exe` and open **Momo System Monitor** from Start. The installer is unsigned and installs for the current user under `%LOCALAPPDATA%\Programs\Momo`.
- **Portable** — Extract `momo-windows-x86_64.zip` to a permanent folder. Double-click `momo-app.exe` for the desktop app or run `.\momo.exe status` in PowerShell.

Both options use the same settings in `%APPDATA%\Momo`.

#### Linux x86-64

Download **`momo-linux-x86_64`**. Verify the archive before extracting it.

```bash
sha256sum -c SHA256SUMS-linux &&
  tar -xzf momo-linux-x86_64.tar.gz &&
  cd momo-linux-x86_64 &&
  bash install-linux.sh
```

Open **Momo System Monitor** from the application menu. To check the sensors in a terminal, run `~/.local/bin/momo status`. The installer adds both binaries, the desktop entry and the Momo icon for your user. Keep the extracted installer for [removal](#uninstall).

The installer refuses to replace unmanaged or modified files. If you installed from source, repeat your original source install command. For the native Plasma widget or a missing GLIBC version, [build locally](#linux-desktop).

### Get the source

For a source build, install Git and a current stable [Rust toolchain](https://rustup.rs/). Run the following once, then use the instructions for your platform from the repository root.

```sh
git clone https://github.com/w-tjhandra/Momo.git
cd Momo
```

### Linux desktop

The standalone app needs a C/C++ build toolchain, `pkg-config`, D-Bus and graphics development libraries. Qt is only needed for the Plasma widget. Example packages:

```bash
# Arch Linux and derivatives
sudo pacman -S --needed base-devel dbus libglvnd libx11 libxcb libxkbcommon wayland

# Ubuntu / Debian
sudo apt install build-essential pkg-config libdbus-1-dev libgl-dev libx11-dev libxcb1-dev libxkbcommon-dev libwayland-dev
```

Choose **one** installation command:

| Command | Installs |
| --- | --- |
| `bash install.sh --app-only` | Standalone app, menu entry and CLI. Works on KDE too. |
| `bash install.sh` | All of the above plus the Plasma 6 widget and a per-user Qt plugin. |
| `bash install.sh --system` | Same as the previous option, but puts the Qt plugin in `/usr/lib/qt6/qml` using sudo. |

For Plasma, add `qt6-base qt6-declarative` on Arch or `qt6-base-dev qt6-declarative-dev` on Ubuntu/Debian. After a per-user plugin install, log out and back in once. Right-click the panel, choose **Add Widgets**, search for **Momo**, and drag it onto the panel.

Open **Momo System Monitor** from your desktop application menu. It runs independently of the terminal. The installer places both binaries in `~/.local/bin` and writes an absolute path to the launcher. If your shell cannot find `momo`, try `~/.local/bin/momo status`.

<details>
<summary>Manual launcher for an unpacked Linux archive</summary>

Run these commands from the extracted archive in its permanent location. The launcher points to this copy of the executable.

```bash
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$data/applications"
install -Dm644 plasmoid/contents/icons/momo.svg "$data/icons/hicolor/scalable/apps/momo-app.svg"
./momo-app --print-desktop-entry > "$data/applications/momo-app.desktop"
```

</details>

### Windows 10 and 11

For a ready-to-run copy, see [Windows x86-64](#windows-x86-64).

To build locally, use Rust stable for MSVC and Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. In PowerShell:

```powershell
cargo build --locked --release --workspace
.\target\release\momo-app.exe
```

### Startup and updates

Right-click the pill and enable **General → Start Momo at login**. This is off by default. Linux uses per-user XDG autostart; Windows uses the current user's Run entry. The option follows the executable path, so disable it before moving a portable copy. Quitting does not disable startup.

To update, select **Quit Momo → Confirm quit** and stop any running CLI streams. Use the same method you used for installation.

| Installation | Update |
| --- | --- |
| Linux package | Verify and extract the new archive, then run its `bash install-linux.sh`. |
| Windows installer | Verify and run the new installer. |
| Portable | Replace the binaries in the same directory. |
| Source | From a clean checkout, run `git pull --ff-only` and repeat your original install or build command. |

Reopen Momo from the launcher. Your settings stay in the [configuration directory](#shared-configuration).

## Controls

The island starts seven logical pixels below the top of the primary display. The compact view normally shows one reading from each of the first three available panel groups. Use **General → Floating** if you prefer to place it yourself.

| Action | Result |
| --- | --- |
| Click the readings or track title | Open the page matching the pill. **Hover to expand** is optional. |
| Right-click the pill | Open Settings. Select **Done** to return. |
| Click the expanded face, mood title or collapse button, or press `Esc` | Collapse the card. Clicking elsewhere also works unless pinned. |
| Click **Pin open** | Keep the card expanded when focus moves elsewhere. **Always on top** controls stacking instead. |
| Click a sensor group, then its stars | Pin individual readings to the pill. Clear all stars to restore the summary. |
| Click **System**, **Music** or **Focus**, use the chevrons, or press `←` / `→` | Switch pages while the card has focus. |
| Drag the pill or expanded title in Floating mode | Reposition the monitor. |
| Use the tray menu | Show or hide the island, or open Settings. To exit, use **Quit Momo** in Settings. |

Launch options: `momo-app --floating` starts draggable, `--minimized` starts hidden in the tray, `--decorated` adds standard window borders, and `--help` prints the config path.

## System monitoring

The System card plots CPU usage, RAM usage, peak GPU utilization and combined network throughput over the last minute. Each chart keeps at most one sample per second. The network bar scales to the recent peak. A missing reading is not a measured zero. Use **Rescan** to rediscover hardware or **Monitor** to open the operating system's monitor.

The default polling interval is 2,000 ms. **System → Battery saver** slows background animation without changing sensor polling or alert limits. The displayed numbers animate between samples; warnings use raw sensor readings.

### Smart alerts

![Amber Getting toasty warning showing CPU temperature of 48 degrees Celsius against a configured limit of 42 degrees](docs/screenshots/alert.png)

This example uses a deliberately low **42°C test limit** to show the warning without overheating the machine. It is not a recommended threshold.

- Set warning and critical limits under **Settings → Limits**. The alert row identifies the sensor, measured value and limit. Multiple GPUs are numbered.
- Critical readings take priority over warnings. Within a severity level, Momo selects the largest proportional overshoot. CPU and GPU utilization trigger **High load** or **Critical load**, distinct from temperature warnings.
- When the trigger disappears, **Last alert** shows the previous reading for six seconds. A missing sensor does not prove the hardware cooled down. This row does not send a desktop notification or write a history file.

### Personas

![Style tab with Cute, Cool and Minimal previews and the Show Momo switch](docs/screenshots/style.png)

Choose **Settings → Style**. The selection applies immediately. Turn off **Show Momo** to keep the readings without an icon. Turning it back on restores the selected persona.

| Persona | Appearance and behavior | Click the compact icon |
| --- | --- | --- |
| **Cute** (default) | Animated face, optional speech bubbles, headphones and reactions to music | Pet Momo without opening the card |
| **Cool** | Reactive visor with colored status lights, no hearts or chatter | Expand the card |
| **Minimal** | Status ring and glyph, no idle character animation | Expand the card |

The animated personas can nap after 90 seconds of inactivity when calm, compact and not playing music. Mouse or keyboard activity wakes them. Set `sleep_after_secs` to `0` and restart to disable naps. Momo uses elapsed idle time or idle notifications, not the contents of your input. Unsupported desktops keep Momo awake.

CPU usage from 40% gives a busy expression unless a higher-priority condition applies. Discharging below 20% triggers a low-battery reaction. A transition to charging shows a 2.5-second pop. Watts appear only if reported by the battery; they are not the charger's rated output.

### Smart profiles

![Smart mode set to Auto, with Work active above the separate list of saved sensor profiles](docs/screenshots/smart-profiles.png)

Open **Settings → Profiles → Smart mode**. These temporary rules are separate from the saved sensor profiles underneath. **Off** is the default. Switching back to Off restores your configured behavior without changing pinned sensors, polling intervals or thresholds.

| Mode | What changes |
| --- | --- |
| Auto | Fullscreen on the primary display takes priority (Gaming), then a discharging battery (Battery), otherwise Work. The active choice is shown in Profiles. |
| Work | Keep the compact pill on metrics and expand by click rather than hover. Music controls remain available in the card. |
| Gaming | Hide during fullscreen, pause Momo notifications and hover expansion, and use battery saver rendering. |
| Presentation | Hide during fullscreen, disable hover expansion, stop the Momo notification listener and hide music details even on the Music page. |
| Battery | Use battery saver rendering while keeping manual access to the Music page. |

All active modes suppress speech bubbles and compact song titles. Auto, Gaming and Presentation enforce fullscreen hiding regardless of the Visibility setting. Auto treats fullscreen video like a game; it does not inspect process names, window titles or screen content. Battery switching relies on available battery telemetry. **Presentation is manual** and does not mute other apps or system notifications. Use the OS Do Not Disturb setting for screen sharing.

### Smart Hide and Peek

Right-click the pill or the small tab and open **Settings → Visibility**. These controls apply to the standalone app.

- **Auto hide** (default) shrinks the actual window to 64 × 12 logical pixels after 3 seconds away from the pill. Adjust the delay from 1 to 30 seconds. The expanded card and Settings do not shrink into Peek.
- **Avoid cursor** tucks the pill away as you approach its sides. Use the center to open it. **Always visible** keeps the normal pill instead.
- **Reveal on hover** shows the full pill after 150 ms in Auto hide. Turn it off for click-only access. Click the small tab to open the card directly.
- **Momo eyes** react to heat and music. Choose **Minimal bar** for a quieter indicator. Hiding the mascot also selects the bar visually. The thin orange line tracks Focus progress. A finished timer brings back the pill until dismissed, subject to fullscreen hiding.
- **Hold Alt for click-through** temporarily makes Momo transparent so you can reach controls underneath. Release Alt to restore it. This needs Windows or X11 pointer access; compositor shortcuts and native Wayland restrictions can interfere.

### Fullscreen, tray and privacy

Under **Visibility → Fullscreen**, choose **Fully hidden** (default), **Peek** or **Always visible**. Fullscreen Peek is click-through; hover can reveal the readings without taking focus. Enabled notifications can temporarily appear over hidden or peeking windows, then return to the previous state. Manually hiding Momo from the tray stops the listener instead.

Windows checks foreground bounds. X11 uses EWMH fullscreen state, and KDE Plasma can also report native Wayland windows. Other Wayland compositors may not expose this state. Exclusive games may prevent overlays.

- **Widget mode** is on by default. Momo requests no taskbar or pager entry on X11/XWayland and asks KDE KWin to exclude it from Alt+Tab. Other switchers may ignore these hints. Windows uses a tool window; restart Momo after changing this option on Windows. A native Wayland compositor or custom dock may require its own window rule. This does not remove the launcher or unpin existing shortcuts. Use the tray menu to show/hide Momo or open Settings. To exit, right-click the island, select **Quit Momo**, then **Confirm quit**. The tray has no Quit item. Linux needs a StatusNotifier host for tray access.
- **Show desktop notifications** is off by default, independent of mascot speech and charging. Preview works without connecting to notification services. With the option enabled, new notifications briefly expand the compact pill for 3.5 seconds. Outside fullscreen, click to dismiss only the Momo banner. Bursts share a counter. Alerts do not open a hidden window or interrupt Settings, the expanded card or a charging pop.
- **Privacy and compatibility:** Linux requests a filtered session-bus monitor for freedesktop Notify calls. The bus delivers the call including its payload; Momo reads only the app-name argument. Native notification suppression (including Do Not Disturb) may not suppress these calls. Windows requests UserNotificationListener access and displays a generic Windows label, not message text. The portable EXE may lack the required package identity or capability; check the status under Notifications. No bypass is attempted. Momo does not save notification history, replace the notification daemon, or dismiss native notifications.
- Linux prefers X11 or XWayland for absolute placement. Desktop panels and tiling rules may adjust the requested position. On native Wayland the compositor controls placement and stacking; use its window rules if necessary. Tray actions require a StatusNotifier host.

## Focus timer

Open the pill and select **Focus**. Choose 15, 25 or 50 minutes, or click the minute field and type a value from 1 to 180. Press Enter, then **Start**. Click the header to collapse the card. The pill shows time remaining instead of rotating through music and metrics. Sensor collection continues.

Click the countdown to **Pause**, **Resume** or **Reset**. When time runs out, Momo holds a ringing clock and the pill stays on **Time’s up!** until dismissed. Click the finished pill to dismiss, or use **Again** on the Focus page to repeat the session. Fullscreen hiding still applies. The timer runs locally while Momo is open; quitting cancels the session.

Turn off **Alarm sound** for a visual-only timer. This setting and the selected duration last for the current app session. Windows uses the system Beep function. Linux tries `paplay`, `pw-play`, then `aplay`; without a working audio player the visual reminder still works.

## Now Playing

Start playback, expand Momo and select **Music**. The card shows the current track, cover, output levels and playback controls. Drag the timeline to seek if the player supports it. If the page keeps waiting, check [player support](#player-support-and-controls).

### Local lyrics and artwork

**Show Lyrics** on the Music page toggles the synchronized lyrics panel. The active line slides into the center. Standard LRC highlights whole lines; Enhanced LRC highlights individual words with absolute timestamps, e.g. `[00:01.00]<00:01.00>Signal <00:01.60>check`. Momo never guesses word timings. **Lyrics timing** adjusts the display globally in 100 ms steps (±5 s). `+` shows lyrics earlier, `−` later, and Reset returns to zero. This changes `lyrics_offset_ms`, not playback or your files.

Exact filenames win. If none match, Momo checks the local lyrics folder for a unique artist/title match, ignoring case, punctuation, common video suffixes like `(Official Audio)`, and the ` - Topic` channel suffix. Ambiguous matches are skipped. Parsed lyrics stay in memory for the current track. Without matching lyrics or playback position, the visualizer and transport remain available. No account or network access is needed for lyric matching.

For example, if the player reports artist `Momo` and title `Pulse`, the files next to your configuration can look like this:

```text
momo/
├── config.json
├── covers/Momo - Pulse.png
└── lyrics/Momo - Pulse.lrc
```

A minimal UTF-8 `.lrc` file for testing synchronization:

```text
[00:00.00]Left channel test
[00:02.00]Right channel test
[00:04.00]Signal check complete
```

### Player support and controls

- Linux: uses MPRIS on the session bus. For live levels install `parec` (`libpulse` on Arch or `pulseaudio-utils` on Debian) with PulseAudio or PipeWire-Pulse. Without it the controls still work.
- Windows: uses the current Windows media session and the default audio endpoint peak meter.
- While playing, the pill alternates between the song (7 s) and system readings (5 s). Middle-click to switch immediately. Turn off **Settings → General → Music in compact pill** for a metrics-only pill. Charging still takes priority.
- In Cute mode, Momo wears headphones and nods to rising output levels. The bars show recent levels, not frequency bands. Other sounds on the same output can affect them. The meter runs during playback in the expanded card or with compact music enabled. No microphone, recording or uploads.
- Scroll over the playing pill or media row to change **system output volume**, not player volume (3 percentage points per step, capped at 100%; Linux uses `pactl`). Scroll over sensors to browse instead. Click or drag the timeline to seek; dragging commits on release. Streams without seek support remain read-only.
- Covers use local MPRIS artwork on Linux or the Windows session thumbnail. To override, put `Artist - Title.png` or `.jpg` in `covers/` beside `config.json` (same naming as lyrics, up to 5 MiB and 4096 × 4096). No remote artwork downloads. If unavailable, the visualizer keeps its default colors.
- Synced lyrics: put your own UTF-8 `Artist - Title.lrc` in `lyrics/` beside `config.json` (`momo-app --help` shows its location). Match the player’s metadata, using `Title.lrc` if there is no artist. Replace filename characters `/ \ : * ? " < > |` with `_`. Use `[mm:ss.xx]` timestamps, up to 256 KiB per file. Momo detects local edits on the next media refresh. It does not upload files or download lyrics. Spotify and YouTube Music playback metadata does not provide synchronized lyrics through the media sessions used here. When a file is missing the panel shows the expected path. Synchronization requires a player that reports playback position.

## CLI Usage

Use `momo` if it is on your PATH, `~/.local/bin/momo` after a Linux user install, or `.\momo.exe` from the Windows application folder. Intervals are in milliseconds. Press `Ctrl+C` to stop a live stream.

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

For example, `momo bar --once` prints one line. The fields depend on your hardware and settings.

```text
CPU: 12% · 0.8GHz · 48°C  |  RAM: 39%  |  TEMP: 43°C  |  BAT: 52% · 20.7W  |  NET: ↓0B · ↑0B  |  DSK: R:0B · W:0B
```

For scripts, `momo json` returns one snapshot with `compact_items` and `popup_groups`. Use `momo stream 2000` for one JSON object every two seconds. With [jq](https://jqlang.org/) installed, this prints each compact reading on its own line.

```bash
momo json | jq -r '.compact_items[] | "\(.label)  \(.value)"'
```

Run `momo status --default` to compare built-in settings with your saved configuration without editing files.

## Shared Configuration

- **Linux:** `$XDG_CONFIG_HOME/momo/config.json` (default `~/.config/momo/config.json`)
- **Windows:** `%APPDATA%\Momo\config.json`
- Profiles are stored alongside `config.json` as `profiles.json`.
- Settings are saved immediately. The CLI and bar modes read shared sensor settings. Login startup is an OS preference, not a JSON key.

To change how often Momo samples sensors, set `update_interval_ms` in `config.json`. The default is 2,000 ms and the supported range is 500–10,000 ms. Quit Momo before editing the file manually, then reopen it.

<details>
<summary>Configuration keys and default values</summary>

The standalone app reads these optional keys from the shared `config.json` (defaults shown). Older files, including those with `windows_taskbar_embed`, do not need conversion. The CLI and Plasma widget retain their existing sensor output formats.

```json
{
  "update_interval_ms": 2000,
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
  "smart_mode": "off",
  "auto_hide_fullscreen": true,
  "fullscreen_behavior": "hidden",
  "hide_behavior": "auto",
  "hide_delay_secs": 3,
  "reveal_on_hover": true,
  "peek_style": "eyes",
  "alt_bypass": true
}
```

`ui_mode` accepts `island` or `floating`. `smart_mode` accepts `off`, `auto`, `work`, `gaming`, `presentation` or `battery`.

</details>

## Sensor Support Notes

| Platform | Data sources and limits |
| --- | --- |
| Linux | Momo reads `/proc` and `/sys` for CPU, memory, storage, network, battery, thermal and fan data. NVIDIA monitoring uses `libnvidia-ml.so.1`. By default, Momo avoids waking a suspended hybrid GPU. |
| Windows | Momo uses Windows APIs and performance counters for system, network, disk and GPU readings. NVIDIA monitoring uses `nvml.dll`. Temperature readings depend on what the firmware exposes through ACPI. |

Run `momo sensors` to see which sensors Momo discovered on your machine. An unavailable sensor is omitted. A missing value does not mean zero.

## Troubleshooting

| Symptom | Check first |
| --- | --- |
| The pill disappears after a few seconds | Hover over the small tab at the top of the screen. Check [Visibility](#smart-hide-and-peek) and [Smart profiles](#smart-profiles) if this happens in fullscreen. |
| Linux launcher has a generic icon | Check for `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/momo-app.svg`. Repeat your original installation method if it is missing. |
| Momo closes with the terminal | Use the installed **Momo System Monitor** launcher instead of starting the foreground process in a shell. |
| Launching again does nothing | Check the tray. A second launch in the same session and config directory exits. The OS releases the lock after a crash; leave the lock file in place. |
| No tray icon on Linux | Check for a StatusNotifier host or desktop extension. Avoid `--minimized` without a working tray. |
| Momo appears in Alt+Tab | Check **General → Widget mode**. Restart on Windows. On Linux the window manager decides whether to honor switcher hints. |
| Music shows no player | Start playback and check whether the player exposes MPRIS on Linux or a Windows media session. On Linux, `playerctl -l` lists MPRIS players if installed. |
| Playback works but the bars are flat | On Linux check `parec` and the PulseAudio/PipeWire-Pulse output. On Windows check the default playback device. |
| Lyrics do not appear | Check **Show Lyrics**, the expected filename, timestamps and whether the player reports position. Try an exact filename before relying on fuzzy matching. |
| Sensor is missing | Use `momo sensors`, check **Metrics**, then rescan. Some firmware and drivers do not expose every temperature or fan. |
| Settings reverted to defaults | Check the path from `momo config-path`. Back up the original before editing. Invalid JSON loads defaults; on the next save Momo preserves the damaged file as `config.json.corrupt` or a numbered copy. |

## Development

```bash
cargo test --locked --workspace
cargo build --locked --release --workspace
make -C qml-plugin  # optional, Linux with Qt 6
```

### Release checks

From a Git checkout with Python 3.11+, build the release binaries first. Linux packaging requires the compiled Qt plugin. Windows packaging requires NSIS 3 (`makensis` on PATH or `MAKENSIS` set to its location).

```bash
python3 packaging/release.py linux
# On a Windows build host use: python packaging/release.py windows
# For an existing MSVC cross-build on Linux:
python3 packaging/release.py windows --bin-dir target/x86_64-pc-windows-msvc/release
```

The packager checks portable archive contents against the build inputs and places archives, installer and checksums beside the binaries. CI tests installation, upgrade and removal before uploading artifacts. It does not publish a GitHub Release.

For an extended Linux GUI test, install Xvfb, `dbus-run-session` and `python-xlib`. Run `python3 packaging/soak.py --idle 600 --cycles 1200 > target/soak.json` from the repository root. The test uses a private display, bus and configuration. It samples process CPU (100% = one logical core), RSS, open file descriptors and thread counts while alternating between the pill and Settings. Software rendering is not representative of desktop GPU usage. Compare settled samples, not a single peak.

Before publishing, verify the checksums on clean machines, test sleep and wake, check startup, upgrade and removal with existing user settings, and test fullscreen with a real game. Sign the Windows installer before distributing it as a signed build and regenerate its checksum after signing.

### Project structure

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
├── docs/screenshots/           # Standalone app captures used in this README
├── packaging/                  # Archive builders, installers and lifecycle tests
├── install.sh
└── uninstall.sh
```

## Uninstall

Disable **Start Momo at login**, quit Momo and stop any running CLI streams. Choose the row that matches your installation. Preferences, local covers and lyrics remain in the configuration directory.

| Installation | Removal |
| --- | --- |
| Linux package | Run `bash install-linux.sh --uninstall` from the extracted archive. The installer preserves modified files. |
| Linux source | Run `bash uninstall.sh` from the checkout. It also removes the Plasma integration and requests sudo if the system QML plugin is present. |
| Windows installer | Open **Settings → Apps**, find **Momo Living Notch** and select **Uninstall**. |
| Portable Windows | Remove the folder containing the extracted binaries. |

## Acknowledgements

Thanks to the creators of two projects that inspired Momo.

- [KVitals](https://kvitals.dev/) inspired the way Momo displays live system readings in the KDE Plasma panel.
- [Nusa](https://nusalabs.app/) inspired Momo’s expandable pill at the top of the screen through its notch design for Windows.

## License

[GPL-3.0-or-later](LICENSE). The standalone app embeds Nunito for labels and Manrope for tabular readings. Both fonts are distributed under the SIL Open Font License 1.1; see [font licenses](crates/momo-app/fonts/). No separate font installation is required.
