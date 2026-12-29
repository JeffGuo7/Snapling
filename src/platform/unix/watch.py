"""Subscribe only to X11 mouse presses and the three Snapling shortcuts."""
import os
import signal
import subprocess
import sys
import time
from ctypes import (CDLL, Structure, POINTER, c_void_p, c_int, c_ulong, c_uint,
                    c_ubyte, byref, cast, CFUNCTYPE)

parent = os.getppid()
CDLL(None).prctl(1, signal.SIGTERM, 0, 0, 0)
if parent != os.getppid() or parent == 1:
    sys.exit(1)
x = CDLL("libX11.so.6")
xi = CDLL("libXi.so.6")
x.XOpenDisplay.restype = c_void_p
d = c_void_p(x.XOpenDisplay(None))
if not d:
    sys.exit(1)
x.XDefaultRootWindow.restype = c_ulong
root = c_ulong(x.XDefaultRootWindow(d))

class Mask(Structure):
    _fields_ = [("device", c_int), ("size", c_int), ("mask", POINTER(c_ubyte))]

class Cookie(Structure):
    _fields_ = [("type", c_int), ("serial", c_ulong), ("send", c_int),
                ("display", c_void_p), ("extension", c_int), ("kind", c_int),
                ("cookie", c_uint), ("data", c_void_p)]

class Raw(Structure):
    _fields_ = Cookie._fields_[:6] + [("time", c_ulong), ("device", c_int),
                                      ("source", c_int), ("detail", c_int)]

class Key(Structure):
    _fields_ = Cookie._fields_[:4] + [("ids", c_ulong * 4), ("coords", c_int * 4),
                                     ("state", c_uint), ("code", c_uint)]

opcode = c_int()
a, b = c_int(), c_int()
if x.XQueryExtension(d, b"XInputExtension", byref(opcode), byref(a), byref(b)):
    a.value, b.value = 2, 0
    if xi.XIQueryVersion(d, byref(a), byref(b)) == 0:
        mask = Mask(1, 2, (c_ubyte * 2)(0, 1 << 7))  # XIAllMasterDevices, XI_RawButtonPress
        xi.XISelectEvents(d, root, byref(mask), 1)

@CFUNCTYPE(c_int, c_void_p, c_void_p)
def conflict(*_):
    print("Snapling: shortcut unavailable", file=sys.stderr)
    return 0

x.XSetErrorHandler(conflict)
keys = {}
for name, mods, arg in [(b"q", 8, "--home"), (b"t", 12, "--selection"), (b"s", 12, "--snip")]:
    code = x.XKeysymToKeycode(d, x.XStringToKeysym(name))
    if code:
        keys[code] = arg
        for locks in (0, 2, 16, 18):
            x.XGrabKey(d, code, mods | locks, root, 0, 1, 1)

# X11 PRIMARY can outlive the visible selection. Never auto-submit an old
# clipboard owner. Ctrl+Alt+T remains an explicit request for PRIMARY.
fixes = c_int(-1)
try:
    xf = CDLL("libXfixes.so.3")
    if xf.XFixesQueryExtension(d, byref(fixes), byref(b)):
        xf.XFixesSelectSelectionInput(d, root, c_ulong(1), 1)
    else:
        fixes.value = -1
except OSError:
    pass
selection_time = float("-inf")
event = (c_ulong * 24)()
child = None
last = 0
while True:
    x.XNextEvent(d, byref(event))
    c = cast(event, POINTER(Cookie)).contents
    action = None
    if c.type == fixes.value:
        selection_time = time.monotonic()
    elif c.type == 2:
        action = keys.get(cast(event, POINTER(Key)).contents.code)
    elif c.type == 35 and c.extension == opcode.value and c.kind == 15 and x.XGetEventData(d, byref(event)):
        if cast(c.data, POINTER(Raw)).contents.detail == 2:
            action = "--selection" if time.monotonic() - selection_time < 6 else "--home"
            selection_time = float("-inf")
        x.XFreeEventData(d, byref(event))
    if action and time.monotonic() - last > .35 and (child is None or child.poll() is not None):
        last = time.monotonic()
        child = subprocess.Popen([sys.argv[1], action], stdin=subprocess.DEVNULL)
