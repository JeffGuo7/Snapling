use super::*;

const PALE: u32 = color(0xf3f7f8);
const AMBER: u32 = color(0x965b12);
const RED: u32 = color(0xb04437);
const BLUE: u32 = color(0x365fba);

struct Canvas {
    dpi: i32,
    surface: Surface,
    regions: Vec<(RECT, Action)>,
    hover: Option<Action>,
    focus: Option<Action>,
    busy: bool,
}
impl Canvas {
    fn z(&self, n: i32) -> i32 {
        (n * self.dpi + 48) / 96
    }
    fn area(&self, [x, y, w, h]: [i32; 4]) -> RECT {
        rect(
            self.z(x),
            self.z(y),
            self.z(x + w) - self.z(x),
            self.z(y + h) - self.z(y),
        )
    }
    fn text(&self, s: &str, box_: [i32; 4], size: i32, fg: u32, bold: bool) {
        self.surface.text(
            s,
            self.area(box_),
            self.z(size),
            bold,
            fg,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
    fn label(&self, s: &str, box_: [i32; 4], size: i32, fg: u32, bold: bool) {
        self.surface
            .label(s, self.area(box_), self.z(size), fg, bold);
    }
    fn bg(&self, box_: [i32; 4], radius: i32, ink: u32) {
        self.surface.rounded(self.area(box_), self.z(radius), ink);
    }
    fn line(&self, y: i32) {
        self.surface
            .fill(rect(self.z(22), self.z(y), self.z(W - 44), 1), HAIRLINE);
    }
    fn draw(&self, points: &[(i32, i32)], width: i32, ink: u32) {
        let pts = points
            .iter()
            .map(|&(x, y)| (self.z(x), self.z(y)))
            .collect::<Vec<_>>();
        self.surface.stroke(&pts, self.z(width).max(1), ink);
    }
    fn action(&mut self, box_: [i32; 4], act: Action) -> bool {
        if self.busy && act != Action::Close {
            return false;
        }
        self.regions.push((self.area(box_), act));
        self.focus == Some(act) || self.hover == Some(act)
    }
    fn button(&mut self, act: Action, box_: [i32; 4], name: &str, enabled: bool) {
        let primary = matches!(act, Action::Export | Action::Open(_));
        let hot = enabled && self.action(box_, act);
        let (bg, fg) = if !enabled || self.busy {
            (PALE, color(0x83969f))
        } else if primary {
            (if hot { color(0x005c55) } else { TEAL }, WHITE)
        } else if hot {
            (color(0xc8ece6), TEAL)
        } else if matches!(
            act,
            Action::Clear | Action::Swap | Action::Previous | Action::Next
        ) {
            (PALE, MUTED)
        } else {
            (MINT, TEAL)
        };
        self.bg(box_, 7, bg);
        self.label(t(name), box_, 13, fg, true)
    }
    fn choice(&mut self, side: usize, field: Pick, area: [i32; 4], value: &str, valid: bool) {
        let [x, y, w, h] = area;
        let hot = self.action(area, Action::Map(side, field));
        let fg = if !valid {
            AMBER
        } else if hot {
            TEAL
        } else {
            DARK
        };
        self.bg(
            area,
            6,
            if hot {
                MINT
            } else if !valid {
                color(0xfff1dd)
            } else {
                WHITE
            },
        );
        self.text(value, [x + 9, y, w - 30, h], 13, fg, false);
        let (i, j) = (x + w - 15, y + h / 2);
        self.draw(&[(i - 4, j - 2), (i, j + 2), (i + 4, j - 2)], 1, fg);
    }
    fn source(&mut self, i: usize, src: Option<&Source>, demo: bool) {
        let x = 20 + 426 * i as i32;
        let y = 68;
        let w = 414;
        self.bg([x, y, w, 146], 12, PALE);
        self.bg(
            [x + 14, y + 13, 26, 26],
            6,
            if i == 0 {
                color(0xdfe9fa)
            } else {
                color(0xd2eee8)
            },
        );
        self.label(
            if i == 0 { "A" } else { "B" },
            [x + 14, y + 13, 26, 26],
            14,
            if i == 0 { BLUE } else { TEAL },
            true,
        );
        self.text(
            t(if i == 0 { "原表" } else { "新表" }),
            [x + 50, y + 10, 130, 32],
            16,
            DARK,
            true,
        );
        self.button(
            Action::Open(i),
            [x + 200, y + 10, 114, 32],
            "选取文件",
            true,
        );
        self.button(Action::Paste(i), [x + 321, y + 10, 79, 32], "粘贴", true);
        let Some(src) = src else {
            self.bg([x + 14, y + 54, 386, 77], 8, WHITE);
            self.label(
                t("拖入文件，或从 Excel 复制后粘贴"),
                [x + 18, y + 63, 378, 26],
                14,
                DARK,
                false,
            );
            self.label(
                "XLSX   ·   CSV   ·   TSV",
                [x + 18, y + 90, 378, 24],
                12,
                MUTED,
                false,
            );
            return;
        };
        let book = &src.book;
        let sheet = book.sheet();
        let title = if demo {
            t("示例数据").to_owned()
        } else {
            src.title.clone()
        };
        let count = locale::render("{} 行", &[&book.count().to_string()]);
        let label = format!("{count}  ·  {title}");
        self.text(
            &label,
            [
                x + 14,
                y + 46,
                if book.sheets.len() > 1 { 144 } else { 263 },
                35,
            ],
            13,
            MUTED,
            false,
        );
        if book.sheets.len() > 1 {
            self.choice(
                i,
                Pick::Sheet,
                [x + 162, y + 49, 111, 30],
                &sheet.name,
                true,
            );
        }
        let header = book.map.header.map_or_else(
            || t("无表头").to_owned(),
            |n| {
                format!(
                    "{}  #{}",
                    t("表头"),
                    sheet
                        .preview(n)
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_start_matches('#')
                )
            },
        );
        self.choice(i, Pick::Header, [x + 280, y + 49, 120, 30], &header, true);
        for (field, tag, offset, index) in [
            (Pick::Sku, "SKU", 14, book.map.sku),
            (Pick::Qty, t("数量"), 211, book.map.qty),
        ] {
            self.text(tag, [x + offset, y + 84, 182, 20], 12, MUTED, true);
            let text = index.map_or_else(|| t("选择列").into(), |n| book.column(n));
            self.choice(
                i,
                field,
                [x + offset, y + 105, 189, 30],
                &text,
                index.is_some(),
            );
        }
    }
    fn report(&mut self, panel: &Panel, r: &Report) {
        let all = r.items.len() - r.counts[Status::Same as usize];
        let filters = [
            (None, 98),
            (Some(Status::Changed), 128),
            (Some(Status::Left), 100),
            (Some(Status::Right), 100),
            (Some(Status::Review), 110),
            (Some(Status::Same), 109),
        ];
        let mut x = 20;
        for (s, w) in filters {
            let hot = self.action([x, 225, w - 3, 36], Action::Filter(s));
            let active = panel.filter == s;
            if active || hot {
                self.bg([x, 225, w - 3, 36], 7, if active { MINT } else { SOFT })
            }
            let count = s.map_or(all, |v| r.counts[v as usize]);
            let text = match s {
                None => t("差异"),
                Some(Status::Left) => t("仅 A"),
                Some(Status::Right) => t("仅 B"),
                Some(Status::Changed) => t("变化"),
                Some(s) => s.label(),
            };
            self.label(
                &format!("{text}  {count}"),
                [x, 225, w - 3, 36],
                13,
                if active || hot { TEAL } else { MUTED },
                true,
            );
            x += w;
        }
        if !self.busy {
            self.bg([680, 225, 180, 36], 8, HAIRLINE);
            self.bg([681, 226, 178, 34], 7, WHITE);
            self.draw(
                &[
                    (691, 243),
                    (691, 239),
                    (694, 236),
                    (699, 236),
                    (702, 239),
                    (702, 243),
                    (699, 246),
                    (694, 246),
                    (691, 243),
                ],
                1,
                MUTED,
            );
            self.draw(&[(701, 245), (706, 250)], 2, MUTED);
        }
        self.bg([20, 271, 840, 32], 5, PALE);
        let heads = [
            (32, 166, "SKU"),
            (206, 106, t("原表数量")),
            (320, 106, t("新表数量")),
            (436, 86, "B − A"),
            (530, 189, t("核对结果")),
            (729, 119, t("行号 A / B")),
        ];
        for (x, w, title) in heads {
            self.text(title, [x, 271, w, 32], 12, MUTED, true)
        }
        for (offset, &id) in panel
            .selected
            .iter()
            .skip(panel.page * PAGE)
            .take(PAGE)
            .enumerate()
        {
            let item = &r.items[id];
            let y = 304 + offset as i32 * 35;
            if self.action([20, y, 840, 35], Action::Details(id)) {
                self.bg([20, y, 840, 35], 5, SOFT)
            }
            let fg = match item.status {
                Status::Changed => {
                    if item.delta.starts_with('-') {
                        RED
                    } else {
                        TEAL
                    }
                }
                Status::Review => AMBER,
                Status::Left | Status::Right => BLUE,
                Status::Same => MUTED,
            };
            let delta = match item.status {
                Status::Changed if !item.delta.starts_with('-') => format!("+{}", item.delta),
                _ if item.delta.is_empty() => "—".into(),
                _ => item.delta.clone(),
            };
            let code = if item.sku.is_empty() {
                "—".into()
            } else {
                core::short(&item.sku, 48)
            };
            let values = [
                code,
                item.value(0),
                item.value(1),
                delta,
                item.reason(),
                format!("{}  /  {}", item.rows(0), item.rows(1)),
            ];
            for (i, (x, w, _)) in heads.into_iter().enumerate() {
                self.text(
                    &values[i],
                    [x, y, w, 34],
                    if i >= 4 { 13 } else { 14 },
                    match i {
                        3 | 4 => fg,
                        5 => MUTED,
                        _ => DARK,
                    },
                    matches!(i, 0 | 3),
                );
            }
            self.line(y + 34)
        }
        if panel.selected.is_empty() {
            self.label(
                t(
                    if all == 0 && panel.filter.is_none() && panel.query.is_empty() {
                        "两张表的货号和数量全部一致"
                    } else {
                        "没有符合条件的记录"
                    },
                ),
                [30, 390, 820, 38],
                17,
                TEAL,
                true,
            );
        }
    }
}
impl Panel {
    pub(super) fn paint(&mut self, dpi: i32) -> Option<Surface> {
        let z = |v| (v * dpi + 48) / 96;
        let mut c = Canvas {
            dpi,
            surface: Surface::frame(z(W), z(H))?,
            regions: vec![],
            focus: self.focus,
            hover: self.hover,
            busy: self.task.is_some(),
        };
        c.surface.fill(c.area([0, 0, W, H]), WHITE);
        c.surface.icon(118, z(22), z(15), z(36));
        c.text(t(TITLE), [70, 13, 176, 40], 20, DARK, true);
        c.text(t("仅在本机处理"), [248, 15, 185, 36], 13, MUTED, false);
        if self.sources.iter().any(Option::is_some) {
            c.button(Action::Swap, [437, 15, 119, 34], "交换 A/B", true);
        }
        c.button(Action::Demo, [565, 15, 138, 34], "载入示例", true);
        c.button(
            Action::Clear,
            [712, 15, 99, 34],
            "清空",
            self.sources.iter().any(Option::is_some),
        );
        for i in 0..2 {
            c.source(i, self.sources[i].as_ref(), self.demo)
        }
        if let Some(r) = &self.report {
            c.report(self, r)
        } else {
            let populated = self.sources.iter().filter(|s| s.is_some()).count();
            let title = match populated {
                0 => "按货号核对两张库存表",
                1 => "再放入一张表即可核对",
                _ => "检查货号列和数量列",
            };
            let tip = if populated < 2 {
                "选择原表和新表后，自动列出数量变化、缺项和异常。"
            } else {
                "货号和数量应选不同的列，并至少保留一行数据。"
            };
            c.bg([20, 239, 840, 33], 6, PALE);
            for (i, (word, at)) in [
                ("SKU", 32),
                (t("原表数量"), 245),
                (t("新表数量"), 390),
                ("B − A", 538),
                (t("核对结果"), 680),
            ]
            .into_iter()
            .enumerate()
            {
                c.text(
                    word,
                    [at, 239, if i == 0 { 200 } else { 135 }, 33],
                    13,
                    MUTED,
                    true,
                )
            }
            c.label(
                t(if c.busy { self.info } else { title }),
                [20, 363, 840, 40],
                18,
                DARK,
                true,
            );
            c.label(t(tip), [20, 405, 840, 27], 14, MUTED, false);
        }
        c.line(553);
        let ready = !self.selected.is_empty();
        let pages = self.pages();
        let info = if !self.info.is_empty() {
            t(self.info).to_owned()
        } else if self.report.is_none() {
            t("原文件保持不变").to_owned()
        } else {
            locale::render(
                "{} 项 · 点击行查看详情",
                &[&self.selected.len().to_string()],
            )
        };
        c.text(
            &info,
            [24, 566, 317, 36],
            13,
            if self.info.is_empty() { MUTED } else { TEAL },
            false,
        );
        if pages > 1 {
            c.button(Action::Previous, [350, 567, 36, 34], "‹", self.page > 0);
            c.label(
                &format!("{} / {pages}", self.page + 1),
                [386, 566, 113, 36],
                13,
                MUTED,
                true,
            );
            c.button(Action::Next, [499, 567, 36, 34], "›", self.page + 1 < pages)
        }
        c.button(Action::Copy, [558, 565, 126, 38], "复制结果", ready);
        c.button(Action::Export, [694, 565, 166, 38], "导出 Excel", ready);
        if c.action([827, 14, 34, 35], Action::Close) {
            c.bg([827, 14, 34, 35], 6, PALE)
        }
        for d in [-6, 6] {
            c.draw(&[(844 - d, 26), (844 + d, 38)], 2, MUTED)
        }
        self.regions = c.regions;
        Some(c.surface)
    }
}
