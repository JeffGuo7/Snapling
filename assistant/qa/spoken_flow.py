"""Run the actual ASR worker from the preview, then exercise the UI using
each resulting transcript. The input is 16-bit PCM, never injected text.
"""

import json
import os
import time
from pathlib import Path
from tempfile import TemporaryDirectory

from windows import close, confirm

from desktop import QA, click, native, synth, until, val, wait


def run(folder):
    os.environ["SNAPLING_QA_DESKTOP"] = str(folder)
    sample = "商品,单价,数量,运费,订单号\n  风铃茶杯   ,39.9,2,,SL-401\n白蜡木托盘,128,1,0,SL-402\n玻璃冷水壶,85.5,1,8,SL-406"
    for name in ["订单", "春季订单"]:
        (folder / (name + ".csv")).write_text(sample, encoding="utf-8")
    done = {}
    with native(pcm=synth("synthesis/task-9.wav")) as (page, p):

        def speak(i):
            synth(f"synthesis/task-{i}.wav")
            page.fill("#command", "")
            page.keyboard.press("Alt+m")
            until(page, "voice==='listening'")
            page.keyboard.press("Alt+m")
            start = time.monotonic()
            until(page, "!voice&&cmd.value.trim().length>0", 20)
            heard = page.input_value("#command")
            done[i] = {"text": heard, "ms": round(1000 * (time.monotonic() - start))}
            print(i, heard, done[i]["ms"], flush=True)
            page.press("#command", "Enter")
            wait(page)
            assert page.evaluate("document.querySelector('#notice').hidden"), (
                page.inner_text("#notice")
            )

        def demo():
            dirty = page.evaluate("!!doc?.unsaved")
            page.evaluate("request('demo')")
            if dirty:
                confirm(p, True)
            wait(page)
            assert page.evaluate("doc.changed===0&&view.total===7")

        def desktop(i):
            speak(i)
            assert page.locator("dialog .excelOption").count() == 1
            page.locator("dialog .excelOption").click()
            if page.evaluate("!!doc?.unsaved"):
                confirm(p, True)
            wait(page)

        desktop(9)
        assert (
            val(page, "D2") == "8" and val(page, "D3") == "0" and val(page, "D4") == "8"
        )
        speak(12)
        assert val(page, "D2") == "6" and val(page, "D4") == "8"
        speak(1)
        assert val(page, "F2") == "85.8"
        speak(2)
        assert val(page, "F3") == "128"
        speak(4)
        assert val(page, "C2") == "3" and val(page, "F2") == "119.7"
        speak(15)
        assert val(page, "F2") == "125.7" and val(page, "F3") == "134"
        speak(19)
        assert val(page, "F3") == "128"
        speak(14)
        until(page, "dlg.open")
        assert "339.2" in page.inner_text("dialog"), page.inner_text("dialog")
        page.keyboard.press("Escape")
        speak(20)
        until(page, "dlg.open")
        assert "F2" in page.inner_text("dialog")
        page.keyboard.press("Escape")
        demo()
        speak(5)
        assert val(page, "A2") == "风铃茶杯" and val(page, "D2") == "8"
        speak(6)
        assert val(page, "F2") == "87.8"
        click(page, '[data-address="C2"]')
        speak(11)
        assert val(page, "C2") == "5" and val(page, "F2") == "207.5"
        speak(13)
        assert val(page, "B2") == "35.91" and val(page, "F2") == "187.55"
        speak(7)
        assert val(page, "D3") == "8"
        demo()
        speak(10)
        until(page, "dlg.open")
        assert "A2" in page.inner_text("dialog") and "D2" in page.inner_text("dialog")
        page.keyboard.press("Escape")
        speak(3)
        assert val(page, "D2") == "8" and val(page, "D4") == "6"
        speak(8)
        assert val(page, "F2") == "87.8"
        demo()
        speak(16)
        assert val(page, "D2") == "6"
        desktop(17)
        assert val(page, "A2") == "风铃茶杯" and val(page, "D2") == "8"
        desktop(18)
        until(page, "dlg.open")
        assert "A2" in page.inner_text("dialog") and "D2" in page.inner_text("dialog")
        page.keyboard.press("Escape")
        close(p)
        assert p.wait(timeout=6) == 0
        assert len(done) == 20
        assert all(f.read_text(encoding="utf-8") == sample for f in folder.iterdir())
        (QA / "spoken-results.json").write_text(
            json.dumps(done, ensure_ascii=False, indent=2), encoding="utf-8"
        )
        print(
            "PASS all 20 real speech→text→document tasks with synthetic input. Both source files unchanged."
        )


if __name__ == "__main__":
    with TemporaryDirectory(dir=QA, prefix="spoken-") as tmp:
        run(Path(tmp))
