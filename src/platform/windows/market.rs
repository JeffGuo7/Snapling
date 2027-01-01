//! A native view on the same catalog used by plugins.snapling.net.
//! Workers never touch the installed catalog or receive user queries.
use super::*;
use snapling::plugins::component::{self, Verified};
use snapling::plugins::library::{self, Listing, Status};
use std::{
    fs,
    io::Read,
    sync::mpsc::{self, Receiver},
    time::Instant,
};

pub const STORE_DONE: u32 = WM_APP + 87;
const HOST: &str = "plugins.snapling.net";
const NETWORK: &str = "连接失败，请检查网络";
const INVALID: &str = "插件校验失败，未更改已安装的插件";
const CACHE: &str = "plugin-index.json";
type ResultOf<T> = Result<T, &'static str>;

fn get(path: &str, limit: usize, progress: impl FnMut(usize)) -> ResultOf<Vec<u8>> {
    #[cfg(test)]
    if let Some(folder) = std::env::var_os("SNAPLING_QA_LIBRARY") {
        let data = fs::read(std::path::PathBuf::from(folder).join(path)).map_err(|_| NETWORK)?;
        return (data.len() <= limit).then_some(data).ok_or(INVALID);
    }
    update::http::get_progress(HOST, &format!("/{path}"), limit, progress).map_err(|e| {
        if e == update::Error::Invalid {
            INVALID
        } else {
            NETWORK
        }
    })
}

