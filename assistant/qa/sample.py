"""A wholly synthetic workbook matching the Chinese in-app exercise."""

import ast
from pathlib import Path

import xlsxwriter


def create(path: Path):
    if path.exists():
        raise FileExistsError(path)
    source = (Path(__file__).resolve().parents[1] / "src/intent.rs").read_text(
        encoding="utf-8"
    )
    text = ast.literal_eval(
        source.split("pub const DEMO: [&str; 4] = [", 1)[1]
        .splitlines()[1]
        .strip()
        .removesuffix(",")
    )
    with xlsxwriter.Workbook(path) as b:
        b.set_properties(
            {
                "title": "春季订单",
                "subject": "轻划助手 · 练习数据",
                "author": "Snapling",
                "comments": "虚构订单，仅供本机练习。",
            }
        )
        sheet = b.add_worksheet("订单")
        sheet.hide_gridlines(2)
        sheet.set_tab_color("#007564")
        sheet.set_zoom(120)
        sheet.set_column("A:A", 22)
        sheet.set_column("B:F", 15)
        sheet.freeze_panes(1, 1)
        head = b.add_format(
            {
                "bold": 1,
                "font_color": "#FFFFFF",
                "font_name": "Microsoft YaHei",
                "bg_color": "#006958",
                "valign": "vcenter",
                "indent": 1,
            }
        )
        sheet.set_row(0, 29)
        styles = {}
        for row, line in enumerate(text.splitlines()):
            if row:
                sheet.set_row(row, 26)
            for col, value in enumerate(line.split("\t")):
                if not row:
                    sheet.write_string(row, col, value, head)
                    continue
                kind = "money" if col in {1, 3} else "int" if col == 2 else "str"
                k = (row % 2, kind)
                if k not in styles:
                    style = {
                        "font_color": "#123638",
                        "font_name": "Microsoft YaHei",
                        "bg_color": "#F0F7F5" if row % 2 else "#FFFFFF",
                        "valign": "vcenter",
                        "indent": 1,
                        "align": "right" if kind != "str" else "left",
                    }
                    if kind == "money":
                        style["num_format"] = '"¥"#,##0.00'
                    styles[k] = b.add_format(style)
                if not value:
                    sheet.write_blank(row, col, None, styles[k])
                elif kind != "str":
                    sheet.write_number(row, col, float(value), styles[k])
                else:
                    sheet.write_string(row, col, value, styles[k])
        # Only orders A:E exist. New computed columns must be created by the app.
        sheet.set_landscape()
        sheet.fit_to_pages(1, 1)
        sheet.set_footer("&L轻划助手   /   练习数据&R&P")


if __name__ == "__main__":
    import sys

    create(Path(sys.argv[1]))
