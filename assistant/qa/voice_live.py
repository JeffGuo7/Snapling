"""Real previews on bundled worker. Synthetic PCM only, never a microphone."""

import sys

import psutil

from desktop import capture, click, native, synth, until


def workers(p):
    return [
        proc
        for proc in psutil.Process(p.pid).children(recursive=True)
        if proc.name() == "snapling-listen.exe"
    ]


if __name__ == "__main__":
    with native(["--lang", "zh-CN", "--demo"], pcm=synth("synthesis/task-2.wav")) as (
        page,
        host,
    ):
        assert page.evaluate("voiceModel()==='light' && state.voices.includes('light')")
        assert not workers(host)
        assert page.evaluate("""spokenSummary('汇总十付',[{name:'十付'},{name:'实付'}])==='汇总十付'
          && spokenSummary('汇总十付',[{name:'实付'},{name:'实付'}])==='汇总十付'
          && spokenSummary('替换十付',[{name:'实付'}])==='替换十付'""")
        page.fill("#command", "先保留我的输入")
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'&&!$('partial').hidden", 8)
        first = page.inner_text("#partial")
        until(page, "$('partial').textContent.length>" + str(len(first)), 6)
        assert len(workers(host)) == 1
        assert not page.evaluate("doc.changed")
        print("local live", first, page.inner_text("#partial"))
        capture(page, "dictating")
        page.keyboard.press("Escape")
        until(page, "!voice")
        assert page.input_value("#command") == "先保留我的输入" and not workers(host)
        page.fill("#command", "再算:")
        page.keyboard.press("End")
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'&&!$('partial').hidden", 8)
        click(page, "#finishVoice")
        until(page, "!voice")
        assert page.input_value("#command") == "再算:运费改成六元满一百元包邮"
        assert not page.evaluate("doc.changed") and not workers(host)
        if not page.evaluate("state.voices.includes('multi')"):
            print("PASS partial / escape / keep draft / finish")
            sys.exit(0)
        page.locator("#mic").click(button="right")
        page.locator("#menu button").filter(has_text="SenseVoice").click()
        assert page.evaluate("voiceModel()==='multi'")
        page.fill("#command", "")
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'&&!$('partial').hidden", 8)
        page.keyboard.press("Alt+m")
        until(page, "!voice", 12)
        heard = page.input_value("#command")
        assert (
            "100" in heard and not page.evaluate("doc.changed") and not workers(host)
        ), heard
        assert page.evaluate("voiceModel()==='multi'")
        print("PASS partial / escape / keep draft / finish / alternative", heard)
