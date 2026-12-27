"""Verify a public update on a fresh, disposable GitHub-hosted Windows VM.

The first version with an updater cannot be tested from a released predecessor.
For that transition only, use a scratch build with the old Cargo version.
Release binaries contain no override for the version, hosts or package digest.
"""

import ctypes as ct
from ctypes import wintypes as wt
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
import winreg


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


ROOT = Path(__file__).resolve().parents[1]
info = json.loads((ROOT / "website/release.json").read_text(encoding="utf8"))
version = info["version"]
require(
    os.environ.get("GITHUB_ACTIONS") == "true"
    and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
    and os.environ.get("GITHUB_REPOSITORY") == "JeffGuo7/Snapling"
    and os.environ.get("GITHUB_REF") == "refs/tags/v" + version
    and os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch",
    "Manual test for a public tag on a GitHub-hosted Windows runner only",
)

local = Path(os.environ["LOCALAPPDATA"])
folder = local / "Programs/Snapling"
exe = folder / "snapling.exe"
app_key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Snapling"
u = ct.windll.user32
u.SetProcessDpiAwarenessContext(ct.c_void_p(-4))
u.FindWindowW.restype = wt.HWND
u.GetWindowThreadProcessId.argtypes = (wt.HWND, ct.POINTER(wt.DWORD))
u.PostMessageW.argtypes = (wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
u.GetClientRect.argtypes = (wt.HWND, ct.POINTER(wt.RECT))
u.IsWindowVisible.argtypes = (wt.HWND,)
u.GetWindowTextW.argtypes = (wt.HWND, wt.LPWSTR, ct.c_int)
window_class = "Snapling.Light.1"


def installed():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, app_key) as key:
            return winreg.QueryValueEx(key, "DisplayVersion")[0]
    except FileNotFoundError:
        return None


def pid(window):
    number = wt.DWORD()
    if window:
        u.GetWindowThreadProcessId(window, ct.byref(number))
    return number.value


def locate(title, owner=None):
    window = u.FindWindowW(window_class, title)
    return window if window and (owner is None or pid(window) == owner) else None


def wait(check, seconds=25):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        value = check()
        if value:
            return value
        time.sleep(0.08)
    raise TimeoutError(f"Window condition failed at {check.__code__.co_firstlineno}")


def post(window, owner, message, w=0, l=0):
    require(owner and pid(window) == owner, "Wrong window owner")
    require(u.PostMessageW(window, message, w, l), "Message failed")


def name(window):
    buf = ct.create_unicode_buffer(400)
    u.GetWindowTextW(window, buf, len(buf))
    return buf.value


def click(panel, owner):
    rect = wt.RECT()
    require(u.GetClientRect(panel, ct.byref(rect)), "Missing About window")
    # Middle of the check/update button, scaled to the current work area.
    x, y = round(rect.right * 320 / 420), round(rect.bottom * 98 / 368)
    post(panel, owner, 0x201, 1, x | (y << 16))


def check_about(owner, expected):
    host = wait(lambda: locate("轻划", owner))
    bar = wait(lambda: locate("轻划输入栏", owner))
    if not u.IsWindowVisible(bar):
        post(host, owner, 0x8008)
    wait(lambda: u.IsWindowVisible(bar))
    post(bar, owner, 0x201, 1, 20 | (20 << 16))
    panel = wait(lambda: locate("About Snapling", owner))
    wait(lambda: u.IsWindowVisible(panel))
    click(panel, owner)
    try:
        wait(lambda: expected in name(panel) or "Retry" in name(panel), 90)
    finally:
        print("About status:", name(panel), flush=True)
    require(expected in name(panel), "Unexpected check response")
    return panel


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def scratch_version():
    # Patching only Cargo metadata, in this throwaway checkout. No changes to
    # the update client, the installer or the real snapling.net manifest.
    for filename in ("Cargo.toml", "Cargo.lock"):
        path = ROOT / filename
        data = path.read_text(encoding="utf8")
        needle = f'name = "snapling"\nversion = "{version}"'
        require(data.count(needle) == 1, "Unexpected Cargo package metadata")
        path.write_text(
            data.replace(needle, 'name = "snapling"\nversion = "0.9.2"'), encoding="utf8", newline="\n"
        )
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--bin", "snapling"], check=True, cwd=ROOT
    )
    folder.mkdir(parents=True)
    shutil.copyfile(ROOT / "target/release/snapling.exe", exe)
    print("First transition: test build reporting 0.9.2, not the published 0.9.2 client.", flush=True)


require(
    not (folder.exists() or installed() or locate("轻划") or list(local.glob("SnaplingUpdate-*"))),
    "Expected a clean VM",
)
if version == "0.10.0":
    scratch_version()
else:
    # Future tests can start from the first public version with this feature.
    original = Path(os.environ["RUNNER_TEMP"]) / "baseline/Snapling-Setup-x64.exe"
    require(
        sha(original) == "8281cf560b8cc1ae9ee9d6309680bb2da92c529b3561167fcab9fbfa8f441730",
        "Incorrect baseline",
    )
    subprocess.run([str(original), "/S"], check=True, timeout=90)
    require(installed() == "0.10.0", "Wrong baseline")
before = sha(exe)
prefs = folder / "preferences.json"
prefs.write_bytes(b'{"language":"en-US","fontSize":18}')
plugins = folder / "plugins.json"
plugins.write_bytes(b'{"schema":1,"plugins":[],"home":[]}')
keep = {file: sha(file) for file in [prefs, plugins]}
app = subprocess.Popen([str(exe), "--background"], cwd=folder, creationflags=subprocess.CREATE_NO_WINDOW)
panel = check_about(app.pid, f"v{version} ")
require("Update and restart" in name(panel), "Expected a separate update action")
require(sha(exe) == before and app.poll() is None, "Checking alone installed an update")
click(panel, app.pid)
deadline = time.monotonic() + 420
last = ""
while app.poll() is None and time.monotonic() < deadline:
    title = name(panel)
    if title and title != last:
        print(title, flush=True)
        last = title
    require("Retry" not in title, "Download or handoff failed")
    time.sleep(0.25)
require(app.wait(timeout=10) == 0, "Old application did not exit")
host = wait(lambda: locate("轻划"), 60)
new_pid = pid(host)
require(new_pid and new_pid != app.pid, "Application did not relaunch")
require(installed() == version and sha(exe) != before, "Wrong installed version or stale EXE")
wait(lambda: not list(local.glob("SnaplingUpdate-*")) and not list(local.glob("SnaplingSetup-*")))
require(all(sha(file) == digest for file, digest in keep.items()), "User data changed")
if version == "0.10.0":
    # A subsequent check from the unmodified public client must not offer itself.
    panel = check_about(new_pid, "You're up to date")
    post(panel, new_pid, 0x100, 27)
post(host, new_pid, 0x8006)
wait(lambda: not locate("轻划"))
print(f"Passed user-initiated check, public download, replacement and restart to {version}.")
