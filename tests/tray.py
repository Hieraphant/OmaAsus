"""Simulated StatusNotifier host and watcher for the private bus in virtual.py."""

import os
import subprocess
import sys
import time

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

WATCHER = "org.kde.StatusNotifierWatcher"
HOST = f"org.kde.StatusNotifierHost-{os.getpid()}"
ITEM = "org.kde.StatusNotifierItem"
MENU = "com.canonical.dbusmenu"
PROPS = "org.freedesktop.DBus.Properties"
APP = "org.omaasus.QtHarness"


def budget(seconds):
    return seconds * 6 if os.environ.get("OMAASUS_TEST_SLOW") == "1" else seconds


def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)


def wait_for(detail, predicate, process=None):
    context = GLib.MainContext.default()
    end = time.monotonic() + budget(15)
    while time.monotonic() < end:
        while context.pending():
            context.iteration(False)
        if process is not None:
            require(process.poll() is None, f"app exited during {detail}: {process.returncode}")
        if predicate():
            return
        time.sleep(0.03)
    raise TimeoutError(detail)


class Watcher(dbus.service.Object):
    """Small, single-host implementation of the KDE StatusNotifier protocol."""

    def __init__(self, bus):
        super().__init__(bus, "/StatusNotifierWatcher")
        self.bus = bus
        self.items = set()
        self.host = None

    def start(self):
        self.items.clear()
        for name in (HOST, WATCHER):
            result = self.bus.request_name(name, dbus.bus.NAME_FLAG_DO_NOT_QUEUE)
            require(result == dbus.bus.REQUEST_NAME_REPLY_PRIMARY_OWNER, f"name busy: {name}")
        self.RegisterStatusNotifierHost(HOST)

    def stop(self):
        self.bus.release_name(WATCHER)
        self.bus.release_name(HOST)
        self.host = None
        self.items.clear()

    @dbus.service.method(WATCHER, in_signature="s", out_signature="")
    def RegisterStatusNotifierHost(self, host):
        self.host = host
        self.StatusNotifierHostRegistered()

    @dbus.service.method(WATCHER, in_signature="s", out_signature="", sender_keyword="sender")
    def RegisterStatusNotifierItem(self, value, sender=None):
        # Both a service name and an object path are valid registration forms.
        service, path = (sender, value) if value.startswith("/") else (value, "/StatusNotifierItem")
        self.items.add((service, path))
        self.StatusNotifierItemRegistered(service + path)

    @dbus.service.signal(WATCHER, signature="")
    def StatusNotifierHostRegistered(self):
        pass

    @dbus.service.signal(WATCHER, signature="s")
    def StatusNotifierItemRegistered(self, item):
        pass

    @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        if interface != WATCHER:
            return {}
        return {"ProtocolVersion": dbus.Int32(0),
                "IsStatusNotifierHostRegistered": dbus.Boolean(bool(self.host)),
                "RegisteredStatusNotifierItems": dbus.Array([s + p for s, p in self.items], "s")}

    @dbus.service.method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, interface, name):
        return self.GetAll(interface)[name]


def pid(bus, service):
    return bus.call_blocking("org.freedesktop.DBus", "/org/freedesktop/DBus",
                             "org.freedesktop.DBus", "GetConnectionUnixProcessID",
                             "s", (service,), timeout=budget(5))


def withdrawn(bus, service, item):
    # A shared connection may outlive the item; look for removal of its object.
    if not bus.name_has_owner(service):
        return True
    try:
        bus.call_blocking(service, item, PROPS, "Get", "ss", (ITEM, "Status"), timeout=budget(5))
    except dbus.DBusException as error:
        if error.get_dbus_name() in {"org.freedesktop.DBus.Error.UnknownObject",
                                     "org.freedesktop.DBus.Error.UnknownInterface",
                                     "org.freedesktop.DBus.Error.ServiceUnknown"}:
            return True
        if error.get_dbus_name() in {"org.freedesktop.DBus.Error.UnknownMethod",
                                     "org.freedesktop.DBus.Error.NoReply"}:
            # The tray connection can disappear during Properties.Get.
            # Neither error proves withdrawal. Require removal or name
            # loss on a subsequent check while the app remains alive.
            return False
        raise
    return False


