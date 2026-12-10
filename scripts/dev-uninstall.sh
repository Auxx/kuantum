#!/usr/bin/env bash
# Undoes scripts/dev-install.sh: removes the widget and the D-Bus service
# file, stops the service and restarts Plasma's shell.
set -euo pipefail

services="${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services"

if kpackagetool6 -t Plasma/Applet --show org.hexmode.kuantum >/dev/null 2>&1; then
    kpackagetool6 -t Plasma/Applet --remove org.hexmode.kuantum
fi

rm -f "$services/org.hexmode.Kuantum.service"
# The folders dev-install.sh may have created, if nothing else is in them.
rmdir --ignore-fail-on-non-empty "$services" "$(dirname "$services")" 2>/dev/null || true
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig

pkill -x kuantum || true
systemctl --user restart plasma-plasmashell
echo "Kuantum uninstalled"
