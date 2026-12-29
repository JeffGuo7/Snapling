"""Mixed input, language and cancellation tests on the native preview."""

from windows import close

from desktop import capture, click, enter, native, size, synth, until, val, wait


def check():
    for lang, command in [
        ("zh-CN", "计算实付"),
        ("en-US", "Calculate total."),
        ("ja-JP", "支払額"),
        ("ko-KR", "결제액"),
    ]:
        with native(["--demo", "--lang", lang], pcm=synth("synthesis/task-2.wav")) as (
            page,
            p,
        ):
            enter(page, command)
            assert page.evaluate(
                "state.question?.count===3&&active.dataset.address==='D2'&&!doc.unsaved"
            )
            assert page.evaluate("cmd.value===''&&document.activeElement===cmd")
            if lang == "zh-CN":
                capture(page, "question")
            size(page, 405, 432, 1.5)
            assert page.evaluate(
                "document.querySelector('#question').scrollWidth<=document.querySelector('#question').clientWidth+1"
            )
            capture(page, "small-" + lang)
            assert page.evaluate(
                "active.getBoundingClientRect().right<=document.querySelector('#scroll').clientWidth+1"
            )
            enter(page, "??")
            assert page.evaluate("!!state.question&&!doc.unsaved")
            click(page, "#stopQuestion")
            assert page.evaluate("!state.question&&!doc.unsaved")
            assert page.input_value("#command") == command
            page.press("#command", "Enter")
            wait(page)
            if lang == "zh-CN":
                # The first reply is a whole new shipping policy, not a number.
                # It must never slip through a numeric-only clarification.
                page.keyboard.press("Alt+m")
                until(page, "voice==='listening'")
                page.keyboard.press("Alt+m")
                until(page, "!voice&&cmd.value.includes('运费')")
                page.press("#command", "Enter")
                wait(page)
                assert page.evaluate("!!state.question&&!doc.unsaved")
                page.fill("#command", "")
                synth("synthesis-answer/task-1.wav")
                page.keyboard.press("Alt+m")
                until(page, "voice==='listening'")
                page.keyboard.press("Alt+m")
                until(page, "!voice&&cmd.value.includes('8元')")
                assert page.evaluate("!doc.unsaved&&state.question?.count===3")
                page.press("#command", "Enter")
                wait(page)
                capture(page, "combined")
            else:
                enter(
                    page, {"en-US": "Use eight.", "ja-JP": "8円", "ko-KR": "8원"}[lang]
                )
            assert val(page, "F2") == "87.8"
            assert page.evaluate("!state.question&&view.steps.length===2&&doc.unsaved")
            click(page, "#undo")
            assert page.evaluate(
                "!doc.unsaved&&!state.question&&view.cols.length===5&&!view.undo"
            )
            close(p)
            assert p.wait(timeout=6) == 0
            print(
                lang,
                "PASS blank count, editable answer, cancel and restore, narrow layout, single undo",
            )


if __name__ == "__main__":
    check()
