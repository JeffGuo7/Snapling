"""Optional interoperability check for scripts/windows-smoke.py.

Install openpyxl and XlsxWriter and set SNAPLING_TEST_XLSX=1. No Office
installation, real documents, interactive desktop or clipboard required.
"""

import time

import openpyxl
import xlsxwriter
import win32gui as g


def workbooks(folder, stock, search, helpers):
    wait, post, click, shot, dismiss = helpers
    drop = folder / "drop"
    a = drop / "A 仓库旧记录.xlsx"
    b = drop / "B 倉庫.xlsx"
    wa = xlsxwriter.Workbook(str(a))
    sheet = wa.add_worksheet("仓库")
    zeros = wa.add_format({"num_format": "00000"})
    sheet.write_row(0, 0, ["Stock"])
    sheet.write_row(
        1,
        0,
        ["Part #", "Description", "Barcode", "Supersession", "Manufacturer", "Location", "Quantity"],
    )
    for i in range(4225):
        sheet.write_number(i + 2, 0, i, zeros)
        sheet.write_row(i + 2, 1, ["Part & " + str(i), str(158800000 + i), "", "Maker", "A", i / 2])
    sheet.write_string(4227, 0, "=1+2")
    sheet.write_number(4227, 6, 3)
    sheet.write_string(4228, 0, "00362")
    sheet.write_number(4228, 6, 19)
    sheet.write_string(4229, 0, "公式")
    sheet.write_formula(4229, 6, "=1+2", None, 3)
    no = wa.add_worksheet("备用")
    no.write_row(0, 0, ["SKU", "Quantity"])
    no.write_row(1, 0, ["NotClicked", 33])
    hidden = wa.add_worksheet("hidden")
    hidden.write_row(0, 0, ["SKU", "Qty"])
    hidden.hide()
    wa.close()
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "新库存"
    ws.append(["在庫数", "品番"])
    for i in reversed(range(4225)):
        ws.append([i / 2 + int(i % 100 == 0), f"{i:05d}"])
    ws.append([3, "公式"])
    wb.save(b)
    wb.close()
    start = time.monotonic()
    click(760, 30)
    wait(lambda: not g.IsWindowVisible(search))
    post(stock, 0x80C0)
    wait(lambda: g.IsWindowVisible(search))
    print("Workbook load and compare time", round(time.monotonic() - start, 3), "seconds")
    shot(stock, "inventory-workbook")
    click(776, 584)
    out = folder / "report.xlsx"
    wait(lambda: out.exists() and out.stat().st_size and g.IsWindowVisible(search))
    x = openpyxl.load_workbook(out)
    rows = list(x.active.values)[1:]
    assert len(rows) == 48, (len(rows), rows[-6:])
    assert rows[0][:4] == ("00000", 0, 1, 1), rows[0]
    assert all(cell.data_type != "f" for row in x.active for cell in row)
    assert sum(row[0] == "00362" for row in rows) == 3
    assert sum(row[3] == 1 for row in rows) == 43
    assert next(row for row in rows if row[0] == "=1+2")[1] == 3
    assert next(row for row in rows if row[0] == "公式")[3] is None
    assert rows[0][5:] == (3, 4226), rows[0]
    assert x.active.auto_filter.ref == "A1:G49"
    assert x.active.freeze_panes == "A2"
    x.close()
    click(776, 584)
    dismiss(1, "文件已存在")
    check = openpyxl.load_workbook(out)
    assert len(list(check.active.values)) == 49
    check.close()
    a.unlink()
    b.unlink()
    out.unlink()
    print(
        "Real workbooks, multilingual columns, formulas, duplicate, leading zeros, row numbers, typed export and refusal to overwrite passed.",
        flush=True,
    )
