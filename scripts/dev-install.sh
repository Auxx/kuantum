#!/usr/bin/env bash
# Installs Kuantum from this checkout for the current user: builds the
# service, lets D-Bus start it from target/debug, installs the widget and
# restarts Plasma's shell so it loads the new widget. Undo with
# scripts/dev-uninstall.sh.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
services="${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services"

cargo build --manifest-path "$repo/Cargo.toml"

# D-Bus activation starts the service on the widget's first call (D-1.2).
mkdir -p "$services"
cat >"$services/org.hexmode.Kuantum.service" <<SERVICE
[D-BUS Service]
Name=org.hexmode.Kuantum
Exec=$repo/target/debug/kuantum
SERVICE
# The bus doesn't see a services folder it didn't have at login without this.
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig

if kpackagetool6 -t Plasma/Applet --show org.hexmode.kuantum >/dev/null 2>&1; then
    kpackagetool6 -t Plasma/Applet --upgrade "$repo/widget"
else
    kpackagetool6 -t Plasma/Applet --install "$repo/widget"
fi

# The next call starts the service just built.
pkill -x kuantum || true
systemctl --user restart plasma-plasmashell
echo "Kuantum installed from $repo"
