#!/usr/bin/env bash
set -euo pipefail

SYSTEM_MODE=0
if [[ "${1:-}" == "--system" ]]; then
    SYSTEM_MODE=1
fi

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

PLASMOID_ID="org.kde.plasma.momo"
PLASMOID_DEST="$HOME/.local/share/plasma/plasmoids/$PLASMOID_ID"
KPACKAGE_LINK="$HOME/.local/share/kpackage/generic/$PLASMOID_ID"
BIN_DEST="$HOME/.local/bin/momo"

if [[ "$SYSTEM_MODE" -eq 1 ]]; then
    QML_PLUGIN_DEST="/usr/lib/qt6/qml/org/momo/monitor"
else
    QML_PLUGIN_DEST="$HOME/.local/lib/qt6/qml/org/momo/monitor"
fi

echo "==> [1/4] Building Rust workspace (release)..."
cargo build --release --workspace --manifest-path "$ROOT_DIR/Cargo.toml"

echo "==> [2/4] Building Qt6 QML native plugin (libmomoqml.so)..."
make -C "$ROOT_DIR/qml-plugin"

echo "==> [3/4] Installing QML plugin -> $QML_PLUGIN_DEST"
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

echo "==> [4/4] Installing plasmoid & CLI..."
mkdir -p "$(dirname "$BIN_DEST")"
cp "$ROOT_DIR/target/release/momo" "$BIN_DEST"
chmod +x "$BIN_DEST"

rm -rf "$PLASMOID_DEST" "$KPACKAGE_LINK"
mkdir -p "$PLASMOID_DEST" "$(dirname "$KPACKAGE_LINK")"
cp "$ROOT_DIR/plasmoid/metadata.json" "$PLASMOID_DEST/"
cp -r "$ROOT_DIR/plasmoid/contents" "$PLASMOID_DEST/"
ln -s "$PLASMOID_DEST" "$KPACKAGE_LINK"

echo ""
echo "[OK] Momo installed successfully!"
echo "  - CLI:      $BIN_DEST"
echo "  - Plugin:   $QML_PLUGIN_DEST/libmomoqml.so"
echo "  - Plasmoid: $PLASMOID_DEST"
echo ""
if [[ "$SYSTEM_MODE" -eq 0 ]]; then
    echo "Catatan: Untuk sesi KDE Plasma yang sedang berjalan agar langsung mengenali"
    echo "plugin ~/.local/lib/qt6/qml, log out & log in kembali sekali (atau jalankan"
    echo "'bash install.sh --system' untuk memasang plugin ke /usr/lib/qt6/qml)."
fi
echo "Lalu klik kanan panel KDE -> Add Widgets -> cari 'Momo' -> drag ke panel."
