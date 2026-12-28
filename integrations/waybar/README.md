# Momo + Waybar Integration (Hyprland / Sway / Niri / Labwc)

1. Copy the snippet from `config.jsonc` into your `~/.config/waybar/config.jsonc` and add `"custom/momo"` to `modules-right` (or `modules-left` / `modules-center`).
2. Append `style.css` to your `~/.config/waybar/style.css`.
3. Reload Waybar (`pkill -SIGUSR2 waybar`).

Tip: Customize which sensors show up by editing `~/.config/momo/config.json` (run `momo config-path`) or launching `momo-app` → **Settings**.
