#!/usr/bin/env bash
# Install the standalone Linux binaries and launcher, not the Plasma widget.
set -euo pipefail
fail() { printf 'Momo: %s\n' "$*" >&2; exit 1; }
usage='Usage: bash install-linux.sh [--uninstall]'
(( $# <= 1 )) || fail "$usage"
case ${1-} in
    '') ;;
    --uninstall) ;;
    -h|--help) echo "$usage"; exit 0 ;;
    *) fail "$usage" ;;
esac
[[ $(uname -s) == Linux ]] || fail 'Linux required.'
src=$(cd -- "$(dirname -- "$0")" && pwd -P)
bin=${HOME:?}/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
[[ $HOME == /* && $data == /* ]] || fail 'HOME and XDG_DATA_HOME must be absolute.'
entry=$data/applications/momo-app.desktop
icon=$data/icons/hicolor/scalable/apps/momo-app.svg
receipt=$data/momo/linux-install.sha256
targets=("$bin/momo" "$bin/momo-app" "$entry" "$icon")

# Only store hashes, never paths to execute or delete from a manifest.
hash() {
    local result
    result=$(sha256sum < "$1")
    printf '%s\n' "${result%% *}"
}
old=()
if [[ -e $receipt || -L $receipt ]]; then
    [[ -f $receipt && ! -L $receipt ]] || fail "Unsafe receipt: $receipt"
    mapfile -t old < "$receipt"
    # Older releases did not install an icon.
    [[ ${#old[@]} == 3 || ${#old[@]} == 4 ]] || fail "Invalid receipt: $receipt"
    for digest in "${old[@]}"; do
        [[ $digest =~ ^[0-9a-f]{64}$ ]] || fail "Invalid receipt: $receipt"
    done
fi
for i in "${!targets[@]}"; do
    file=${targets[i]}
    [[ -e $file || -L $file ]] || continue
    if [[ -f $file && ! -L $file && -n ${old[i]-} ]] && [[ $(hash "$file") == "${old[i]}" ]]; then
        if [[ ${1-} == --uninstall ]]; then rm -- "$file"; fi
    elif [[ ${1-} == --uninstall ]]; then
        printf 'Keeping unmanaged or modified file: %s\n' "$file" >&2
    else
        fail "Refusing to replace unmanaged or modified file: $file"
    fi
done
if [[ ${1-} == --uninstall ]]; then
    if (( ${#old[@]} )); then rm -- "$receipt"; fi
    echo 'Momo uninstalled. Preferences preserved.'
    exit 0
fi

for name in momo momo-app LICENSE plasmoid/contents/icons/momo.svg; do
    [[ -f $src/$name && -s $src/$name ]] || fail "Missing or empty: $src/$name"
done
[[ -d $src/licenses ]] || fail "Missing: $src/licenses"
mkdir -p -- "$bin" "${entry%/*}" "${receipt%/*}" "${icon%/*}"
# Stage on each destination filesystem so rename never truncates a running binary.
destinations=("${targets[@]}" "$receipt")
staged=()
publishing=0
cleanup() {
    local i file dir
    trap '' HUP INT TERM
    for i in "${!staged[@]}"; do
        file=${destinations[i]}
        dir=${staged[i]%/*}
        # A missing staged file means its rename completed, even on interruption.
        if (( publishing )) && [[ ! -e ${staged[i]} ]]; then
            if [[ -e $dir/old ]]; then
                mv -fT -- "$dir/old" "$file" || {
                    printf 'Rollback failed; recover %s from %s/old\n' "$file" "$dir" >&2
                    continue
                }
            else
                rm -f -- "$file" || continue
            fi
        fi
        rm -f -- "$dir/new" "$dir/old" && rmdir -- "$dir" || :
    done
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
for file in "${destinations[@]}"; do
    tmp=$(mktemp -d -- "$file.XXXXXX")
    staged+=("$tmp/new")
    if [[ -e $file ]]; then ln -- "$file" "$tmp/old"; fi
done
install -m755 -- "$src/momo" "${staged[0]}"
install -m755 -- "$src/momo-app" "${staged[1]}"
install -m644 -- "$src/plasmoid/contents/icons/momo.svg" "${staged[3]}"
install -m600 -- /dev/null "${staged[4]}"
# Catch incompatible builds or missing libraries before replacing either binary.
"${staged[1]}" --print-desktop-entry > "${staged[2]}"
grep -Fxq 'X-Momo-Managed=true' "${staged[2]}" || fail 'Invalid desktop entry.'
# The renderer uses current_exe(), so run it again under the final name.
publishing=1
mv -fT -- "${staged[1]}" "$bin/momo-app"
"$bin/momo-app" --print-desktop-entry > "${staged[2]}"
grep -Fxq 'X-Momo-Managed=true' "${staged[2]}" || fail 'Invalid desktop entry.'
chmod 644 "${staged[2]}"
mv -fT -- "${staged[0]}" "$bin/momo"
mv -fT -- "${staged[3]}" "$icon"
mv -fT -- "${staged[2]}" "$entry"
for file in "${targets[@]}"; do hash "$file"; done > "${staged[4]}"
mv -fT -- "${staged[4]}" "$receipt"
publishing=0
printf 'Installed Momo in %s\nLauncher: %s\n' "$bin" "$entry"
