"""User-approved examples appear as header-aware tools without a host rebuild."""

from windows import close, confirm

from desktop import capture, click, native, size, synth, until, val, wait


def run(lang):
    with native(
        ["--demo", "--lang", lang], pcm=synth("synthesis-plugin/task-1.wav")
    ) as (page, p):
        click(page, ".tryTools")
        until(page, "dlg.open")
        assert page.locator(".exampleTool").count() == 2, page.inner_text("dialog")
        if lang == "zh-CN":
            capture(page, "newtools")
        else:
            size(page, 405, 432, 1.25)
            assert page.evaluate("dlg.scrollWidth<=dlg.clientWidth+2")
        click(page, '.exampleTool[data-kind="wasm"]')
        until(page, 'dlg.open&&!!document.querySelector(".step")')
        assert page.evaluate("!state.plugins.length && !view.undo")
        if lang == "zh-CN":
            capture(page, "add-wasm")
        page.keyboard.press("Escape")
        until(page, "!pending&&!dlg.open")
        assert page.evaluate("!state.plugins.length")
        click(page, ".tryTools")
        click(page, '.exampleTool[data-kind="wasm"]')
        click(page, "#dlgActions .primary")
        assert page.evaluate(
            "state.plugins.length===1&&state.plugins[0].matches&&!doc.unsaved"
        )
        assert page.locator(".toolSuggestion").count() == 1
        if lang == "zh-CN":
            page.wait_for_timeout(2700)
            capture(page, "active-addon")
            for i in [1, 2]:
                synth(f"synthesis-plugin/task-{i}.wav")
                if i == 1:
                    assert page.evaluate(
                        "cmd.selectionStart===0&&cmd.selectionEnd===cmd.value.length"
                    )
                page.keyboard.press("Alt+m")
                until(page, "voice==='listening'")
                page.keyboard.press("Alt+m")
                until(page, "!voice&&cmd.value.includes('折')")
                print(page.input_value("#command"), flush=True)
                page.press("#command", "Enter")
                wait(page)
                assert (
                    val(page, "F4") == "11.25"
                    and page.locator(".toolSuggestion").count() == 0
                )
                click(page, "#undo")
                assert not page.evaluate("doc.unsaved")
        click(page, ".toolSuggestion")
        assert page.evaluate("dlg.open")
        assert page.locator("dialog select").nth(0).input_value() == "@B"
        assert page.locator("dialog select").nth(1).input_value() == "@C"
        click(page, "#dlgActions .primary")
        assert val(page, "F4") == "11.25" and val(page, "F2") == "39.9"
        if lang == "zh-CN":
            capture(page, "after-wasm")
        click(page, "#undo")
        page.locator("#actions").click()
        page.locator("#menu button").filter(
            has_text=page.evaluate("t('extensions')")
        ).click()
        wait(page)
        assert page.locator(".exampleTool").count() == 1
        click(page, '.exampleTool[data-kind="skill"]')
        click(page, "#dlgActions .primary")
        assert page.locator(".toolSuggestion").count() == 2
        click(page, '[data-id="sample-orders"]')
        assert val(page, "F2") == "87.8" and val(page, "G2") == ""
        assert page.evaluate("document.getElementById('suggestions').scrollLeft === 0")
        if lang == "en-US":
            capture(page, "after-skill-min")
        click(page, '[data-id="bulk-price"]')
        click(page, "#dlgActions .primary")
        assert val(page, "H4") == "11.25"
        close(p)
        confirm(p, True)
        assert p.wait(timeout=12) == 0
        print(
            "PASS",
            lang,
            "local discovery and review, cancel, contextual action and combined steps",
            flush=True,
        )


if __name__ == "__main__":
    for language in ["zh-CN", "en-US", "ja-JP", "ko-KR"]:
        run(language)
