"""Test the real debug webview against an isolated, synthetic desktop."""

import os
from pathlib import Path
from tempfile import TemporaryDirectory

from windows import close, confirm

from desktop import QA, capture, click, enter, native, size, until, val, wait


def run(d):
    # In debug builds only, desktop lookup is redirected at the Rust boundary.
    os.environ["SNAPLING_QA_DESKTOP"] = str(d)
    path = d / "订单.csv"
    fixture = (
        "订单号,商品,单价,数量,运费\nSL-401,棉麻托盘,39.9,2,\nSL-402,白蜡木,128,1,6"
    )
    path.write_bytes(fixture.encode("gb18030"))
    (d / "库存.tsv").write_text("编号\t库存\nK1\t7", encoding="utf8")
    (d / "~$订单.xlsx").write_bytes(b"excluded")
    (d / "private.md").write_bytes(b"excluded")
    with native() as (page, p):
        capture(page, "home-latest")
        original = "打开桌面上的订单，把空白运费填成八元"
        enter(page, original)
        until(page, "dlg.open&&document.querySelectorAll('.excelOption').length===1")
        assert page.input_value("#dlgBody input") == "把空白运费填成八元"
        assert "private" not in page.inner_text("#dialog")
        capture(page, "desk-voice")
        page.keyboard.press("Escape")
        wait(page)
        until(
            page,
            "!dlg.open&&!pending&&!doc&&!document.querySelector('#dlgBody').innerHTML",
        )
        assert page.input_value("#command") == original
        enter(page, original)
        click(page, ".excelOption")
        until(page, "dlg.open&&!!document.querySelector('dialog select')")
        capture(page, "encoding")
        assert "棉麻托盘" in page.inner_text("dialog .example")
        click(page, "#dlgActions .primary")
        until(page, "!pending&&doc?.name==='订单.csv'&&view.changed===1")
        assert val(page, "E2") == "8" and val(page, "E3") == "6"
        enter(page, "计算实付")
        assert val(page, "F2") == "87.8"
        enter(page, "把订单号为SL-401的数量改成三件")
        assert val(page, "F2") == "127.7" and page.evaluate(
            "active.dataset.address==='D2'"
        )
        enter(page, "把这一格改成4")
        assert val(page, "F2") == "167.6"
        assert page.evaluate("!doc.canReplace")
        assert path.read_bytes() == fixture.encode("gb18030")
        capture(page, "desk-table")
        close(p)
        confirm(p, True)
        assert p.wait(timeout=12) == 0
        print(
            "PASS local Desktop lookup → filename confirmation → GB18030 preview → action + unique lookup + focused follow-up"
        )
    with native() as (page, p):
        enter(page, "轻划，帮我打开桌面上那个表，帮我计算实付")
        until(page, "dlg.open&&document.querySelectorAll('.excelOption').length===2")
        assert page.input_value("#dlgBody input") == "帮我计算实付"
        capture(page, "no-filename")
        page.locator(".excelOption").filter(has_text="订单.csv").click()
        wait(page)
        click(page, "#dlgActions .primary")
        until(page, "state.question?.count===1")
        enter(page, "八元")
        assert val(page, "F2") == "87.8"
        close(p)
        confirm(p, True)
        assert p.wait(timeout=12) == 0
        print(
            "PASS omitted desktop filename, choose file, kept task, local clarification"
        )
    with native([str(d / "库存.tsv")]) as (page, p):
        size(page, 405, 432, 1.25)
        click(page, "#grid thead th button")
        until(page, "dlg.open&&!pending")
        assert "库存" in page.inner_text(".headerPreview")
        assert page.evaluate("dlg.scrollWidth<=dlg.clientWidth+2")
        capture(page, "header-select")
        page.select_option("dialog select", "2")
        assert "K1" in page.inner_text(".headerPreview")
        click(page, "#dlgActions .primary")
        assert page.evaluate("view.header===2&&!doc.unsaved")
        click(page, "#grid thead th button")
        page.select_option("dialog select", "1")
        click(page, "#dlgActions .primary")
        assert page.evaluate("view.header===1&&!doc.unsaved")
        close(p)
        assert p.wait(timeout=12) == 0
        print("PASS switch previewed header rows at minimum size")
    with native() as (page, p):
        page.keyboard.press("Control+Shift+d")
        until(page, "dlg.open&&document.querySelectorAll('.excelOption').length===2")
        path.write_text("changed deliberately", encoding="utf8")
        page.locator(".excelOption").filter(has_text="订单.csv").click()
        until(
            page,
            "!pending&&!doc&&document.querySelector('#noticeText').innerText===t('conflict')",
        )
        close(p)
        assert p.wait(timeout=12) == 0
    with native([str(path), str(d / "库存.tsv")]) as (page, p):
        assert page.evaluate(
            "!doc&&document.querySelector('#noticeText').innerText===t('oneFile')"
        )
        close(p)
        assert p.wait(timeout=12) == 0
    print("PASS current file changed during confirmation, multi-file launch refused")


if __name__ == "__main__":
    with TemporaryDirectory(dir=QA, prefix="picker-") as tmp:
        run(Path(tmp))
