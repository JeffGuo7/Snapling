"""Optional Windows QA. Generate spoken commands with the installed system voice.
No user recordings and no network. These inputs are not shipped in the application.
"""

import json
import os
import struct
import subprocess
import wave

from win32com.client import Dispatch

from desktop import QA, ROOT

WORDS = [
    "计算实付，单价乘以数量，加运费。",
    "运费改成六元，满一百元包邮。",
    "请帮我把空白运费填成八元。",
    "把第二行的数量改成三。",
    "清理首尾空格，然后把空白运费填成八元。",
    "计算实付金额。",
    "把运费改成八元。",
    "单价乘以数量加运费。",
    "打开桌面上的订单，把空白运费填成八元。",
    "请帮我检查一下这张表。",
    "把这一格改成五件。",
    "把刚才填的改成六元。",
    "把单价打九折。",
    "汇总实付。",
    "改成满一百五十元包邮。",
    "请帮我把当前表格里的空白运费填成六元。",
    "把桌面上的春季订单，清理首尾空格，然后把空白运费填成八元。",
    "打开桌面上的春季订单，检查表格。",
    "撤销上一步。",
    "查看改动。",
]

LOOKUP = [
    "按货号从商品资料补全商品名和单价。",
    "请帮我按货号补全商品名和单价。",
    "从商品资料按货号补全商品名和单价。",
    "按编号补全。",
    "打开桌面上的发货清单，按货号补全商品名和单价。",
    "按货号匹配补全商品名和单价。",
]

ENGLISH = [
    "Please check this table.",
    "Trim spaces, then fill blank shipping with eight.",
    "Calculate total.",
    "Shipping six, free from one hundred.",
    "Set this cell to three.",
    "Show changes.",
    "Undo.",
    "Sum total.",
    "Change that to six.",
    "Mark duplicates in order.",
]


def voices(out, voice="Huihui", words=WORDS):
    tts = Dispatch("SAPI.SpVoice")
    lang = next((v for v in tts.GetVoices() if voice in v.GetDescription()), None)
    if lang is None:
        raise RuntimeError(
            f"Optional: install Microsoft {voice} Desktop for synthetic voice QA"
        )
    tts.Voice = lang
    tts.Rate = 0
    out.mkdir(parents=True, exist_ok=True)
    for i, text in enumerate(words, 1):
        stream = Dispatch("SAPI.SpFileStream")
        stream.Format.Type = 18  # SAFT16kHz16BitMono
        path = out / f"task-{i}.wav"
        stream.Open(str(path), 3, False)
        try:
            tts.AudioOutputStream = stream
            tts.Speak(text, 0)
        finally:
            stream.Close()
        with wave.open(str(path), "rb") as w:
            assert w.getnchannels() == 1 and w.getsampwidth() == 2
            assert w.getframerate() == 16000
        yield path


def recognize(path, exe=None):
    if exe is None:
        exe = ROOT / "speech" / "target" / "release" / "snapling-listen.exe"
    with wave.open(str(path), "rb") as w:
        raw = struct.pack("<I", w.getframerate()) + w.readframes(w.getnframes())
    env = {**os.environ, "PATH": ""}
    model = "light" if (exe.parent / "paraformer" / "tokens.txt").is_file() else "multi"
    job = subprocess.run(
        [str(exe), "--model", model],
        input=raw,
        env=env,
        timeout=30,
        capture_output=True,
        check=True,
    )
    return json.loads(job.stdout.decode())["text"]


def run():
    results = []
    for source in voices(QA / "synthesis"):
        transcript = recognize(source)
        results.append(transcript)
        print(source.name, transcript, flush=True)
    (QA / "synthesis" / "transcripts.json").write_text(
        json.dumps(results, ensure_ascii=False), encoding="utf-8"
    )
    assert "运费" in results[1] and any(n in results[1] for n in ("100", "一百"))
    # desktop.synth() reads this command when no specific file is passed.
    path = QA / "task-2.wav"
    if not path.exists():
        path.write_bytes((QA / "synthesis" / "task-2.wav").read_bytes())


if __name__ == "__main__":
    import sys

    if "--lookup" in sys.argv:
        for file in voices(
            QA / "synthesis-lookup",
            "Huihui",
            LOOKUP,
        ):
            print(recognize(file), flush=True)
    elif "--plugin" in sys.argv:
        for file in voices(
            QA / "synthesis-plugin", "Huihui", ["运行满三件打九折。", "满三件打九折。"]
        ):
            print(recognize(file), flush=True)
    elif "--copy" in sys.argv:
        for file in voices(
            QA / "synthesis-copy", "Huihui", ["请帮我保存副本。", "另存一份。"]
        ):
            print(recognize(file), flush=True)
    elif "--answer" in sys.argv:
        for file in voices(
            QA / "synthesis-answer", "Huihui", ["统一填八元。", "八元。"]
        ):
            print(recognize(file), flush=True)
    elif "--en" in sys.argv:
        result = []
        for file in voices(QA / "synthesis-en", "Zira", ENGLISH):
            text = recognize(file)
            print(text, flush=True)
            result.append(text)
        (QA / "synthesis-en" / "transcripts.json").write_text(
            json.dumps(result, ensure_ascii=False), encoding="utf-8"
        )
    else:
        run()
