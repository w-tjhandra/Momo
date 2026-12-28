# Momo + Polybar Integration (i3 / bspwm / Openbox / AwesomeWM)

1. Copy `momo.ini` into your Polybar config directory and add `include-file = ~/.config/polybar/momo.ini` (or paste `[module/momo]` directly into `~/.config/polybar/config.ini`).
2. Add `momo` to `modules-right` (or any bar section).
3. Restart Polybar.

Tip: `momo bar 2000` uses a single persistent `MomoEngine` process with zero fork overhead per tick and respects `~/.config/momo/config.json`.
