#!/usr/bin/env bash
set -euo pipefail

PLASMOID_ID="org.kde.plasma.momo"

echo "Uninstalling Momo..."
rm -rf "$HOME/.local/share/plasma/plasmoids/$PLASMOID_ID"
rm -rf "$HOME/.local/share/kpackage/generic/$PLASMOID_ID"
rm -rf "$HOME/.local/lib/qt6/qml/org/momo"
rm -f "$HOME/.local/bin/momo"
rm -f "$HOME/.local/bin/momo-app"
rm -f "$HOME/.local/share/applications/momo-app.desktop"
rm -f "$HOME/.config/environment.d/60-momo.conf"
rm -f "$HOME/.config/plasma-workspace/env/momo.sh"

if [[ -d "/usr/lib/qt6/qml/org/momo" ]]; then
    echo "Removing system QML plugin (/usr/lib/qt6/qml/org/momo) requires sudo..."
    sudo rm -rf "/usr/lib/qt6/qml/org/momo"
fi

echo "[OK] Momo uninstalled."