fn fetch(row: &Listing, progress: impl FnMut(usize)) -> ResultOf<Plugin> {
    let data = get(row.field("file"), row.bytes, progress)?;
    let hash = package::sha256(&data).ok_or(INVALID)?;
    row.verify(&data, hash).ok_or(INVALID)
}
fn index() -> ResultOf<Vec<Listing>> {
    let data = get("catalog.json", library::INDEX_LIMIT, |_| {})?;
    let rows = library::parse(&data).ok_or(INVALID)?;
    let _ = home::save(&provider::config().with_file_name(CACHE), &data);
    Ok(rows)
}
fn cached() -> Option<Vec<Listing>> {
    let mut data = Vec::new();
    fs::File::open(provider::config().with_file_name(CACHE))
        .ok()?
        .take(library::INDEX_LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    library::parse(&data)
}

enum Event {
    Progress(usize),
    Cache(Vec<Listing>),
    Rows(ResultOf<Vec<Listing>>),
    Download(usize, ResultOf<(Box<Plugin>, Option<Verified>)>),
}

#[derive(Default)]
pub(super) struct Market {
    pub tab: Option<u8>,
    from_manager: bool,
    rows: Vec<Listing>,
    last: Option<Instant>,
    rx: Option<Receiver<Event>>,
    pending: Option<usize>,
    progress: usize,
    error: Option<&'static str>,
}
impl Market {
    pub fn leave(&mut self) {
        self.tab = None;
        self.rx = None;
        self.pending = None;
        if self.rows.is_empty() {
            self.last = None;
        }
    }
    pub fn search(&self, search: &mut tools::Search, c: &Catalog, q: &str) {
        let q = q.trim().to_lowercase();
        search.selected = 0;
        search.first = 0;
        search.results.clear();
        for (i, row) in self.rows.iter().enumerate() {
            if row.visible(self.tab.unwrap_or_default(), c, &q) {
                search.results.push(Action::Listing(i));
            }
        }
    }
    fn start(&mut self, h: HWND, download: Option<usize>) {
        if self.rx.is_some() {
            return;
        }
        let item = download.map(|i| (i, self.rows[i].clone()));
        let cold = self.rows.is_empty();
        let hwnd = h as usize;
        let (tx, rx) = mpsc::channel();
        let run = move || {
            let send = |event| {
                if tx.send(event).is_err() {
                    return false;
                }
                unsafe { PostMessageW(hwnd as HWND, STORE_DONE, 0, 0) != 0 }
            };
            if let Some((i, row)) = item {
                let mut last = 0;
                let result = fetch(&row, |bytes| {
                    let pct = if row.id() == "studio.voiceover" {
                        5
                    } else {
                        (bytes * 100 / row.bytes).min(100)
                    };
                    if pct >= last + 5 {
                        last = pct;
                        send(Event::Progress(pct));
                    }
                });
                let ready = result.and_then(|p| {
                    let asset = if let Some(spec) = component::Spec::for_plugin(&p) {
                        if row.field("group") != "official" {
                            return Err(INVALID);
                        }
                        let data = update::http::get_progress(
                            "github.com",
                            &spec.path(),
                            component::LIMIT,
                            |n| {
                                let pct = 5 + n * 90 / component::LIMIT;
                                if pct > last {
                                    last = pct;
                                    send(Event::Progress(pct));
                                }
                            },
                        )
                        .map_err(|_| NETWORK)?;
                        Some(spec.authenticate(data)?)
                    } else {
                        None
                    };
                    Ok((Box::new(p), asset))
                });
                send(Event::Download(i, ready));
            } else {
                if cold
                    && let Some(rows) = cached()
                    && !send(Event::Cache(rows))
                {
                    return;
                }
                send(Event::Rows(index()));
            }
        };
        if download.is_none() {
            self.error = None;
        }
        if std::thread::Builder::new()
            .name("plugin-library".into())
            .spawn(run)
            .is_ok()
        {
            self.rx = Some(rx);
            self.pending = download;
            self.progress = 0;
        } else {
            self.error = Some(NETWORK);
        }
    }
}

impl Bar {
    pub(super) fn shopping(&self) -> bool {
        self.market.tab.is_some() && !self.translating
    }
    pub(super) unsafe fn leave_market(&mut self) {
        self.managing = self.market.from_manager;
        self.market.leave();
        self.filter = Filter::All;
        self.mode(false, "", tools::Position::default());
    }
    pub(super) unsafe fn store_tab(&mut self, tab: u8) {
        if !self.shopping() || self.market.tab == Some(tab) || self.market.pending.is_some() {
            return;
        }
        if tab == 4 {
            self.market.leave();
            self.filter = Filter::Imported;
            self.mode(false, "", tools::Position::default());
            return;
        }
        self.market.tab = Some(tab);
        self.prepare_mode(false, &self.query.clone(), tools::Position::default());
        self.paint();
    }
    pub(super) unsafe fn reload(&mut self) {
        if self.shopping() {
            self.market.start(self.hwnd, None);
            self.paint();
        }
    }
    pub(super) fn draw_market(&mut self) -> Option<Surface> {
        let dpi = self.dpi;
        let z = |v: i32| (v * dpi + 48) / 96;
        let w = self.width;
        let pages = self.pages();
        let range = pages.range(pages.page_of(self.search.selected));
        self.search.first = range.start;
        self.previous_row = None;
        let min_rows = if !range.is_empty() || self.work.bottom - self.work.top < z(280) {
            1
        } else {
            2
        };
        let foot = z(116) + z(50) * pages.rows().max(min_rows) as i32;
        let s = Surface::frame(w, foot + z(42))?;
        s.fill(rect(0, 0, w, s.h), WHITE);
        let c = &mut self.controls;
        c.clear();
        s.icon(106, z(16), z(15), z(30));
        languages::globe(&s, c, w - z(76), z(15), dpi);
        s.close_button(c, rect(w - z(41), z(15), z(30), z(30)));
        s.fill(rect(z(16), z(60), w - z(32), 1), HAIRLINE);
        let count = self
            .market
            .rows
            .iter()
            .filter(|p| p.status(&self.catalog) == Status::Update)
            .count();
        let updates = if count == 0 {
            t("可更新").to_owned()
        } else {
            format!("{} {count}", t("可更新"))
        };
        let unit = (w - z(20)) / 5;
        for (i, name) in [t("全部"), t("本机"), "AI", &updates, t("已安装")]
            .into_iter()
            .enumerate()
        {
            let a = Action::StoreTab(i as u8);
            let r = rect(z(10) + unit * i as i32, z(67), unit - z(2), z(28));
            c.add(r, a);
            let on = self.market.tab == Some(i as u8);
            if on || c.hover == a {
                s.rounded(r, z(8), if on { MINT } else { SOFT });
            }
            s.text(
                name,
                r,
                z(12),
                on,
                if on { TEAL } else { MUTED },
                DT_CENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );
        }
        if range.is_empty() {
            let empty = if self.market.rows.is_empty() {
                self.market.error.unwrap_or("正在刷新…")
            } else if self.market.tab == Some(3) && self.query.is_empty() {
                "暂无可用更新"
            } else {
                "没有匹配的插件，试试其他关键词或分类"
            };
            s.label(
                t(empty),
                rect(z(8), z(100), w - z(16), foot - z(100)),
                z(13),
                MUTED,
                false,
            );
        }
        for (slot, n) in range.enumerate() {
            let a = self.search.results[n];
            let Action::Listing(i) = a else {
                continue;
            };
            let row = self.market.rows.get(i)?;
            let y = z(108) + slot as i32 * z(50);
            let focused = self.search.selected == n;
            let body = rect(z(9), y, w - z(18), z(48));
            if focused || c.hover == a {
                s.rounded(body, z(8), if focused { color(0xe5f6f2) } else { SOFT });
            }
            c.add(rect(z(9), y, w - z(110), z(48)), a);
            row.icon.paint(&s, z(20), y + z(8), z(32));
            let style = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
            let state = row.status(&self.catalog);
            let name = format!(
                "{}   ·   {}   ·   {}",
                row.localized("name"),
                row.field("version"),
                t(row.scope())
            );
            s.text(
                &name,
                rect(z(64), y + z(3), w - z(169), z(22)),
                z(14),
                true,
                DARK,
                style,
            );
            s.text(
                row.localized("description"),
                rect(z(64), y + z(25), w - z(169), z(20)),
                z(12),
                false,
                MUTED,
                style,
            );
            let button = rect(w - z(99), y + z(9), z(82), z(30));
            let get = Action::GetPlugin(i);
            let waiting = self.market.pending == Some(i);
            let enabled = self.market.rx.is_none()
                || (self.market.pending.is_none()
                    && matches!(state, Status::Open | Status::Incompatible));
            if enabled {
                c.add(button, get);
            }
            let label = if waiting {
                t("正在下载")
            } else {
                match state {
                    Status::Open => t("打开"),
                    Status::Update => t("更新"),
                    Status::Install => t("安装"),
                    Status::Incompatible => t("需升级"),
                }
            };
            let strong = enabled && (c.hover == get || state == Status::Update);
            s.rounded(
                button,
                z(8),
                if strong {
                    TEAL
                } else if focused {
                    WHITE
                } else {
                    SOFT
                },
            );
            if waiting && self.market.progress > 0 {
                s.fill(
                    rect(
                        button.left,
                        button.bottom - z(2),
                        z(82) * self.market.progress as i32 / 100,
                        z(2),
                    ),
                    TEAL,
                );
            }
            s.text(
                label,
                button,
                z(12),
                true,
                if strong {
                    WHITE
                } else if !enabled {
                    MUTED
                } else {
                    TEAL
                },
                style | DT_CENTER,
            );
        }
        s.fill(rect(0, foot, w, z(42)), SOFT);
        s.fill(rect(0, foot, w, 1), HAIRLINE);
        let btn = |x, width| rect(x, foot + z(6), z(width), z(30));
        c.button(&s, btn(z(7), 58), Action::Back, t("返回"), z(13));
        let msg = match (
            self.market.error,
            self.market.rx.is_some(),
            self.market.pending,
        ) {
            (Some(_), _, _) if !self.market.rows.is_empty() => t("缓存 · 重试"),
            (Some(_), _, _) => t("重试"),
            (_, true, Some(_)) => t("正在下载"),
            (_, true, _) => t("正在刷新…"),
            _ => t("刷新"),
        };
        c.button(&s, btn(w - z(111), 104), Action::Reload, msg, z(12));
        let mut start = z(66);
        if (w >= z(385) || pages.total() == 1)
            && let Action::Listing(i) = self.search.current()
            && let Some(index) = self
                .market
                .rows
                .get(i)
                .and_then(|r| self.catalog.find(r.id()))
        {
            let label = if self.catalog.entries[index].pinned {
                t("移出首页")
            } else {
                t("加到首页")
            };
            c.button(&s, btn(start, 82), Action::Pin(index), label, z(12));
            start += z(84);
        }
        if pages.total() > 1 {
            self.page_controls(&s, foot, start, w - z(112));
        }
        Some(s)
    }
}
impl App {
    pub(super) unsafe fn open_library(&mut self) {
        if self.bar.shopping() {
            return;
        }
        let b = &mut self.bar;
        b.market.from_manager = b.managing;
        b.managing = true;
        b.market.tab = Some(0);
        if b.market
            .last
            .is_none_or(|last| last.elapsed().as_secs() >= 300)
        {
            b.market.start(b.hwnd, None);
        }
        b.mode(false, "", tools::Position::default());
    }

    pub(super) unsafe fn listing_key(&mut self, i: usize, key: u16) {
        if self.bar.market.pending.is_some() {
            return;
        }
        if key == VK_RETURN {
            self.get_listing(i);
            return;
        }
        if key == VK_F1 {
            self.view_listing(i);
            return;
        }
        if let Some(index) = self
            .bar
            .market
            .rows
            .get(i)
            .and_then(|r| self.bar.catalog.find(r.id()))
        {
            match key {
                VK_D => self.change_plugin(Change::Pin(index)),
                VK_DELETE => self.change_plugin(Change::Remove(index)),
                VK_S => self.inspect_plugin(index, true),
                VK_APPS => self.plugin_menu(index),
                _ => (),
            }
        }
    }
    pub(super) unsafe fn get_listing(&mut self, i: usize) {
        let b = &mut self.bar;
        if !b.shopping() || b.market.pending.is_some() {
            return;
        }
        let Some(row) = b.market.rows.get(i).cloned() else {
            return;
        };
        b.search.select(Action::Listing(i), b.page);
        b.align_page();
        match row.status(&b.catalog) {
            Status::Open => {
                b.market.rx = None;
                if let Some(j) = b.catalog.find(row.id()) {
                    self.run_plugin(j);
                }
            }
            Status::Incompatible => self.view_listing(i),
            _ => {
                b.market.start(b.hwnd, Some(i));
                b.paint();
            }
        }
    }
    pub(super) unsafe fn view_listing(&mut self, i: usize) {
        let b = &mut self.bar;
        if b.market.pending.is_some() {
            return;
        }
        let Some(row) = b.market.rows.get(i).cloned() else {
            return;
        };
        b.search.select(Action::Listing(i), b.page);
        let kind = match row.field("mode") {
            "prompt" => t("在线模型 · 每次确认"),
            "actions" => t("组合操作 · 逐项确认权限"),
            "lan-transfer" => t("局域网传文件 · 手动开启共享"),
            _ => t("本机"),
        };
        let msg = format!(
            "{}   v{}\n{}   ·   {}   ·   {} B\n\n{}\n\n{}\n{}\n{}",
            row.localized("name"),
            row.field("version"),
            row.field("author"),
            row.field("license"),
            row.bytes,
            row.localized("description"),
            kind,
            row.id(),
            locale::render("需要轻划 {} 或更高版本", &[row.field("minVersion")])
        );
        let saved = b.snapshot();
        self.hide();
        notice(&msg);
        if let Some(s) = saved {
            self.bar.open_with(s.anchor, Some(s));
        }
    }
    pub unsafe fn store_done(&mut self) {
        let b = &mut self.bar;
        if !b.visible || !b.shopping() {
            return;
        }
        let Some(event) = b.market.rx.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        if !matches!(event, Event::Cache(_) | Event::Progress(_)) {
            b.market.rx = None;
            b.market.pending = None;
        }
        let rows = match event {
            Event::Progress(pct) => {
                b.market.progress = pct;
                None
            }
            Event::Cache(rows) => Some(rows),
            Event::Rows(Ok(rows)) => {
                snapling::about::record_refresh(true);
                b.market.last = Some(Instant::now());
                Some(rows)
            }
            Event::Rows(Err(err)) => {
                snapling::about::record_refresh(false);
                b.market.last = None;
                b.market.error = Some(err);
                None
            }
            Event::Download(i, result) => {
                if GetActiveWindow() != b.hwnd {
                    b.paint();
                    return;
                }
                let saved = b.snapshot();
                let item = b.market.rows.get(i).cloned();
                self.hide();
                if let Some(item) = item {
                    let result =
                        result
                            .map_err(|e| t(e).to_string())
                            .and_then(|(plugin, asset)| {
                                let c = &mut self.bar.catalog;
                                let action = match item.status(c) {
                                    Status::Install => t("安装"),
                                    Status::Update => t("更新"),
                                    _ => return Err(t("插件列表已更新，请重新打开后再试。").into()),
                                };
                                c.prepare_import(vec![*plugin.clone()])?;
                                let old = c.find(item.id()).map(|j| &c.entries[j]);
                                let text = format!(
                                    "{}\n\n{}  ·  {}  ·  plugins.snapling.net",
                                    plugins_ui::describe(&plugin, old),
                                    item.field("author"),
                                    item.field("license")
                                );
                                let text = if let Some(a) = &asset {
                                    format!("{text}\n{:.1} MB", a.size() as f64 / 1e6)
                                } else {
                                    text
                                };
                                if plugins_ui::confirm(
                                    &format!("{} · {}", t("插件商店"), action),
                                    &text,
                                ) {
                                    if let Some(a) = asset {
                                        a.install(&plugins_ui::config())?;
                                    }
                                    c.change(&plugins_ui::config(), Change::Install(plugin))?;
                                }
                                Ok(())
                            });
                    if let Err(err) = result {
                        notice(t(&err));
                        invalidate_catalog();
                    }
                }
                if let Some(s) = saved
                    && !input::exit_pending()
                {
                    self.bar.refresh_plugins();
                    self.bar.open_with(s.anchor, Some(s));
                }
                return;
            }
        };
        if let Some(rows) = rows {
            let old = match b.search.current() {
                Action::Listing(i) => b.market.rows.get(i).map(|v| v.id().to_owned()),
                _ => None,
            };
            b.market.rows = rows;
            b.prepare_mode(false, &b.query.clone(), tools::Position::default());
            if let Some(id) = old
                && let Some(i) = b.market.rows.iter().position(|r| r.id() == id)
            {
                b.search.select(Action::Listing(i), b.page);
            }
        }
        b.paint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "downloads public manifests only"]
    fn public_catalog_integrity() {
        let rows =
            library::parse(&get("catalog.json", library::INDEX_LIMIT, |_| {}).unwrap()).unwrap();
        let mut plugins = vec![];
        for row in rows.iter().filter(|r| r.compatible) {
            let p = fetch(row, |_| {}).unwrap_or_else(|e| panic!("{}: {e}", row.id()));
            assert!(!p.pinned);
            plugins.push(p);
        }
        println!("{} plugin manifests verified", plugins.len());
        assert!(Catalog::default().prepare_import(plugins).is_ok());
    }
}
