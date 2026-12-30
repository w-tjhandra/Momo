#!/usr/bin/env bash
set -euo pipefail

PLASMOID_ID="org.kde.plasma.momo"

echo "Uninstalling Momo..."
rm -rf "$HOME/.local/share/plasma/plasmoids/$PLASMOID_ID"
rm -rf "$HOME/.local/share/kpackage/generic/$PLASMOID_ID"
rm -rf "$HOME/.local/lib/qt6/qml/org/momo"
startup="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/momo-app.desktop"
if [[ -f "$startup" ]] && grep -Fxq 'X-Momo-Managed=true' "$startup"; then
    rm -f "$startup"
fi
rm -f "$HOME/.local/bin/momo"
rm -f "$HOME/.local/bin/momo-app"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/applications/momo-app.desktop"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/momo-app.svg"
rm -f "$HOME/.config/environment.d/60-momo.conf"
rm -f "$HOME/.config/plasma-workspace/env/momo.sh"

if [[ -d "/usr/lib/qt6/qml/org/momo" ]]; then
    echo "Removing system QML plugin (/usr/lib/qt6/qml/org/momo) requires sudo..."
    sudo rm -rf "/usr/lib/qt6/qml/org/momo"
fi

echo "[OK] Momo uninstalled."