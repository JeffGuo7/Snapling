"""Windows-only local experiment. Count the whole WebView2 process tree,
including auxiliary processes, not just the small host executable. No CDP,
voice, model, outbound request, keyboard events or personal documents.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path
from statistics import median

import psutil
import win32con
import win32gui
import win32process


def process_family(root):
    return [root, *root.children(recursive=True)]


def stats(processes):
    data = []
    for p in processes:
        try:
            m = p.memory_info()
            cpu = p.cpu_times()
            try:
                unique = p.memory_full_info().uss
            except (psutil.AccessDenied, AttributeError):
                unique = None
            data.append((p.name(), m.private, m.rss, cpu.user + cpu.system, unique))
        except psutil.NoSuchProcess:
            pass
    return {
        "processCount": len(data),
        "privateMiB": round(sum(x[1] for x in data) / 2**20, 2),
        "uniqueMiB": round(sum(x[4] for x in data) / 2**20, 2)
        if all(x[4] is not None for x in data)
        else None,
        "rssSumMiB": round(sum(x[2] for x in data) / 2**20, 2),
        "cpuSeconds": round(sum(x[3] for x in data), 4),
        "processes": sorted({x[0] for x in data}),
    }


def trial(exe, args, long_pause=False):
    windows = []
    env = os.environ.copy()
    for name in list(env):
        if name.startswith(("SNAPLING_", "WEBVIEW2_", "PYTHON", "NODE_")):
            env.pop(name)
    env["PATH"] = ""
    start = time.perf_counter()
    p = subprocess.Popen(
        [str(exe), *args],
        env=env,
        cwd=exe.parent,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        root = psutil.Process(p.pid)

        def visible(h, _):
            if (
                win32process.GetWindowThreadProcessId(h)[1] == p.pid
                and win32gui.IsWindowVisible(h)
                and win32gui.GetWindowText(h) == "轻划助手"
            ):
                windows.append(h)

        while not windows and time.perf_counter() - start < 15:
            win32gui.EnumWindows(visible, None)
            if not windows:
                time.sleep(0.012)
        assert len(windows) == 1 and p.poll() is None, windows
        startup = round((time.perf_counter() - start) * 1000)
        time.sleep(2.5)
        family = process_family(root)
        a = stats(family)
        time.sleep(2.5)
        family = process_family(root)
        b = stats(family)
        host = stats([root])
        assert all(
            n.lower()
            in [
                exe.name.lower(),
                "msedgewebview2.exe",
                "msedge.exe",
                "crashpad_handler.exe",
            ]
            for n in b["processes"]
        ), b
        assert win32process.GetWindowThreadProcessId(windows[0])[1] == p.pid
        win32gui.ShowWindow(windows[0], win32con.SW_MINIMIZE)
        time.sleep(3)
        assert win32gui.IsIconic(windows[0])
        minimized = stats(process_family(root))
        parked = None
        if long_pause:
            assert len(root.children()) > 0
            time.sleep(46)
            assert win32gui.IsIconic(windows[0])
            parked = stats(process_family(root))
            assert parked["processCount"] == 1, parked
            print(
                "45 s idle window, only native worker remains",
                parked["privateMiB"],
                parked["uniqueMiB"],
                flush=True,
            )
        win32gui.ShowWindow(windows[0], win32con.SW_RESTORE)
        time.sleep(1.8 if long_pause else 0.6)
        assert root.children(), "WebView failed to reappear"
        assert win32gui.IsWindowVisible(windows[0]) and not win32gui.IsIconic(
            windows[0]
        )
        family = process_family(root)
        win32gui.PostMessage(windows[0], win32con.WM_CLOSE, 0, 0)
        assert p.wait(timeout=12) == 0
        _, alive = psutil.wait_procs(family, timeout=7)
        assert not alive
        return {
            "parked": parked,
            "initialScreen": args,
            "visibleMs": startup,
            "host": host,
            "family": b,
            "minimized": minimized,
            "cpuChange2.5s": round(b["cpuSeconds"] - a["cpuSeconds"], 4),
            "aliveAfterClose": [p.pid for p in alive],
        }
    finally:
        if p.poll() is None:
            p.terminate()
            p.wait(timeout=5)


if __name__ == "__main__":
    exe = Path(sys.argv[1]).resolve()
    snapling = [
        p
        for p in psutil.process_iter(["name"])
        if p.info["name"].lower() == "snapling.exe"
    ]
    report = {
        "exeBytes": exe.stat().st_size,
        "installedBefore": stats(snapling),
        "runs": [],
    }
    for args in ([], ["--demo"], []):
        r = trial(exe, args, long_pause=bool(args) and "--park" in sys.argv)
        report["runs"].append(r)
        print(
            r["visibleMs"],
            r["family"]["privateMiB"],
            r["family"]["uniqueMiB"],
            r["minimized"]["uniqueMiB"],
            r["aliveAfterClose"],
            flush=True,
        )
    report["medianMs"] = median(x["visibleMs"] for x in report["runs"])
    report["installedAfter"] = stats(snapling)
    Path(sys.argv[2]).write_text(json.dumps(report, indent=2), encoding="utf8")
