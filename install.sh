#!/bin/bash
# Installs mac-vitals to ~/.local/bin and starts it now and at every login. Uses the program next to this script if there
# is one (a downloaded release), otherwise builds it. Remove it all with: ./install.sh remove
set -euo pipefail
cd "$(dirname "$0")"
label=co.jmtech.mac-vitals; bin="$HOME/.local/bin/mac-vitals"; plist="$HOME/Library/LaunchAgents/$label.plist"; domain="gui/$(id -u)"

stop() {
  launchctl bootout "$domain/$label" 2>/dev/null || true
  for _ in $(seq 20); do launchctl print "$domain/$label" >/dev/null 2>&1 || return 0; sleep 0.5; done
  echo "old copy did not stop"; exit 1
}

if [ "${1:-}" = remove ]; then
  stop; rm -f "$plist" "$bin"; echo "removed; samples kept in ~/Library/Application Support/mac-vitals"; exit 0
fi

[ "$(uname -m)" = arm64 ] || { echo "mac-vitals needs an Apple Silicon Mac"; exit 1; }
if [ -x ./mac-vitals ]; then
  src=./mac-vitals
else
  nice -n 10 cargo build --release --locked
  src=target/release/mac-vitals
fi
mkdir -p "$(dirname "$bin")" "$HOME/Library/Logs"
# AIDEV-NOTE: move into place, never copy over it; macOS kills a signed program whose file changed underneath it
cp "$src" "$bin.new" && mv "$bin.new" "$bin"
stop
sed "s|__HOME__|$HOME|g" co.jmtech.mac-vitals.plist > "$plist"
plutil -lint -s "$plist"
launchctl bootstrap "$domain" "$plist"
echo "installed $("$bin" --version) and started it"
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "to run it by name, add ~/.local/bin to your PATH" ;; esac
