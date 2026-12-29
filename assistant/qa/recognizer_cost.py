"""Windows measurement of an isolated, one-shot recognizer with synthetic input.
No live microphone, accounts or personal audio. The helper can load its model
while the user speaks. Simulate that delay, then send a checked test fixture.
"""

import json
import os
import struct
import subprocess
import sys
import threading
import time
import wave
from pathlib import Path

import psutil

QA = Path(__file__).resolve().parents[2] / "target" / "studio-qa"


def measure(exe, source, phrase):
    with wave.open(str(QA / source)) as w:
        assert (
            w.getnchannels() == 1
            and w.getsampwidth() == 2
            and w.getframerate() == 16000
        )
        duration = w.getnframes() / w.getframerate()
        assert 0.25 < duration <= 30
        raw = struct.pack("<I", w.getframerate()) + w.readframes(w.getnframes())
    peaks = {"privateMiB": 0, "uniqueMiB": 0, "samples": 0}
    end = threading.Event()
    env = {**os.environ, "PATH": ""}
    started = time.perf_counter()
    with subprocess.Popen(
        [str(exe)],
        cwd=exe.parent,
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW,
    ) as p:
        proc = psutil.Process(p.pid)

        def sample():
            while not end.is_set():
                try:
                    mem = proc.memory_info()
                    peaks["privateMiB"] = max(
                        peaks["privateMiB"], mem.peak_pagefile / 2**20
                    )
                    peaks["uniqueMiB"] = max(
                        peaks["uniqueMiB"], proc.memory_full_info().uss / 2**20
                    )
                    peaks["samples"] += 1
                except (psutil.NoSuchProcess, psutil.AccessDenied):
                    break
                end.wait(0.02)

        observer = threading.Thread(target=sample, daemon=True)
        observer.start()
        try:
            # The recognizer starts before capture in the application. No
            # test data is written to its pipe until the utterance finishes.
            if end.wait(max(0, started + duration - time.perf_counter())):
                raise RuntimeError("interrupted")
            released = time.perf_counter()
            data = p.communicate(raw, timeout=30)[0]
            elapsed = time.perf_counter() - released
        finally:
            end.set()
            if p.poll() is None:
                p.kill()
                p.wait(timeout=5)
            observer.join(3)
        assert p.returncode == 0 and not observer.is_alive() and peaks["samples"] >= 3
        assert phrase in json.loads(data.decode())["text"]
    return {
        **{k: round(v, 2) for k, v in peaks.items()},
        "duration": round(duration, 2),
        "releaseToExitMs": round(elapsed * 1000),
    }


if __name__ == "__main__":
    exe = Path(sys.argv[1]).resolve()
    assert exe.is_file() and exe.name == "snapling-listen.exe"
    result = []
    for sample, expected in [
        ("synthesis-answer/task-1.wav", "8元"),
        ("synthesis/task-2.wav", "100"),
        ("synthesis-lookup/task-5.wav", "发货清单"),
    ]:
        row = measure(exe, sample, expected)
        result.append(row)
        print(row, flush=True)
    (QA / "recognizer-cost.json").write_text(
        json.dumps(result, indent=2), encoding="utf8"
    )