def menu_items(bus, service, path):
    _, layout = bus.call_blocking(service, path, MENU, "GetLayout", "iias",
                                  (0, -1, []), timeout=budget(5))
    result = {}

    def visit(node):
        key, props, children = node
        if "label" in props:
            result[props["label"]] = (key, props.get("toggle-state"))
        for child in children:
            visit(child)

    visit(layout)
    return result


def exercise(bus, binary, watcher, app, restart):
    wait_for("launcher ownership", lambda: bus.name_has_owner(APP), app)
    owner = bus.get_name_owner(APP)
    require(pid(bus, APP) == app.pid, "unexpected launcher owner")

    def forward(*args):
        with subprocess.Popen([binary, *args]) as other:
            try:
                wait_for(f"second launch {args}", lambda: other.poll() is not None, app)
                require(other.returncode == 0, f"launch failed: {args}")
            finally:
                if other.poll() is None:
                    other.kill()
        require(bus.get_name_owner(APP) == owner, "original launcher was replaced")

    if not restart:
        for args in [(), ("--toggle",), ("--toggle",), ()]:
            forward(*args)
        print("Passed: repeated main and Quick launch requests retained one owner", flush=True)

    def connect():
        wait_for("tray registration", lambda: bool(watcher.items), app)
        require(len(watcher.items) == 1, "multiple tray registrations")
        service, path = next(iter(watcher.items))
        require(pid(bus, service) == app.pid, "tray belongs to another process")

        def prop(name):
            return bus.call_blocking(service, path, PROPS, "Get", "ss", (ITEM, name), timeout=budget(10))

        require(prop("Status") == "Active", "inactive tray item")
        require("Simulation" in " ".join(prop("ToolTip")[2:]), "unexpected tray tooltip")
        for action in ("Activate", "SecondaryActivate"):
            bus.call_blocking(service, path, ITEM, action, "ii", (0, 0), timeout=budget(5))
        return service, path, prop("Menu")

    service, item, path = connect()
    print("Passed: simulated tray registration and activation method replies", flush=True)

    def selected():
        return menu_items(bus, service, path)["Performance"][1] == 1

    def click(label):
        key = menu_items(bus, service, path)[label][0]
        bus.call_blocking(service, path, MENU, "Event", "isvu",
                          (key, "clicked", dbus.Int32(0, variant_level=1), 0), timeout=budget(5))

    require(not selected(), "previous simulation profile carried into fresh app")
    if not restart:
        click("Performance")
        wait_for("tray profile selection", selected, app)
        watcher.stop()
        wait_for("withdrawal of old tray item", lambda: withdrawn(bus, service, item), app)
        forward()
        watcher.start()
        service, item, path = connect()
        require(selected(), "tray profile lost during restoration")
        print("Passed: watcher and host loss, re-registration and retained profile", flush=True)

    try:
        click("Quit OmaAsus Qt")
    except dbus.DBusException as error:
        # The item can exit before replying. Still require a clean exit and name release.
        if error.get_dbus_name() != "org.freedesktop.DBus.Error.NoReply":
            raise
    require(app.wait(timeout=budget(10)) == 0, "tray Quit failed")
    wait_for("release of D-Bus names", lambda: not any(map(bus.name_has_owner, (service, APP))))
    print("Passed: clean tray Quit and name release", flush=True)


def main(binary):
    require(os.environ.get("OMAASUS_PRIVATE_SESSION") == "1"
            and os.environ.get("DBUS_SESSION_BUS_ADDRESS"), "run through virtual.py")
    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus(private=True)
    try:
        require(not any(map(bus.name_has_owner, (APP, WATCHER, HOST))), "expected an empty test bus")
        watcher = Watcher(bus)
        watcher.start()
        for restart in (False, True):
            with subprocess.Popen([binary] if restart else [binary, "--toggle"]) as app:
                try:
                    exercise(bus, binary, watcher, app, restart)
                finally:
                    if app.poll() is None:
                        app.kill()
            watcher.items.clear()
        print("Passed: launch after clean shutdown with fresh simulation", flush=True)
    finally:
        bus.close()


if __name__ == "__main__":
    main(sys.argv[1])
