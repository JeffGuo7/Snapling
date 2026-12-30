"""Rehearse the Chinese workflow on the bundled fictitious sample in WebView2.

Only a debug host with synthetic speech is used. No desktop pixels, live
microphone, clipboard, real files, online requests or account activity.
"""

from pathlib import Path
from tempfile import mkdtemp

from demo import Recording, render
from voice_samples import voices
from windows import close

from desktop import QA, click, native, size, synth, val

LINES = ["这款卖了几件？", "运费按六块，顺便清理空格。", "还是八块。"]


def record(folder):
    phrases = [str(f.relative_to(QA)) for f in voices(folder, "Huihui", LINES)]
    with native(["--lang", "zh-CN"], pcm=synth(phrases[0])) as (page, p):
        size(page, 884, 676, 1.5)
        page.emulate_media(color_scheme="light", reduced_motion="reduce")
        video = Recording(folder, page)

        def pick(selector):
            page.hover(selector)
            video.snap(0.42)
            click(page, selector)
            page.mouse.move(786, 32)

        video.caption("不含运费，一共卖了多少钱？")
        video.snap(1.32)
        pick("#analyzeDemo")
        assert page.evaluate("state.insight.value==='600.3' && !online")
        video.caption("7 笔订单，销售额 600.30 元")
        video.snap(2.05)
        pick(".rankItem:first-of-type")
        assert page.evaluate("active?.dataset.address==='A6'")
        video.caption("点一下第一名，接着问「这款」")
        video.snap(1.4)
        video.say(phrases[0], "卖了几件", True)
        video.commit()
        assert page.evaluate(
            "state.insight.value==='2' && state.insight.spec.filter.value==='海盐香薰'"
        )
        video.caption("海盐香薰卖了 2 件，点取消筛选看全部")
        video.snap(1.96)
        page.get_by_role("button", name="取消筛选", exact=True).click()
        page.wait_for_function("state.insight?.value==='18'")
        page.mouse.move(780, 31)
        video.snap(1.42)

        video.caption("打字交代下一步，缺什么先问你")
        page.focus("#command")
        for part in ["发货前", "帮我检查订单", "，拿不准的先问我"]:
            page.keyboard.insert_text(part)
            video.snap(0.4 if part[0] != "，" else 0.85)
        video.commit()
        assert page.evaluate("state.insight.askFee && state.insight.missingAddress")
        video.snap(2.05)
        video.caption("按住说话，松开后还能改文字")
        video.say(phrases[1], "清理空格", True)
        video.commit()
        assert page.evaluate("state.insight.count===6 && !doc.unsaved")
        video.snap(1.76)

        video.caption("临时改口，只改刚才提到的运费")
        video.say(phrases[2], "八块")
        video.commit()
        assert page.evaluate("state.insight.steps[1].value==='8' && !doc.unsaved")
        video.snap(1.32)
        pick("#answer .answerTools button:nth-child(2)")
        video.caption("看清要改的 6 格，再应用到草稿")
        video.snap(2.35)
        pick("#dlgActions .primary")
        assert (
            val(page, "D2") == "8" and val(page, "D3") == "0" and val(page, "D4") == "6"
        )
        video.caption("补齐空白，原有的 0 元和 6 元都保留")
        video.snap(2.52, 0.32)
        page.hover("#undo")
        video.snap(0.45)
        click(page, "#undo")
        assert page.evaluate("!doc.unsaved") and not val(page, "D2").strip()
        page.mouse.move(765, 26)
        video.caption("不满意就撤销。整个过程都在本机完成")
        video.snap(2.16, 0.25)
        assert page.evaluate("!online && doc.sample")
        video.write()
        close(p)
        assert p.wait(10) == 0


if __name__ == "__main__":
    folder = Path(mkdtemp(prefix="answers-", dir=QA))
    print(folder, flush=True)
    record(folder)
    render(folder)
