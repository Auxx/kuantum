#!/usr/bin/python3
"""Throwaway session D-Bus service for plan 03's test widget."""
import json, sys, dbus, dbus.service, dbus.mainloop.glib
from gi.repository import GLib

NAME, PATH = "org.hexmode.KuantumSpike", "/org/hexmode/KuantumSpike"

class Spike(dbus.service.Object):
    def __init__(self, bus):
        super().__init__(bus, PATH)
        self.flag, self.counter = False, 0

    def state(self):
        screens = [{"output": f"DP-{i}", "name": f"HKC S2741LM (DP-{i})", "level": 50 + i,
                    "hdr": True, "peak": 600, "normal": 203, "pad": "x" * 150} for i in range(8)]
        return json.dumps({"counter": self.counter, "flag": self.flag, "screens": screens})

    @dbus.service.method(NAME, out_signature="s")
    def GetState(self):
        print(f"GetState called, {len(self.state())} chars", file=sys.stderr, flush=True)
        return self.state()

    @dbus.service.method(NAME, in_signature="b")
    def SetFlag(self, flag):
        print(f"SetFlag({bool(flag)})", file=sys.stderr, flush=True)
        self.flag = bool(flag)
        self.StateChanged(self.state())

    @dbus.service.signal(NAME, signature="s")
    def StateChanged(self, state):
        pass

    def tick(self):
        self.counter += 1
        self.StateChanged(self.state())
        return True

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, iface, prop):
        return self.GetAll(iface)[prop]

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="s", out_signature="a{sv}")
    def GetAll(self, iface):
        return {"Version": dbus.String("0.0.1-spike")}

dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
spike = Spike(bus)
name = dbus.service.BusName(NAME, bus, do_not_queue=True)
print(f"spike service started, state {len(spike.state())} chars", file=sys.stderr, flush=True)
GLib.timeout_add_seconds(5, spike.tick)
GLib.MainLoop().run()
