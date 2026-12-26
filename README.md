# Momo

**Ultra-fast Rust remake of [KVitals](https://github.com/yassine20011/kvitals) for KDE Plasma 6.**

Momo keeps KVitals' lightweight panel aesthetic, customizable metrics, accordion popup, click-to-pin controls, threshold colors, and profiles — while eliminating Plasma boot/login slowdown caused by QML sensor handshaking with `ksystemstats`.

## Why Momo boots faster

| | KVitals (QML + KSystemStats) | Momo (Rust + Thin QML UI) |
|---|---|---|
| Sensor backend | KDE `KSystemStats` D-Bus / `SensorTreeModel` | Direct `/proc` & `/sys` reads in Rust |
| Boot initialization | Synchronous QML + daemon handshake | Non-blocking `momo-poller` thread (`<1 ms` constructor) |
| Disabled / hidden sensors | Still registered in QML graph | Zero syscalls (strict on-demand gating) |
| Hybrid NVIDIA dGPU | Can wake suspended dGPU | Checks `power/runtime_status` first; leaves D3cold GPU asleep |
| CLI & benchmark tool | None | Built-in `momo status \| watch \| sensors \| bench \| json` |

## Project Structure

```
Momo/
├── Cargo.toml                  # Rust workspace
├── crates/
│   ├── momo-core/              # Pure Rust discovery, Linux sensors, formatter, profiles
│   ├── momo-ffi/               # C-ABI staticlib (libmomo_ffi.a)
│   └── momo-cli/               # CLI binary (momo)
├── qml-plugin/                 # Thin Qt6 QML extension plugin (org.momo.monitor 1.0)
├── plasmoid/                   # KDE Plasma 6 widget (org.kde.plasma.momo)
├── install.sh
└── uninstall.sh
```

## Build & Install

```bash
bash install.sh
```

This builds the Rust workspace (`cargo build --release --workspace`), compiles the Qt6 QML native bridge (`libmomoqml.so`), installs the plasmoid to `~/.local/share/plasma/plasmoids/org.kde.plasma.momo`, installs the CLI to `~/.local/bin/momo`, and registers `~/.local/lib/qt6/qml` in your Plasma 6 session environment.

For immediate availability without restarting your Plasma session:

```bash
bash install.sh --system
```

## CLI Usage

```bash
momo status      # One-line bar + detailed metrics
momo watch 1000  # Live terminal monitor
momo sensors     # Dump discovered hardware sensors (JSON)
momo bench       # Measure cold discovery + first snapshot + steady-state latency
momo json        # Export formatted compact & popup JSON
```

## Uninstall

```bash
bash uninstall.sh
```

## License

GPL-3.0-or-later
