#!/bin/bash
# Builds mac-vitals, installs it to ~/.local/bin and (re)starts it. Remove it all with: ./install.sh remove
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

nice -n 10 cargo build --release --locked -j 4
mkdir -p "$(dirname "$bin")" "$HOME/Library/Logs"
# AIDEV-NOTE: move into place, never copy over it; macOS kills a signed program whose file changed underneath it
cp target/release/mac-vitals "$bin.new" && mv "$bin.new" "$bin"
stop
sed "s|__HOME__|$HOME|g" co.jmtech.mac-vitals.plist > "$plist"
plutil -lint -s "$plist"
launchctl bootstrap "$domain" "$plist"
echo "installed and started"
