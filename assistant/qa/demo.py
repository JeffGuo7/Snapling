"""Record the real Windows rehearsal on a synthetic Desktop, with synthetic speech.
Everything remains under target/studio-qa. No private desktop pixels, live mic or network.
"""

import json
import os
import subprocess
import time
import wave
from pathlib import Path
from tempfile import mkdtemp

import openpyxl
from sample import create
from windows import choose, close

from desktop import QA, click, native, synth, until, val, wait


class Recording:
    def __init__(self, directory, page):
        self.page = page
        self.directory = directory
        self.frames = []
        self.captions = []
        self.seconds = 0.0
        self.audio = []
        self.res = (1326, 1014)

    def caption(self, text):
        self.captions.append((self.seconds, text))

    def snap(self, duration, delay=0.075):
        if delay:
            self.page.wait_for_timeout(round(delay * 1000))
        name = f"f{len(self.frames):03}.png"
        b = self.page.screenshot(path=self.directory / name)
        width = int.from_bytes(b[16:20], "big")
        height = int.from_bytes(b[20:24], "big")
        assert width * 676 == height * 884 or abs(width / height - 884 / 676) < 0.005
        self.frames.append((name, duration))
        self.seconds += duration

    def say(self, filename, expected, hold=False):
        source = QA / filename
        synth(filename)
        with wave.open(str(source)) as w:
            length = w.getnframes() / w.getframerate()
        mic = self.page.locator("#mic")
        if hold:
            mic.hover()
            self.page.mouse.down()
        else:
            self.page.keyboard.press("Alt+m")
        until(self.page, "voice==='listening'")
        self.audio.append((self.seconds, filename))
        begin = self.seconds
        frames = []
        start = time.monotonic()
        while time.monotonic() - start < length:
            frames.append((time.monotonic() - start, len(self.frames)))
            self.snap(0, delay=0.025)
        assert frames
        for i, (at, idx) in enumerate(frames):
            end = frames[i + 1][0] if i + 1 < len(frames) else length
            self.frames[idx] = (self.frames[idx][0], end - at)
        self.seconds = begin + length
        if hold:
            self.page.mouse.up()
        else:
            self.page.keyboard.press("Alt+m")
        until(self.page, "!voice && !pending", 20)
        txt = self.page.input_value("#command")
        variants = {"8元": ("八元", "8元"), "100": ("一百", "100")}
        assert any(x in txt for x in variants.get(expected, (expected,))), txt
        print("Recognized", txt)
        self.snap(1.35)

    def commit(self):
        self.page.press("#command", "Enter")
        wait(self.page)

    def write(self):
        (self.directory / "timeline.json").write_text(
            json.dumps(
                {
                    "captions": self.captions,
                    "frames": self.frames,
                    "audio": self.audio,
                    "duration": self.seconds,
                },
                ensure_ascii=False,
                indent=1,
            ),
            encoding="utf8",
        )


