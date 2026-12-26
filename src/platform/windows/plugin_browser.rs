//! The search edit stays focused while the user filters or pages through plugins.
use super::*;
use tools::{Filter, Pages};

pub(super) const TABS: i32 = 40;
pub(super) const PLACEHOLDER: &str = "搜插件名称、别名、ID 或说明";

impl Bar {
    pub(super) fn pages(&self) -> Pages {
        let z = |v: i32| (v * self.dpi + 48) / 96;
        let capacity = if self.work.bottom > self.work.top && self.dpi > 0 {
            ((self.work.bottom - self.work.top - z(132 + TABS)) / z(50)).clamp(1, 7) as usize
        } else {
            self.page.max(1)
        };
        Pages::new(self.search.results.len(), capacity)
    }
    pub(super) fn align_page(&mut self) {
        if self.managing {
            let pages = self.pages();
            self.search.first = pages.range(pages.page_of(self.search.selected)).start;
        }
    }
    fn select_index(&mut self, index: usize) -> bool {
        let Some(&action) = self.search.results.get(index) else {
            return false;
        };
        if index == self.search.selected {
            return false;
        }
        self.controls.hover = Action::None;
        self.previous_row = None;
        self.search.select(action, self.page);
        self.align_page();
        true
    }
    pub(super) fn turn_page(&mut self, forward: bool) -> bool {
        if self.translating {
            let height = self.viewport.max(self.dpi / 2);
            let distance = (height - self.dpi / 4).max(1);
            return self.scroll_by(if forward { distance } else { -distance });
        }
        let index = self.search.selected;
        let target = if self.managing {
            self.pages().jump(index, forward)
        } else if forward {
            (index + self.page).min(self.search.results.len().saturating_sub(1))
        } else {
            index.saturating_sub(self.page)
        };
        self.select_index(target)
    }
    pub(super) fn edge(&mut self, end: bool) -> bool {
        if self.translating {
            return self.scroll_by(if end {
                self.max_scroll
            } else {
                -self.max_scroll
            });
        }
        self.select_index(if end {
            self.search.results.len().saturating_sub(1)
        } else {
            0
        })
    }
    pub(super) unsafe fn filter(&mut self, filter: Filter) {
        if self.managing && !self.translating && filter != self.filter {
            self.filter = filter;
            self.prepare_mode(false, &self.query.clone(), tools::Position::default());
            self.paint();
            SetFocus(self.edit);
        }
    }
    pub unsafe fn restore_index(&mut self, index: usize) {
        let index = index.min(self.search.results.len().saturating_sub(1));
        if self.select_index(index) {
            self.paint()
        }
    }
    pub(super) fn tabs(&mut self, s: &Surface, top: i32) {
        let z = |v: i32| (v * self.dpi + 48) / 96;
        let mut x = z(12);
        for (f, label, width) in [
            (Filter::All, t("全部"), 54),
            (Filter::Home, t("首页"), 54),
            (Filter::BuiltIn, t("内置"), 54),
            (Filter::Imported, t("已导入"), 72),
        ] {
            let zone = rect(x, top + z(6), z(width), z(28));
            let action = Action::Filter(f);
            self.controls.add(zone, action);
            let on = self.filter == f;
            if on || self.controls.hover == action {
                s.rounded(zone, z(7), if on { MINT } else { SOFT });
            }
            s.label(label, zone, z(13), if on { TEAL } else { MUTED }, on);
            x += z(width + 2);
        }
        if s.w >= z(330) {
            s.label(
                &locale::render("共 {} 项", &[&self.search.results.len().to_string()]),
                rect(s.w - z(93), top + z(6), z(84), z(28)),
                z(12),
                MUTED,
                false,
            );
        }
    }
    pub(super) fn footer(&mut self, s: &Surface, foot: i32) {
        let z = |v: i32| (v * self.dpi + 48) / 96;
        let btn = |x, width| rect(x, foot + z(6), z(width), z(30));
        let pages = self.pages();
        let current = pages.page_of(self.search.selected);
        let w = s.w;
        let compact = w < z(410);
        let import_width = if compact { 56 } else { 84 };
        let lib_width = if compact { 63 } else { 82 };
        let back_width = if compact { 48 } else { 76 };
        self.controls.button(
            s,
            btn(z(8), back_width),
            Action::Back,
            if compact {
                t("返回")
            } else {
                t("返回工具")
            },
            z(13),
        );
        let right = w - z(import_width + 11);
        self.controls.button(
            s,
            btn(right, import_width),
            Action::Install,
            if compact {
                t("导入")
            } else {
                t("导入插件")
            },
            z(13),
        );
        let lib = right - z(lib_width + 5);
        if w >= z(308) || pages.total() == 1 {
            let zone = btn(lib, lib_width);
            self.controls.add(zone, Action::Library);
            let over = self.controls.hover == Action::Library;
            if over {
                s.rounded(zone, z(6), MINT);
            }
            let ink = if over { TEAL } else { MUTED };
            let mut label = zone;
            if !compact {
                label.right -= z(14);
            }
            s.label(t("插件库"), label, z(13), ink, false);
            if !compact {
                let x = zone.right - z(22);
                let y = zone.top + z(11);
                let d = z(8);
                s.stroke(&[(x, y + d), (x + d, y)], z(1).max(2), ink);
                s.stroke(
                    &[(x + z(1), y), (x + d, y), (x + d, y + d - z(1))],
                    z(1).max(2),
                    ink,
                );
            }
        }
        if pages.total() > 1 {
            let edge = if w >= z(308) { lib } else { right };
            let start = z(back_width + 8);
            let center = (start + edge) / 2;
            let span = (edge - start - z(58)).clamp(z(40), z(68)) / 2;
            let label = btn(center - z(28), 56);
            if edge - start >= z(94) {
                s.label(
                    &format!("{} / {}", current + 1, pages.total()),
                    label,
                    z(12),
                    DARK,
                    true,
                );
            }
            for forward in [false, true] {
                let enabled = if forward {
                    current + 1 < pages.total()
                } else {
                    current > 0
                };
                let action = Action::Page(forward);
                let delta = if edge - start >= z(94) {
                    z(28) + span / 2
                } else {
                    span / 2
                };
                let x = if forward {
                    center + delta
                } else {
                    center - delta
                };
                let y = foot + z(21);
                let zone = rect(x - span / 2, y - z(15), span, z(30));
                let ink = if enabled {
                    self.controls.add(zone, action);
                    if self.controls.hover == action {
                        s.rounded(zone, z(6), MINT);
                        TEAL
                    } else {
                        DARK
                    }
                } else {
                    color(0xb6c5cc)
                };
                let dx = if forward { z(2) } else { -z(2) };
                s.stroke(
                    &[(x - dx, y - z(4)), (x + dx, y), (x - dx, y + z(4))],
                    z(2),
                    ink,
                );
            }
        } else if lib - z(back_width + 8) >= z(147) {
            s.label(
                t("回车打开   Ctrl + I 导入"),
                btn(z(back_width + 11), 145),
                z(12),
                MUTED,
                false,
            );
        }
    }
}
