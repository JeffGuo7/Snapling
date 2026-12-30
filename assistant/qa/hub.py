"""Isolated Windows hub interaction checks. No network approval, microphone or clipboard."""

import os

from desktop import QA, ROOT, native, synth, until

EXE = ROOT / "target/debug/snapling-hub.exe"
READY = 'document.body.dataset.ready==="true"'


def run():
    os.environ["SNAPLING_QA_WEB"] = "1"
    with native(
        ["--lang", "zh-CN"], EXE, pcm=synth("synthesis/task-2.wav"), ready=READY
    ) as (page, _):
        page.screenshot(path=QA / "hub-home.png")

        def submit(text):
            page.fill("#draft", text)
            page.press("#draft", "Enter")
            until(page, "!busy")

        submit("mcp 43123")
        assert "127.0.0.1:43123/mcp" in page.inner_text("#result")
        page.click("#back")
        submit("整理文件")
        assert "system.save" in page.inner_text("#detail")
        page.click("#back")
        submit("帮我算一下 (128+32)*0.85")
        assert page.inner_text("#result") == "136"
        page.click("#next")
        assert page.input_value("#draft") == "136"
        page.fill("#draft", "36 km/h to m/s")
        page.click('[data-id="system.units"]')
        until(page, "!busy")
        assert page.inner_text("#result") == "10 m/s"
        page.keyboard.press("Escape")
        page.keyboard.press("Escape")
        page.fill("#draft", "请写一个小故事")
        page.click('[data-id="system.answer"]')
        until(page, "!busy")
        if page.evaluate("!!review"):
            assert page.inner_text("#result") == "请写一个小故事"
            page.fill("#draft", "新任务")
            assert page.is_hidden("#panel")
        page.click("#refresh")
        until(page, "!busy")
        page.fill("#draft", "前后")
        page.evaluate("draft.setSelectionRange(1,1)")
        page.click("#mic")
        until(
            page,
            "voice && document.querySelector('#message').textContent.includes('正在听')",
        )
        page.wait_for_timeout(480)
        page.click("#go")
        until(page, "!voice", 25)
        heard = page.input_value("#draft")
        print("ASR:", heard, page.inner_text("#message"), flush=True)
        assert heard.startswith("前") and heard.endswith("后") and len(heard) > 3
        page.click("#mic")
        page.keyboard.press("Escape")
        until(page, "!voice", 20)
        assert page.input_value("#draft") == heard
        print("Typed, manual, review and voice continuity passed")


if __name__ == "__main__":
    run()
