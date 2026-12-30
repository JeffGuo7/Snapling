"""Windows measurement of an isolated, short-lived recognizer with synthetic input.
No live microphone, accounts or personal audio. The helper can load its model
while the user speaks. Simulate that delay, then send a checked test fixture.
"""

import json
import os
import queue
import struct
import subprocess
import sys
import threading
import time
import wave
from pathlib import Path

import psutil

QA = Path(__file__).resolve().parents[2] / "target" / "studio-qa"


def measure(exe, source, phrase, pack="light", live=False):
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
        [str(exe), "--session" if live else "--model", pack],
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
        previews = []
        responses = queue.Queue()

        def receive():
            for line in p.stdout:
                responses.put((time.perf_counter(), line))

        def expect(key):
            stamp, line = responses.get(timeout=30)
            assert key in json.loads(line), line
            return stamp, line

        try:
            if live:
                reader = threading.Thread(target=receive, daemon=True)
                reader.start()
                # Mirror the host's cadence, including at most one outstanding preview.
                when = 0.90
                while when < duration and len(previews) < 16:
                    end.wait(max(0, started + when - time.perf_counter()))
                    part = raw[: 4 + 2 * int(16000 * when)]
                    p.stdin.write(struct.pack("<I", len(part)) + part)
                    p.stdin.flush()
                    stamp, _ = expect("partial")
                    previews.append(round(1000 * (stamp - started)))
                    delay = (
                        0.95 if len(previews) < 4 else 1.6 if len(previews) < 8 else 2.6
                    )
                    when = max(when + delay, stamp - started)
            # The recognizer starts before capture in the application. No
            # final calculation is requested until the utterance finishes.
            if end.wait(max(0, started + duration - time.perf_counter())):
                raise RuntimeError("interrupted")
            released = started + duration
            if live:
                p.stdin.write(struct.pack("<I", len(raw) | 0x80000000) + raw)
                p.stdin.close()
                stamp, data = expect("text")
                p.wait(timeout=30)
                reader.join(timeout=3)
            else:
                data = p.communicate(raw, timeout=30)[0]
            elapsed = time.perf_counter() - released
        finally:
            end.set()
            if p.poll() is None:
                p.kill()
                p.wait(timeout=5)
            observer.join(3)
        assert p.returncode == 0 and not observer.is_alive() and peaks["samples"] >= 3
        transcript = json.loads(data.decode())["text"]
        assert any(v in transcript for v in phrase), transcript
    return {
        "pack": pack,
        **(
            {
                "previewsMs": previews,
                "releaseToTextMs": round(1000 * (stamp - released)),
            }
            if live
            else {}
        ),
        **{k: round(v, 2) for k, v in peaks.items()},
        "duration": round(duration, 2),
        "releaseToExitMs": round(elapsed * 1000),
    }


if __name__ == "__main__":
    exe = Path(sys.argv[1]).resolve()
    assert exe.is_file() and exe.name == "snapling-listen.exe"
    pack = sys.argv[2] if len(sys.argv) > 2 else "light"
    assert pack in {"light", "multi"}
    live = "--session" in sys.argv[3:]
    result = []
    for sample, expected in [
        ("synthesis-answer/task-1.wav", ("8元", "八元")),
        ("synthesis/task-2.wav", ("100", "一百")),
        ("synthesis-lookup/task-5.wav", ("发货清单",)),
    ]:
        row = measure(exe, sample, expected, pack, live)
        result.append(row)
        print(row, flush=True)
    (
        QA
        / (
            f"recognizer-{pack}-live.json"
            if live
            else "recognizer-cost.json"
            if pack == "multi"
            else "recognizer-light-cost.json"
        )
    ).write_text(json.dumps(result, indent=2), encoding="utf8")
