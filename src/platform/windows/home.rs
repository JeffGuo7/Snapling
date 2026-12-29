//! Empty-query launcher. Order uses stable IDs so imports and language changes are harmless.
use super::*;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = file.write_all(data);
    drop(file);
    if let Err(e) = result.and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    Ok(())
}
#[derive(Default)]
pub(super) struct Home {
    pub list: bool,
    pub order: Vec<String>,
    pub drag: Option<(Action, POINT, bool)>,
}

fn id(c: &Catalog, a: Action) -> &str {
    match a {
        Action::Tool(i) => tools::TOOLS[i].id,
        Action::Plugin(i) => &c.entries[i].id,
        Action::Manage => "tools",
        Action::Library => "library",
        _ => "",
    }
}
impl Home {
    pub fn load() -> Self {
        let path = provider::config().with_file_name("menu.json");
        let mut home = Self::default();
        if path.metadata().is_ok_and(|m| m.len() <= 8192)
            && let Ok(data) = fs::read(&path)
            && let Ok((list, order)) = serde_json::from_slice::<(bool, Vec<String>)>(&data)
        {
            home.list = list;
            home.order = order;
        }
        home
    }
    fn store(&mut self, list: bool, order: Vec<String>) -> bool {
        let data = serde_json::to_vec(&(list, &order)).unwrap();
        if save(&provider::config().with_file_name("menu.json"), &data).is_err() {
            notice(t("无法保存菜单布局"));
            return false;
        }
        self.list = list;
        self.order = order;
        true
    }
    pub fn arrange(&self, c: &Catalog, results: &mut Vec<Action>) {
        if self.list {
            return;
        }
        results.extend([Action::Manage, Action::Library]);
        if !self.order.is_empty() {
            results.sort_by_key(|&a| {
                self.order
                    .iter()
                    .position(|v| v == id(c, a))
                    .unwrap_or(usize::MAX)
            });
        }
    }
    pub unsafe fn cancel(&mut self) {
        if self.drag.take().is_some() {
            ReleaseCapture();
        }
    }
}