def record(folder):
    source = folder / "春季订单.xlsx"
    result = folder / "春季订单 · 已核对.xlsx"
    create(source)
    before = source.read_bytes()
    os.environ["SNAPLING_QA_DESKTOP"] = str(folder)
    with native(pcm=synth("synthesis-answer/task-1.wav")) as (page, p):
        dev = page.context.new_cdp_session(page)
        dev.send(
            "Emulation.setDeviceMetricsOverride",
            {"width": 884, "height": 676, "deviceScaleFactor": 1.5, "mobile": False},
        )
        video = Recording(folder, page)
        video.caption("打字交代任务，选中要处理的表格")
        video.snap(0.8, 0.3)
        for i, part in enumerate(
            ("打开桌面上的", "春季订单，", "清理首尾空格，", "然后计算实付")
        ):
            page.keyboard.insert_text(part)
            video.snap(0.33 if i < 3 else 1.25)
        video.commit()
        until(page, "dlg.open")
        assert page.locator(".excelOption").count() == 1
        page.hover(".excelOption")
        video.snap(1.45)
        click(page, ".excelOption")
        until(page, "!!state.question&&!pending")
        assert page.evaluate("state.question.count===3&&!doc.unsaved")
        assert val(page, "B8") == "9.8"
        video.caption("缺了三笔运费，轻划先问一句")
        video.snap(2.3, 0.22)
        video.caption("说出金额，确认转写后继续计算")
        video.say("synthesis-answer/task-1.wav", "8元")
        assert page.evaluate("!!state.question&&!doc.unsaved")
        video.commit()
        assert val(page, "F2") == "87.8" and val(page, "A2") == "风铃茶杯"
        video.snap(2.0, 0.32)
        video.caption("按住麦克风，接着改运费规则")
        video.say("synthesis/task-2.wav", "100", True)
        assert val(page, "F2") == "87.8"
        video.commit()
        assert val(page, "F2") == "85.8" and val(page, "D2") == "6"
        video.snap(1.75, 0.36)
        video.caption("双击改数量，满百免邮和实付一起更新")
        page.locator('[data-address="C2"]').dblclick()
        video.snap(0.45)
        page.fill("#grid input", "3")
        video.snap(0.68)
        page.press("#grid input", "Enter")
        wait(page)
        assert val(page, "F2") == "119.7" and val(page, "D2") == "0"
        video.snap(2, 0.34)
        page.hover("#undo")
        video.snap(0.55)
        click(page, "#undo")
        assert val(page, "F2") == "85.8"
        video.caption("可以随时撤销、重做，逐格对照")
        video.snap(0.94, 0.25)
        click(page, "#redo")
        assert val(page, "F2") == "119.7"
        video.snap(1.1, 0.28)
        page.hover("#activityAction")
        video.snap(0.35)
        click(page, "#activityAction")
        until(page, "dlg.open")
        video.snap(2.6, 0.25)
        page.keyboard.press("Escape")
        until(page, "!dlg.open")
        page.hover("#copy")
        video.caption("确认后保存 Excel 副本，原文件保留")
        video.snap(0.98)
        page.locator("#copy").click()
        choose(p, result)
        wait(page)
        assert result.exists() and page.evaluate("!doc.unsaved")
        page.mouse.move(16, 427)
        video.snap(2.45, 0.42)
        video.write()
        close(p)
        assert p.wait(timeout=10) == 0
    assert before == source.read_bytes()
    book = openpyxl.load_workbook(result)
    s = book.active
    assert s["C2"].value == 3 and s["D2"].value == 0 and s["F2"].value == 119.7
    assert s["A2"].value == "风铃茶杯" and s["F8"].value == 55
    assert s["F1"].value == "实付" and s.freeze_panes == "B2"
    print("PASS original untouched, XLSX reopened with linked values, layout preserved")


def record_match(folder):
    """One utterance from a clean window to an auditable, partial fill."""
    from match import build, check_result

    source = folder / "发货清单.xlsx"
    result = folder / "发货清单 · 已补全.xlsx"
    build(source)
    before = source.read_bytes()
    os.environ["SNAPLING_QA_DESKTOP"] = str(folder)
    audio = "synthesis-lookup/task-5.wav"
    with native(pcm=synth(audio)) as (page, p):
        dev = page.context.new_cdp_session(page)
        dev.send(
            "Emulation.setDeviceMetricsOverride",
            {"width": 884, "height": 676, "deviceScaleFactor": 1.5, "mobile": False},
        )
        video = Recording(folder, page)
        video.caption("告诉轻划，哪份文件要补哪些内容")
        page.hover("#mic")
        video.snap(0.88, 0.25)
        video.say(audio, "发货清单", True)
        video.commit()
        until(page, "dlg.open")
        assert page.locator(".excelOption").count() == 1
        video.caption("先核对文件名，也可以改这句指令")
        page.hover(".excelOption")
        video.snap(2.16, 0.23)
        click(page, ".excelOption")
        until(page, "dlg.open && !!document.querySelector('.lookupTabs') && !pending")
        assert page.evaluate("!doc.unsaved && !view.changed")
        assert "风铃茶杯" in page.inner_text(".lookupList")
        video.caption("每个待填的值都能查到来源")
        page.mouse.move(745, 126)
        video.snap(2.74, 0.3)
        page.hover(".lookupTabs [data-target=skipped]")
        video.snap(0.43)
        click(page, ".lookupTabs [data-target=skipped]")
        video.caption("同号多条，或缺少资料，留空等人判断")
        page.mouse.move(751, 137)
        assert page.locator(".lookupWhy").count() == 5
        video.snap(2.64, 0.26)
        page.hover("#dlgActions .primary")
        video.snap(0.52)
        click(page, "#dlgActions .primary")
        assert val(page, "B2") == "风铃茶杯" and val(page, "B5") == ""
        video.caption("一次补 7 格，原有名称和单价保留")
        video.snap(1.85, 0.22)
        page.hover("#noticeAction")
        video.snap(0.47)
        click(page, "#noticeAction")
        assert page.evaluate("active?.dataset.address==='B5'")
        video.caption("直接定位缺口，核对后再保存副本")
        video.snap(1.58, 0.22)
        page.hover("#copy")
        video.snap(0.6)
        page.locator("#copy").click()
        choose(p, result)
        wait(page)
        assert page.evaluate("doc.copySaved && !doc.unsaved")
        page.mouse.move(280, 393)
        video.snap(1.94, 0.35)
        video.write()
        close(p)
        assert p.wait(timeout=10) == 0
    assert before == source.read_bytes()
    check_result(result)
    print(
        "PASS spoken desktop picker, 7 verified matches, 5 exceptions, workbook preserved"
    )


