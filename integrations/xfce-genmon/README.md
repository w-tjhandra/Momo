# Momo + XFCE Generic Monitor (`xfce4-genmon-plugin`)

1. Right-click your XFCE Panel → **Panel → Add New Items…** → add **Generic Monitor**.
2. Open its **Properties**:
   - **Command:** `momo bar --once`
   - **Label:** *(leave empty)*
   - **Period (s):** `2.0`
3. Click **Close**.

The output automatically honors your trimmed metrics in `~/.config/momo/config.json`.
