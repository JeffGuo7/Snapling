"""Generate a synthetic, multi-sheet Excel fixture, verify with a second reader."""

import sys
from pathlib import Path
from zipfile import ZipFile


def create(folder: Path) -> None:
    import xlsxwriter

    folder.mkdir(parents=True, exist_ok=True)
    with xlsxwriter.Workbook(folder / "orders.xlsx") as book:
        title = book.add_format(
            {"bold": True, "bg_color": "#006E60", "font_color": "#FFFFFF"}
        )
        money = book.add_format({"num_format": "¥#,##0.00", "bg_color": "#F1FFF9"})
        sheet = book.add_worksheet("订单")
        sheet.freeze_panes(1, 1)
        sheet.set_column("A:F", 15)
        sheet.write_row(0, 0, ["货号", "单价", "数量", "运费", "备注", "小计"], title)
        for i, row in enumerate(
            [
                ["0001", 19.95, 2, None, "=文字"],
                ["0002", 8, 1, 9, "手工"],
                ["保留行", 12, 1, None, "隐藏"],
                ["0003", 10, 3, None, "<测试>"],
            ],
            1,
        ):
            sheet.write_string(i, 0, row[0])
            sheet.write(i, 1, row[1], money)
            sheet.write(i, 2, row[2])
            sheet.write(i, 3, row[3], money)
            sheet.write_string(i, 4, row[4])
            sheet.write_formula(i, 5, f"=B{i + 1}*C{i + 1}", money, row[1] * row[2])
        sheet.set_row(3, None, None, {"hidden": True})
        sheet.autofilter(0, 0, 4, 5)
        sheet.data_validation(
            "C2:C5", {"validate": "integer", "criteria": ">", "value": 0}
        )
        notes = book.add_worksheet("说明")
        notes.merge_range("A1:D1", "另一个工作表保持原样", title)
        notes.write_string("A2", "保留")
        notes.write_formula("B2", "=订单!B2*2", None, 39.90)
        chart = book.add_chart({"type": "column"})
        chart.add_series({"categories": "=订单!$A$2:$A$5", "values": "=订单!$C$2:$C$5"})
        notes.insert_chart("A4", chart)


def verify(folder: Path) -> None:
    import openpyxl

    with (
        ZipFile(folder / "orders.xlsx") as before,
        ZipFile(folder / "result.xlsx") as after,
    ):
        assert sorted(before.namelist()) == sorted(after.namelist())
        for name in before.namelist():
            if name not in ["xl/worksheets/sheet1.xml", "xl/workbook.xml"]:
                assert before.read(name) == after.read(name), name
        assert after.testzip() is None
        assert b"!$A$1:$G$5" in after.read("xl/workbook.xml")
    book = openpyxl.load_workbook(folder / "result.xlsx")
    assert book.sheetnames == ["订单", "说明"]
    s = book.worksheets[0]
    assert s["A2"].value == "0001"
    assert s["D2"].value == 6 and s["D2"].number_format == "¥#,##0.00"
    assert s["E2"].value == "=文字" and s["E2"].data_type == "s"
    assert s["F2"].value == "=B2*C2"
    assert s["G1"].style_id == s["F1"].style_id != 0
    assert s["G2"].number_format == s["D2"].number_format
    assert s.column_dimensions["G"].width >= 13
    assert [s[f"G{i}"].value for i in range(1, 6)] == ["实付", 45.9, 17, None, 36]
    assert s.row_dimensions[4].hidden and s["D4"].value is None
    assert s.freeze_panes == "B2"
    assert s.auto_filter.ref == "A1:G5"
    assert len(s.data_validations.dataValidation) == 1
    assert len(book.worksheets[1]._charts) == 1
    assert book.calculation.fullCalcOnLoad
    print(
        "PASS: XML / shared strings / leading zeroes / hidden rows / formulas / chart / styles / validation / panes"
    )


if __name__ == "__main__":
    op, root = sys.argv[1:]
    {"create": create, "verify": verify}[op](Path(root))