def render(folder):
    data = json.loads((folder / "timeline.json").read_text(encoding="utf8"))
    frames = data["frames"]
    duration = data["duration"]
    concat = "ffconcat version 1.0\n" + "".join(
        f"file {file}\nduration {seconds:.6f}\n" for file, seconds in frames
    )
    concat += "file " + frames[-1][0] + "\n"
    (folder / "frames.txt").write_text(concat, encoding="ascii")
    header = """[Script Info]
ScriptType: v4.00+
PlayResX: 1440
PlayResY: 1200
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Copy,Microsoft YaHei,39,&H00F4FBF9,&H00FFFFFF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,0,0,4,63,10,0,1
Style: Number,Segoe UI Semibold,30,&H00B2EBC5,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,6,10,61,0,1
Style: Tag,Microsoft YaHei,24,&H00B7C5B1,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,4,63,10,0,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""

    def timestamp(t):
        return f"0:00:{round(t * 100) // 100:02}.{round(t * 100) % 100:02}"

    captions = data["captions"]
    info = header
    for i, (start, line) in enumerate(captions):
        end = captions[i + 1][0] if i + 1 < len(captions) else duration
        for style, x, y, text in (
            ("Copy", 59, 1104, line),
            ("Number", 1380, 1104, f"{i + 1:02}   /   {len(captions):02}"),
        ):
            info += f"Dialogue: 0,{timestamp(start)},{timestamp(end)},{style},,0,0,0,,{{\\pos({x},{y})}}{text}\n"
    info += f"Dialogue: 0,0:00:00.00,{timestamp(duration)},Tag,,0,0,0,,{{\\pos(60,1156)}}轻划助手     /     Windows 本地预览     ·     示例表格与合成语音     ·     操作节选\n"
    (folder / "captions.ass").write_text(info, encoding="utf-8-sig")
    flags = [
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "warning",
        "-y",
        "-f",
        "concat",
        "-i",
        "frames.txt",
    ]
    filters = [
        "[0:v]fps=24,scale=1326:1014:flags=lanczos,setsar=1,pad=1440:1200:57:40:0x0d3032,ass=captions.ass,format=yuv420p[v]"
    ]
    sources = ""
    for i, (at, filename) in enumerate(data["audio"], 1):
        flags.extend(["-i", str(QA / filename)])
        sources += f"[a{i}]"
        filters.append(f"[{i}:a]aresample=44100,adelay={round(at * 1000)}:all=1[a{i}]")
    filters.append(
        f"{sources}amix=inputs={len(data['audio'])}:normalize=0,alimiter=limit=0.94,apad[a]"
    )
    flags += [
        "-filter_complex",
        ";".join(filters),
        "-map",
        "[v]",
        "-map",
        "[a]",
        "-threads",
        "4",
        "-t",
        f"{duration:.4f}",
        "-c:v",
        "libx264",
        "-crf",
        "16",
        "-preset",
        "fast",
        "-c:a",
        "aac",
        "-b:a",
        "128k",
        "-movflags",
        "+faststart",
        "demo.mp4",
    ]
    subprocess.run(flags, cwd=folder, check=True, timeout=160)
    probe = subprocess.check_output(
        ["ffprobe", "-loglevel", "error", "-show_streams", "-of", "json", "demo.mp4"],
        cwd=folder,
    )
    streams = json.loads(probe)["streams"]
    assert {s["codec_name"] for s in streams} == {"h264", "aac"}
    assert all(abs(float(s["duration"]) - duration) < 0.12 for s in streams)
    print(
        "Real WebView frames:",
        len(frames),
        "runtime",
        round(duration, 2),
        "video bytes",
        (folder / "demo.mp4").stat().st_size,
    )


if __name__ == "__main__":
    import sys

    if sys.argv[1:] in ([], ["--match"]):
        directory = Path(mkdtemp(prefix="rehearsal-", dir=QA))
        print(directory, flush=True)
        (record_match if "--match" in sys.argv else record)(directory)
    else:
        directory = (QA / sys.argv[1]).resolve()
        assert directory.parent == QA.resolve() and directory.name.startswith(
            "rehearsal-"
        )
    render(directory)
