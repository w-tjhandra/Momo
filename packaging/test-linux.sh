#!/usr/bin/env bash
set -euo pipefail
[[ $# == 1 ]] || { echo 'Usage: bash packaging/test-linux.sh PATH_TO_EXTRACTED_DIR' >&2; exit 2; }
archive=$(realpath -e -- "$1")
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
export HOME="$root/Momo test home"
export XDG_DATA_HOME="$HOME/user data" XDG_CONFIG_HOME="$HOME/.config" XDG_CACHE_HOME="$HOME/.cache" XDG_STATE_HOME="$HOME/.local/state"
bin=$HOME/.local/bin
entry=$XDG_DATA_HOME/applications/momo-app.desktop
icon=$XDG_DATA_HOME/icons/hicolor/scalable/apps/momo-app.svg
prefs=$XDG_CONFIG_HOME/momo/config.json
mkdir -p "${prefs%/*}"
printf '%s\n' '{}' > "$prefs"
run() { bash "$archive/install-linux.sh" "$@"; }
check_install() {
    for name in momo momo-app; do
        [[ -x $bin/$name ]]
        cmp "$archive/$name" "$bin/$name"
    done
    [[ $("$bin/momo" config-path) == "$prefs" ]]
    "$bin/momo-app" --print-desktop-entry > "$root/expected"
    cmp "$root/expected" "$entry"
    grep -Fxq 'Icon=momo-app' "$entry"
    cmp "$archive/plasmoid/contents/icons/momo.svg" "$icon"
    grep -Fxq "Exec=\"$bin/momo-app\"" "$entry"
    [[ $(<"$prefs") == '{}' ]]
}
# Fail after publishing both binaries and the launcher, before receipt commit.
receipt=$XDG_DATA_HOME/momo/linux-install.sha256
mkdir "$root/inject"
cat > "$root/inject/mv" <<'EOF'
#!/usr/bin/env bash
if [[ ${!#} == "$XDG_DATA_HOME/momo/linux-install.sha256" && ! -e $HOME/injected ]]; then
    touch "$HOME/injected"
    exit 73
fi
exec "$REAL_MV" "$@"
EOF
chmod +x "$root/inject/mv"
export REAL_MV=$(command -v mv)
fail_install() {
    local status=0
    PATH="$root/inject:$PATH" run || status=$?
    [[ $status == 73 && -f $HOME/injected ]]
    rm "$HOME/injected"
}
fail_install
[[ ! -e $bin/momo && ! -e $bin/momo-app && ! -e $entry && ! -e $icon && ! -e $receipt ]]
run
check_install
# Keep the original inodes alive to detect in-place writes on upgrade.
ln "$bin/momo" "$root/old-cli"
ln "$bin/momo-app" "$root/old-app"
ln "$entry" "$root/old-entry"
ln "$receipt" "$root/old-receipt"
fail_install
[[ $bin/momo -ef $root/old-cli && $bin/momo-app -ef $root/old-app ]]
[[ $entry -ef $root/old-entry && $receipt -ef $root/old-receipt ]]
check_install
run
check_install
[[ ! $bin/momo -ef $root/old-cli && ! $bin/momo-app -ef $root/old-app ]]
run --uninstall
[[ ! -e $bin/momo && ! -e $bin/momo-app && ! -e $entry && ! -e $icon ]]
[[ $(<"$prefs") == '{}' ]]
run --uninstall
# A broken build must not leave an untracked app blocking the next install.
broken=$root/broken
mkdir -p "$broken/licenses" "$broken/plasmoid/contents/icons"
cp "$archive/plasmoid/contents/icons/momo.svg" "$broken/plasmoid/contents/icons/momo.svg"
cp "$archive"/{momo,LICENSE,install-linux.sh} "$broken/"
printf '#!/bin/sh\nexit 1\n' > "$broken/momo-app"
if bash "$broken/install-linux.sh"; then exit 1; fi
[[ ! -e $bin/momo-app && ! -e $bin/momo ]]
run
printf 'foreign\n' > "$entry"
rm -- "$bin/momo"
ln -s "$prefs" "$bin/momo"
if run; then exit 1; fi
run --uninstall
[[ -L $bin/momo && ! -e $bin/momo-app && $(<"$entry") == foreign && $(<"$prefs") == '{}' ]]
printf 'Linux install, upgrade and uninstall passed.\n'
