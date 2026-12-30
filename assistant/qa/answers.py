"""WebView2 regression for Chinese questions, evidence, validation and undo.

All data is from the local sample. No microphone and no model request.
"""

import sys
from pathlib import Path

from appearance import audit
from windows import close

from desktop import EXE, capture, click, enter, native, size, val


def run(exe):
    with native(["--lang", "zh-CN"], exe=exe) as (page, p):

        def check(label):
            assert page.evaluate("document.documentElement.scrollWidth<=innerWidth+1")
            assert not page.evaluate("pending || voice || online")
            audit(page, label)
            capture(page, "answers-" + label)

        page.emulate_media(color_scheme="light", reduced_motion="reduce")
        check("home")
        click(page, "#analyzeDemo")
        assert page.evaluate("state.insight?.value==='600.3' && !doc.unsaved")
        check("ranking")
        enter(page, "这款卖了几件")
        assert "点一下排行" in page.inner_text("#notice")
        click(page, ".rankItem:first-of-type")
        assert page.evaluate("active?.dataset.address==='A6'")
        assert page.locator(".rankItem[aria-current]").count() == 1
        assert "这款卖了几件" in page.get_attribute("#command", "placeholder")
        check("focus")
        enter(page, "这款卖了几件")
        assert page.evaluate(
            "state.insight?.value==='2' && state.insight.spec.filter.value==='海盐香薰'"
        )
        check("one")
        enter(page, "取消筛选")
        assert page.evaluate("state.insight?.value==='18'")
        enter(page, "那最低呢")
        assert page.evaluate("state.insight?.items[0].value==='1'")
        enter(page, "风铃茶杯卖了多少钱？")
        assert page.evaluate("state.insight?.value==='79.8' && !doc.unsaved")
        enter(page, "华东地区一共卖了多少钱")
        assert not page.evaluate("doc.unsaved || dlg.open")
        assert page.evaluate("state.insight.value==='79.8'")
        if page.evaluate("!!state.provider"):
            assert not page.evaluate("$('noticeAction').hidden")
            page.fill("#command", "继续")
            assert page.evaluate("$('notice').hidden")
        enter(page, "发货前帮我检查订单，拿不准的先问我")
        assert page.evaluate("state.insight?.type==='audit' && state.insight.askFee")
        page.emulate_media(color_scheme="dark")
        check("audit-dark")
        size(page, 405, 432, 1.5)
        check("narrow")
        enter(page, "运费按六块，顺便清理空格")
        assert page.evaluate("state.insight?.count===6 && !doc.unsaved")
        enter(page, "还是八块吧")
        assert page.evaluate("state.insight?.steps[1].value==='8' && !doc.unsaved")
        check("draft-dark")
        click(page, "#answer .answerTools button:nth-child(2)")
        assert page.evaluate("dlg.open") and "D2" in page.inner_text("dialog")
        check("review-dark")
        click(page, "#dlgActions .primary")
        assert (
            val(page, "A2") == "风铃茶杯"
            and val(page, "D2") == "8"
            and val(page, "D3") == "0"
        )
        assert page.evaluate("doc.unsaved && !state.insight")
        click(page, "#undo")
        assert not page.evaluate("doc.unsaved") and not val(page, "D2").strip()
        close(p)
        assert p.wait(10) == 0
    print(
        "PASS offline questions, current product, audit, six-cell proposal, preview and undo"
    )


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else EXE)
