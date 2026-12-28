# Momo

**Ultra-fast cross-platform Rust system monitor for Windows, KDE Plasma 6, and any Linux DE/WM.**

Momo keeps KVitals' lightweight aesthetic, customizable metrics, accordion popup, click-to-pin controls, threshold colors, and profiles — powered by one shared Rust core (`momo-core`) with zero-syscall on-demand sensor gating.

## Supported Platforms & Frontends

| Platform / DE | How to run |
|---|---|
| **KDE Plasma 6** | Native panel widget (`plasmoid/` + `qml-plugin/`) |
| **Any Linux DE / WM** (GNOME, XFCE, Hyprland, Sway, i3, Cinnamon, COSMIC) | Standalone floating bar & tray app (`momo-app`) **or** bar integrations (`momo waybar`, `momo bar`, `momo stream`) |
| **Windows 10 / 11** | Native **Taskbar Embedded** strip (next to system tray) + Floating bar toggle + system tray icon (`momo-app.exe`) + CLI (`momo.exe`) |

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

Then run `momo-app`, or check `integrations/` for **Waybar**, **Polybar**, and **XFCE GenMon** snippets.

### Windows 10 / 11

On Windows with Rust installed (or download prebuilt binaries from GitHub Releases / Actions artifacts):

```powershell
cargo build --release --workspace
.\target\release\momo-app.exe
```

On Windows, `momo-app.exe` **embeds directly into the taskbar** next to the system tray icons by default (auto-matching dark/light taskbar theme, left-click to open the flyout popup, right-click for Settings). Use the tray menu (**Toggle Taskbar / Floating Mode**), Settings → **General**, or `--floating` to switch to a floating pill bar.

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
