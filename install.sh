#!/usr/bin/env bash
set -euo pipefail

SYSTEM_MODE=0
APP_ONLY=0
for arg in "$@"; do
    case "$arg" in
        --system) SYSTEM_MODE=1 ;;
        --app-only) APP_ONLY=1 ;;
        -h|--help)
            echo "Usage: bash install.sh [--system] [--app-only]"
            echo "  (default)   Install KDE Plasma 6 plasmoid + CLI + momo-app locally"
            echo "  --system    Install KDE Qt6 QML plugin to /usr/lib/qt6/qml (no relogin)"
            echo "  --app-only  Install CLI + standalone momo-app only (for GNOME/XFCE/Hyprland/etc.)"
            exit 0
            ;;
    esac
done

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

PLASMOID_ID="org.kde.plasma.momo"
PLASMOID_DEST="$HOME/.local/share/plasma/plasmoids/$PLASMOID_ID"
KPACKAGE_LINK="$HOME/.local/share/kpackage/generic/$PLASMOID_ID"
BIN_DEST="$HOME/.local/bin/momo"
APP_DEST="$HOME/.local/bin/momo-app"
DESKTOP_DEST="${XDG_DATA_HOME:-$HOME/.local/share}/applications/momo-app.desktop"

if [[ "$SYSTEM_MODE" -eq 1 ]]; then
    QML_PLUGIN_DEST="/usr/lib/qt6/qml/org/momo/monitor"
else
    QML_PLUGIN_DEST="$HOME/.local/lib/qt6/qml/org/momo/monitor"
fi

echo "==> Building Rust workspace (release)..."
cargo build --release --workspace --manifest-path "$ROOT_DIR/Cargo.toml"

echo "==> Installing CLI & standalone app -> $HOME/.local/bin"
mkdir -p "$(dirname "$BIN_DEST")" "$(dirname "$DESKTOP_DEST")"
install -m 755 "$ROOT_DIR/target/release/momo" "$BIN_DEST"
install -m 755 "$ROOT_DIR/target/release/momo-app" "$APP_DEST"
install -Dm644 "$ROOT_DIR/plasmoid/contents/icons/momo.svg" "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/momo-app.svg"
launcher=$(mktemp "${DESKTOP_DEST}.XXXXXX")
trap 'rm -f "$launcher"' EXIT
"$APP_DEST" --print-desktop-entry > "$launcher"
chmod 644 "$launcher"
mv -f "$launcher" "$DESKTOP_DEST"
trap - EXIT

if [[ "$APP_ONLY" -eq 1 ]]; then
    echo ""
    echo "[OK] Momo CLI & standalone app installed successfully!"
    echo "  - CLI:     $BIN_DEST"
    echo "  - App:     $APP_DEST"
    echo "  - Desktop: $DESKTOP_DEST"
    echo ""
    echo "Launch 'Momo System Monitor' from your app menu. Settings > General > Start Momo at login is optional."
    echo "For Waybar/Polybar/XFCE integrations, see the integrations/ directory."
    exit 0
fi

echo "==> Building Qt6 QML native plugin (libmomoqml.so)..."
make -C "$ROOT_DIR/qml-plugin"

echo "==> Installing QML plugin -> $QML_PLUGIN_DEST"
if [[ "$SYSTEM_MODE" -eq 1 ]]; then
    sudo mkdir -p "$QML_PLUGIN_DEST"
    sudo cp "$ROOT_DIR/qml-plugin/libmomoqml.so" "$ROOT_DIR/qml-plugin/qmldir" "$QML_PLUGIN_DEST/"
else
    mkdir -p "$QML_PLUGIN_DEST"
    cp "$ROOT_DIR/qml-plugin/libmomoqml.so" "$ROOT_DIR/qml-plugin/qmldir" "$QML_PLUGIN_DEST/"

    # Register user-local QML import path for systemd & Plasma 6 sessions
    mkdir -p "$HOME/.config/environment.d" "$HOME/.config/plasma-workspace/env"
    cat > "$HOME/.config/environment.d/60-momo.conf" <<'EOF'
QML_IMPORT_PATH=${HOME}/.local/lib/qt6/qml:${QML_IMPORT_PATH}
QML2_IMPORT_PATH=${HOME}/.local/lib/qt6/qml:${QML2_IMPORT_PATH}
EOF
    cat > "$HOME/.config/plasma-workspace/env/momo.sh" <<'EOF'
export QML_IMPORT_PATH="$HOME/.local/lib/qt6/qml${QML_IMPORT_PATH:+:$QML_IMPORT_PATH}"
export QML2_IMPORT_PATH="$HOME/.local/lib/qt6/qml${QML2_IMPORT_PATH:+:$QML2_IMPORT_PATH}"
EOF
    chmod +x "$HOME/.config/plasma-workspace/env/momo.sh"
fi

echo "==> Installing KDE Plasma 6 plasmoid..."
rm -rf "$PLASMOID_DEST" "$KPACKAGE_LINK"
mkdir -p "$PLASMOID_DEST" "$(dirname "$KPACKAGE_LINK")"
cp "$ROOT_DIR/plasmoid/metadata.json" "$PLASMOID_DEST/"
cp -r "$ROOT_DIR/plasmoid/contents" "$PLASMOID_DEST/"
ln -s "$PLASMOID_DEST" "$KPACKAGE_LINK"

echo ""
echo "[OK] Momo installed successfully!"
echo "  - CLI:      $BIN_DEST"
echo "  - App:      $APP_DEST"
echo "  - Desktop:  $DESKTOP_DEST"
echo "  - Plugin:   $QML_PLUGIN_DEST/libmomoqml.so"
echo "  - Plasmoid: $PLASMOID_DEST"
echo ""
if [[ "$SYSTEM_MODE" -eq 0 ]]; then
    echo "Catatan: Untuk sesi KDE Plasma yang sedang berjalan agar langsung mengenali"
    echo "plugin ~/.local/lib/qt6/qml, log out & log in kembali sekali (atau jalankan"
    echo "'bash install.sh --system' untuk memasang plugin ke /usr/lib/qt6/qml)."
fi
echo "Lalu klik kanan panel KDE -> Add Widgets -> cari 'Momo' -> drag ke panel."