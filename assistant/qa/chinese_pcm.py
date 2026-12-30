"""Exercise the actual optional Chinese worker at common microphone rates.

Use only generated 16-bit PCM in a private pipe. Does not enable audio capture.
"""

import json
import os
import struct
import subprocess
import sys
import wave
from array import array
from pathlib import Path

QA = Path(__file__).resolve().parents[2] / "target" / "studio-qa"


def pcm(wav, rate):
    with wave.open(str(QA / wav)) as f:
        assert (
            f.getframerate() == 16000
            and f.getsampwidth() == 2
            and f.getnchannels() == 1
        )
        data = array("h", f.readframes(f.getnframes()))
    assert sys.byteorder == "little"
    out = array("h")
    for tick in range(0, (len(data) - 1) * rate, 16000):
        i, fraction = divmod(tick, rate)
        out.append(round((data[i] * (rate - fraction) + data[i + 1] * fraction) / rate))
    return struct.pack("<I", rate) + out.tobytes()


def run(exe):
    def check(frame):
        # Two intermediate snapshots and the complete utterance.
        (rate,) = struct.unpack_from("<I", frame)
        raw = bytearray()
        for i, n in enumerate([rate, rate * 2, len(frame)]):
            part = frame[: 4 + n]
            raw.extend(struct.pack("<I", len(part) | (0x80000000 if i == 2 else 0)))
            raw.extend(part)
        p = subprocess.run(
            [str(exe), "--session", "light"],
            input=bytes(raw),
            env={**os.environ, "PATH": ""},
            capture_output=True,
            check=True,
            timeout=25,
        )
        values = [json.loads(line) for line in p.stdout.splitlines()]
        assert len(values) == 3 and all(set(d) == {"partial"} for d in values[:2]), (
            values
        )
        return values[-1]

    for rate in [16000, 44100, 48000]:
        for word, expected in [
            ("synthesis-answer/task-1.wav", "八元"),
            ("synthesis/task-2.wav", "满一百元包邮"),
            ("synthesis-lookup/task-5.wav", "发货清单"),
        ]:
            result = check(pcm(word, rate))
            print(rate, result, flush=True)
            assert expected in result["text"]
        silence = check(struct.pack("<I", rate) + bytes(rate * 4))
        assert silence == {"error": "silence"}
    print("PASS speech, interim frames, silence, 16 / 44.1 / 48 kHz")


if __name__ == "__main__":
    worker = Path(sys.argv[1]).resolve()
    assert worker.is_file() and worker.stem == "snapling-listen"
    run(worker)
