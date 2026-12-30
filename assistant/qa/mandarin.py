"""Reproducible Windows Chinese-only evaluation of the actual worker.

Supply your own local AISHELL-1 subset as a JSON list of {wav, ref}.
No downloads and no use of the microphone. Only aggregate scores are printed.
Additional evaluation dependencies: numpy and opencc-python-reimplemented.
"""

import argparse
import json
import os
import re
import statistics
import struct
import subprocess
import time
import unicodedata
import wave
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from opencc import OpenCC
from voice_samples import LOOKUP, WORDS, voices

EXTRA = [
    "帮我看看这批订单哪里不对。",
    "不含运费一共卖了多少钱？",
    "按商品统计销售额，看看哪三款卖得最好。",
    "再减掉百分之五的平台手续费。",
    "不是十五，是五十，帮我改一下。",
    "客户王小明订的蓝色杯子，数量改成十二。",
    "把没有填写的快递费按六块算，原来的别动。",
    "把发货清单的货号和商品资料对一下，重复的不要填。",
    "看一下这张表，哪里需要我拍板就问我。",
    "先不要改原来的文件，先让我看一下结果。",
    "把第二行的单价改为三十九点九元。",
    "每一单都给我留两位小数。",
]

CONVERTER = OpenCC("t2s")


def normalize(text):
    text = CONVERTER.convert(unicodedata.normalize("NFKC", text).casefold())
    for a, b in [
        ("一百五十", "150"),
        ("一百", "100"),
        ("三十九", "39"),
        ("五十", "50"),
        ("十五", "15"),
        ("十二", "12"),
        ("百分之五", "5%"),
    ]:
        text = text.replace(a, b)
    text = text.translate(str.maketrans("零一二三四五六七八九〇", "01234567890"))
    text = re.sub(r"(?<=\d)[.点](?=\d)", "·", text)
    return "".join(c for c in text if c.isalnum() or c in "%·")


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a):
        current = [i + 1]
        for j, y in enumerate(b):
            current.append(min(row[j + 1] + 1, current[-1] + 1, row[j] + int(x != y)))
        row = current
    return row[-1]


def evaluate(exe, pack, corpus, pairs, noise=False):
    times = []
    errors = chars = exact = 0
    for i, (path, ref) in enumerate(pairs):
        with wave.open(str(path)) as w:
            assert (
                w.getframerate() == 16000
                and w.getnchannels() == 1
                and w.getsampwidth() == 2
            )
            assert 0 < w.getnframes() <= 30 * 16000
            audio = w.readframes(w.getnframes())
        if noise:
            x = np.frombuffer(audio, dtype="<i2").astype(np.float32) / 32768
            std = float(np.std(x)) * 10 ** (-12 / 20)
            x = x + np.random.default_rng(i + 717).normal(
                scale=std, size=x.shape
            ).astype("float32")
            audio = (x * 32768).round().clip(-32768, 32767).astype("<i2").tobytes()
        start = time.perf_counter()
        p = subprocess.run(
            [str(exe), "--model", pack],
            env={**os.environ, "PATH": ""},
            input=struct.pack("<I", 16000) + audio,
            capture_output=True,
            check=True,
            timeout=30,
        )
        times.append(round((time.perf_counter() - start) * 1000))
        result = json.loads(p.stdout)
        if result.get("error") not in (None, "silence"):
            raise RuntimeError(result["error"])
        expected = normalize(ref)
        err = distance(expected, normalize(result.get("text", "")))
        exact += int(err == 0)
        errors += err
        chars += len(expected)
    print(
        json.dumps(
            {
                "model": pack,
                "corpus": corpus,
                "correct": exact,
                "total": len(times),
                "characters": chars,
                "CER_percent": round(100 * errors / chars, 1),
                "coldProcessMedianMs": statistics.median(times),
            }
        ),
        flush=True,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("worker", type=Path)
    parser.add_argument("--pack", choices=("light", "multi"), default="light")
    parser.add_argument("--aishell", type=Path)
    args = parser.parse_args()
    worker = args.worker.resolve(strict=True)
    assert worker.name == "snapling-listen.exe"
    with TemporaryDirectory(prefix="mandarin-fixtures-") as tmp:
        tests = [*WORDS, *LOOKUP, *EXTRA]
        pairs = list(zip(voices(Path(tmp), "Huihui", tests), tests, strict=True))
        evaluate(worker, args.pack, "orders", pairs)
        evaluate(worker, args.pack, "orders+12dB", pairs, noise=True)
    if args.aishell:
        rows = json.loads(args.aishell.read_text(encoding="utf-8"))
        utterances = [(args.aishell.parent / r["wav"], r["ref"]) for r in rows]
        evaluate(worker, args.pack, "AISHELL-1 subset", utterances)