impl Bar {
    pub fn grid(&self) -> bool {
        !self.home.list && !self.managing && !self.translating && self.query.is_empty()
    }
    pub(super) fn columns(&self) -> usize {
        if self.width * 96 < self.dpi * 380 {
            3
        } else {
            4
        }
    }
    pub(super) fn grid_pages(&self) -> tools::Pages {
        let rows = if self.work.bottom > self.work.top && self.dpi > 0 {
            (((self.work.bottom - self.work.top) * 96 / self.dpi - 155) / 86).clamp(1, 3)
        } else {
            3
        };
        tools::Pages::new(self.search.results.len(), self.columns() * rows as usize)
    }
    pub(super) fn grid_height(&self) -> i32 {
        let p = self.grid_pages();
        16 + 86 * p.rows().div_ceil(self.columns()) as i32 + if p.total() > 1 { 28 } else { 0 }
    }
    pub(super) unsafe fn layout(&mut self) {
        if self.home.store(!self.home.list, self.home.order.clone()) {
            self.mode(false, "", tools::Position::default());
        }
    }
    pub(super) fn layout_button(&mut self, s: &Surface) {
        let dpi = self.dpi;
        let z = |v: i32| (dpi * v + 48) / 96;
        let r = rect(s.w - z(111), z(15), z(30), z(30));
        self.controls.add(r, Action::Layout);
        if self.controls.hover == Action::Layout {
            s.rounded(r, z(7), MINT);
        }
        if self.home.list {
            for x in [7, 16] {
                for y in [7, 16] {
                    s.rounded(rect(r.left + z(x), r.top + z(y), z(7), z(7)), z(2), MUTED);
                }
            }
        } else {
            for y in [9, 14, 19] {
                s.rounded(rect(r.left + z(7), r.top + z(y), z(3), z(2)), z(1), MUTED);
                s.rounded(rect(r.left + z(12), r.top + z(y), z(11), z(2)), z(1), MUTED);
            }
        }
    }
    pub(super) fn draw_grid(&mut self, s: &Surface, header: i32, foot: i32) {
        let dpi = self.dpi;
        let z = |v: i32| (v * dpi + 48) / 96;
        let pages = self.grid_pages();
        let page = pages.page_of(self.search.selected);
        self.search.first = pages.range(page).start;
        let cols = self.columns();
        let cell = (s.w - z(20)) / cols as i32;
        for (slot, i) in pages.range(page).enumerate() {
            let action = self.search.results[i];
            let x = z(10) + (slot % cols) as i32 * cell;
            let y = header + z(8 + 86 * (slot / cols) as i32);
            let r = rect(x + z(2), y, cell - z(4), z(82));
            self.controls.add(r, action);
            let focus = i == self.search.selected;
            let hover = self.controls.hover == action;
            if hover || focus {
                s.rounded(
                    r,
                    z(11),
                    if hover || self.controls.hover == Action::None {
                        MINT
                    } else {
                        SOFT
                    },
                );
            }
            let mid = x + cell / 2;
            let top = y + z(10);
            let name = match action {
                Action::Tool(i) => {
                    let tool = &tools::TOOLS[i];
                    tool.icon.paint(s, mid - z(19), top, z(38));
                    t(tool.name)
                }
                Action::Plugin(i) => {
                    let p = &self.catalog.entries[i];
                    p.icon.paint(s, mid - z(19), top, z(38));
                    p.display_name()
                }
                Action::Manage => {
                    for dx in [-17, 2] {
                        for dy in [2, 21] {
                            s.rounded(
                                rect(mid + z(dx + 20) - z(20), top + z(dy), z(15), z(15)),
                                z(5),
                                if dx > 0 && dy > 2 {
                                    color(0x92a7fa)
                                } else {
                                    color(0x596cda)
                                },
                            );
                        }
                    }
                    t("全部工具")
                }
                Action::Library => {
                    let ink = color(0x09877f);
                    s.rounded(rect(mid - z(18), top + z(2), z(36), z(35)), z(10), ink);
                    s.rounded(rect(mid - z(6), top + z(7), z(12), z(15)), z(6), WHITE);
                    s.rounded(rect(mid - z(4), top + z(9), z(8), z(11)), z(4), ink);
                    s.rounded(rect(mid - z(11), top + z(13), z(22), z(17)), z(4), WHITE);
                    s.stroke(&[(mid, top + z(16)), (mid, top + z(26))], z(2), ink);
                    s.stroke(
                        &[(mid - z(5), top + z(21)), (mid + z(5), top + z(21))],
                        z(2),
                        ink,
                    );
                    t("插件商店")
                }
                _ => continue,
            };
            s.text(
                name,
                rect(x + z(4), y + z(51), cell - z(8), z(25)),
                z(13),
                true,
                if focus || hover { TEAL } else { DARK },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        if pages.total() > 1 {
            self.page_controls(s, foot - z(37), s.w / 2 - z(68), s.w / 2 + z(68));
        }
    }
    pub unsafe fn press_tile(&mut self, a: Action, p: POINT) -> bool {
        if !self.grid() || !self.search.results.contains(&a) || p.y * 96 < 60 * self.dpi {
            return false;
        }
        self.home.drag = Some((a, p, false));
        SetCapture(self.hwnd);
        true
    }
    pub fn tile_motion(&mut self, p: POINT) -> bool {
        if let Some((_, start, moved)) = &mut self.home.drag {
            *moved |= (start.x.abs_diff(p.x).max(start.y.abs_diff(p.y)) * 96) > 5 * self.dpi as u32;
            return *moved;
        }
        false
    }
    pub unsafe fn release_tile(&mut self, p: POINT) -> Option<Action> {
        let moved = self.tile_motion(p);
        let (from, _, _) = self.home.drag.take()?;
        if GetCapture() != self.hwnd {
            return None;
        }
        ReleaseCapture();
        let to = self.controls.hit(p);
        if !self.grid() {
            return None;
        }
        if !moved {
            return (to == from).then_some(from);
        }
        let actions = &self.search.results;
        if let (Some(a), Some(b)) = (
            actions.iter().position(|&x| x == from),
            actions.iter().position(|&x| x == to),
        ) && a != b
        {
            let mut order: Vec<_> = actions
                .iter()
                .map(|&x| id(&self.catalog, x).to_owned())
                .collect();
            let key = order.remove(a);
            order.insert(b, key);
            if self.home.store(false, order) {
                self.prepare_mode(false, "", tools::Position::default());
                self.search.select(from, self.page);
                self.paint();
            }
        }
        None
    }
}

#[test]
fn grid_hit_zones_paging_and_search() {
    for (dpi, width, height) in [
        (96, 516, 650),
        (120, 440, 500),
        (144, 440, 440),
        (192, 360, 355),
        (288, 320, 320),
    ] {
        let z = |n: i32| (n * dpi + 48) / 96;
        let mut b = Bar {
            dpi,
            width: z(width),
            page: 6,
            work: rect(0, 0, z(width + 30), z(height)),
            ..Default::default()
        };
        for p in &mut b.catalog.entries {
            p.pinned = true;
        }
        for n in 0..22 {
            let raw = serde_json::json!({"schema":1,"name":format!("Sample {n}"),"id":format!("demo.tool{n}"),"version":"1.0.0","icon":"text","aliases":[],"steps":["trim"],"description":"Trim"});
            b.catalog
                .entries
                .push(Plugin::parse(raw.to_string().as_bytes()).unwrap());
        }
        b.home.order = vec!["library".into(), "capture".into()];
        b.prepare_mode(false, "", tools::Position::default());
        assert_eq!(b.search.current(), Action::Library);
        let pages = b.grid_pages();
        assert!(pages.total() > 1);
        for index in 0..pages.total() {
            let s = b.draw(tools::TOOLS).unwrap();
            assert!(s.h < z(height));
            let range = pages.range(index);
            assert_eq!(b.search.first, range.start);
            let cell = (s.w - z(20)) / b.columns() as i32;
            for (slot, n) in range.enumerate() {
                let x = z(10) + (slot % b.columns()) as i32 * cell + cell / 2;
                let y = z(100 + 86 * (slot / b.columns()) as i32);
                assert_eq!(b.controls.hit(POINT { x, y }), b.search.results[n]);
            }
            assert_eq!(b.wheel(-120), index + 1 < pages.total());
        }
        assert!(b.update_query("hello world".into()));
        assert!(!b.grid());
        assert_eq!(b.search.current(), Action::TranslateText);
        assert!(b.update_query(String::new()));
        assert_eq!(b.search.current(), Action::Library);
    }
}
