"""Windows debug timing from Finish to the final editable Chinese text.

Runs with synthetic PCM in an isolated WebView2, never against a release
binary, to avoid activating a microphone. First transcript is not executed.
"""

import json
import statistics

from desktop import QA, native, synth, until

PROBE = """() => {
 const prev = window.receive;
 window.elapsed = [];
 window.receive = msg => {
   prev(msg);
   if(msg.type==='decoding') window.decodingStamp=performance.now();
   if(msg.type==='voice' && window.stamp && !msg.error)
     window.elapsed.push([Math.round(window.decodingStamp-window.stamp),
                          Math.round(performance.now()-window.stamp)]);
 };
}"""


def run():
    with native(
        ["--lang", "zh-CN", "--demo"], pcm=synth("synthesis-answer/task-1.wav")
    ) as (page, _):
        assert page.evaluate("voiceModel()==='light'")
        page.evaluate(PROBE)
        for t in (2140, 2190, 2170, 2165, 2150, 2200, 2185, 2210):
            page.fill("#command", "")
            page.keyboard.press("Alt+m")
            until(page, "voice==='listening'")
            page.wait_for_timeout(t)
            page.evaluate("() => { window.stamp=performance.now(); stopVoice(); }")
            until(page, "!voice && !pending && !cmd.readOnly", 8)
            assert "八元" in page.input_value("#command")
            assert page.evaluate("!doc.unsaved && state.insight==null")
        results = page.evaluate("window.elapsed")
        assert len(results) == 8
    print("ms to decoding / editable text", results)
    print("medians", [statistics.median(col) for col in zip(*results, strict=True)])
    (QA / "dictation-latency.json").write_text(json.dumps(results), encoding="utf8")


if __name__ == "__main__":
    run()
