use super::*;
pub struct Card {
    pub point: POINT,
    pub title: String,
    pub source: String,
    pub body: String,
    pub valid: bool,
    pub paste: bool,
    pub copied: bool,
    pub scroll: i32,
    pub scale: i32,
    pub max_scroll: i32,
    pub copy: RECT,
    pub close: RECT,
    exit: RECT,
    pub capture: RECT,
    pub middle: bool,
    pub toolbar: bool,
    pub hover: u8,
}
impl Card {
    pub fn new(point: POINT) -> Self {
        let mut dpi = 96;
        unsafe {
            let mut y = 96;
            GetDpiForMonitor(
                MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST),
                MDT_EFFECTIVE_DPI,
                &mut dpi,
                &mut y,
            );
        }
        Self {
            point,
            title: "轻划翻译".into(),
            source: "".into(),
            body: "正在翻译…".into(),
            valid: false,
            paste: false,
            copied: false,
            scroll: 0,
            scale: (dpi as i32).clamp(96, 288),
            max_scroll: 0,
            copy: RECT::default(),
            close: RECT::default(),
            exit: RECT::default(),
            capture: RECT::default(),
            middle: false,
            toolbar: false,
            hover: 0,
        }
    }
    pub fn hit(&self, p: POINT) -> u8 {
        if contains(self.capture, p) {
            1
        } else if contains(self.copy, p) {
            2
        } else if contains(self.close, p) {
            3
        } else if self.toolbar && contains(self.exit, p) {
            4
        } else {
            0
        }
    }
    fn tools(&mut self, work: RECT) -> Option<(Surface, POINT)> {
        let sc = self.scale;
        let z = |n: i32| (n * sc + 48) / 96;
        let (w, h) = (z(290), z(54));
        let s = Surface::new(w, h, None)?;
        s.fill(rect(0, 0, w, h), WHITE);
        self.capture = rect(z(7), z(7), z(92), z(40));
        self.copy = rect(z(105), z(7), z(89), z(40));
        self.exit = rect(z(204), z(9), z(46), z(36));
        self.close = rect(z(253), z(9), z(31), z(36));
        bar::draw_exit(&s, self.exit, sc, self.hover == 4);
        s.rounded(
            self.capture,
            z(8),
            if self.hover == 1 {
                color(0x04594f)
            } else {
                TEAL
            },
        );
        // Four viewfinder corners and a center dot.
        for (x, y, dx, dy) in [
            (24, 19, 0, 0),
            (40, 19, -5, 0),
            (24, 35, 0, -5),
            (40, 35, -5, -5),
        ] {
            s.fill(rect(z(x + dx), z(y - 1), z(6), z(2)), WHITE);
            s.fill(rect(z(x - 1), z(y + dy), z(2), z(6)), WHITE);
        }
        s.rounded(rect(z(30), z(25), z(4), z(4)), z(2), WHITE);
        s.label("截图", rect(z(45), z(6), z(45), z(41)), z(15), WHITE, true);
        if self.hover == 2 {
            s.rounded(self.copy, z(7), MINT);
        }
        let ink = if self.hover == 2 { TEAL } else { DARK };
        s.rounded(rect(z(119), z(17), z(20), z(20)), z(5), ink);
        s.label("译", rect(z(119), z(16), z(20), z(21)), z(13), WHITE, true);
        s.label("翻译", rect(z(143), z(6), z(42), z(41)), z(15), ink, true);
        if self.hover == 3 {
            s.rounded(self.close, z(7), color(0xf0f3f5));
        }
        s.label("×", self.close, z(21), MUTED, false);
        let x = (self.point.x - z(102)).clamp(
            work.left + z(5),
            (work.right - w - z(5)).max(work.left + z(5)),
        );
        let y = if self.point.y + h + z(16) < work.bottom {
            self.point.y + z(11)
        } else {
            self.point.y - h - z(11)
        };
        let y = y.clamp(
            work.top + z(5),
            (work.bottom - h - z(5)).max(work.top + z(5)),
        );
        Some((s, POINT { x, y }))
    }
    pub fn render(&mut self) -> Option<(Surface, POINT)> {
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        unsafe {
            GetMonitorInfoW(
                MonitorFromPoint(self.point, MONITOR_DEFAULTTONEAREST),
                &mut m,
            );
        }
        let a = m.rcWork;
        if self.toolbar {
            return self.tools(a);
        }
        self.copy = RECT::default();
        let sc = self.scale;
        let z = |n: i32| (n * sc + 48) / 96;
        let width = z(if self.body.chars().count() > 75 {
            424
        } else {
            344
        })
        .min(a.right - a.left - z(16));
        let pad = z(17);
        let area = width - 2 * pad;
        let measure = Surface::new(1, 1, None)?;
        let source = if self.source.is_empty() {
            String::new()
        } else {
            self.source.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let top = if source.is_empty() { z(46) } else { z(73) };
        let size = z(17);
        let flags = DT_WORDBREAK | DT_EXTERNALLEADING;
        let full = measure
            .text(
                &self.body,
                rect(0, 0, area, 0),
                size,
                false,
                DARK,
                flags | DT_CALCRECT,
            )
            .max(z(25));
        let shown = full.min(z(276).min((a.bottom - a.top) / 2));
        self.max_scroll = (full - shown).max(0);
        self.scroll = self.scroll.clamp(0, self.max_scroll);
        let h = top + shown + z(19);
        let s = Surface::new(width, h, None)?;
        s.fill(rect(0, 0, width, h), WHITE);
        unsafe {
            bar::logo(&s, pad, z(14), z(23));
        }
        s.text(
            &self.title,
            rect(pad + z(29), z(12), area - z(142), z(26)),
            z(13),
            true,
            TEAL,
            DT_VCENTER | DT_SINGLELINE,
        );
        self.close = rect(width - z(38), z(9), z(30), z(31));
        self.capture = rect(width - z(165), z(11), z(49), z(27));
        if self.hover == 1 {
            s.rounded(self.capture, z(7), MINT);
        }
        s.label("截图", self.capture, z(12), TEAL, true);
        if self.hover == 3 {
            s.rounded(self.close, z(7), color(0xf0f3f5));
        }
        s.label("×", self.close, z(21), MUTED, false);
        if self.valid || self.paste {
            self.copy = rect(width - z(111), z(11), z(70), z(27));
            s.rounded(
                self.copy,
                z(7),
                if self.hover == 2 {
                    color(0xc9eee3)
                } else {
                    MINT
                },
            );
            s.label(
                if self.paste {
                    "粘贴翻译"
                } else if self.copied {
                    "已复制"
                } else {
                    "复制译文"
                },
                self.copy,
                z(12),
                TEAL,
                true,
            );
        }
        if !source.is_empty() {
            s.text(
                &source,
                rect(pad, z(43), area, z(22)),
                z(13),
                false,
                MUTED,
                DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );
        }
        unsafe {
            let saved = SaveDC(s.dc);
            IntersectClipRect(s.dc, pad, top, pad + area, top + shown);
            s.text(
                &self.body,
                rect(pad, top - self.scroll, area, full + z(5)),
                size,
                false,
                DARK,
                flags,
            );
            RestoreDC(s.dc, saved);
        }
        if self.max_scroll > 0 {
            let thumb = (shown * shown / full).max(z(14));
            s.rounded(
                rect(
                    width - z(8),
                    top + self.scroll * (shown - thumb) / self.max_scroll,
                    z(3),
                    thumb,
                ),
                z(2),
                color(0xb7c7ca),
            );
        }
        let gap = z(14);
        let x = (self.point.x - z(18))
            .clamp(a.left + z(6), (a.right - width - z(6)).max(a.left + z(6)));
        let y = if self.point.y + h + gap < a.bottom - z(6) {
            self.point.y + gap
        } else {
            (self.point.y - h - gap).max(a.top + z(6))
        };
        Some((s, POINT { x, y }))
    }
}

pub struct Shot {
    pub origin: POINT,
    pub original: Surface,
    shade: Surface,
    pub anchor: Option<POINT>,
    pub area: RECT,
    pub dragging: bool,
    pub buttons: [RECT; 3],
    pub monitor: RECT,
    pub factor: i32,
}
impl Shot {
    pub fn capture() -> Option<Self> {
        unsafe {
            let origin = POINT {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            };
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            let original = Surface::new(w, h, Some(origin))?;
            let shade = Surface::new(w, h, None)?;
            shade.fill(rect(0, 0, w, h), color(0x0b1825));
            if GdiAlphaBlend(
                shade.dc,
                0,
                0,
                w,
                h,
                original.dc,
                0,
                0,
                w,
                h,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 148,
                    AlphaFormat: 0,
                },
            ) == 0
            {
                return None;
            }
            let mut v = Self {
                origin,
                original,
                shade,
                anchor: None,
                area: RECT::default(),
                dragging: false,
                buttons: [RECT::default(); 3],
                monitor: RECT::default(),
                factor: 96,
            };
            v.target(cursor());
            Some(v)
        }
    }
    pub fn target(&mut self, p: POINT) {
        unsafe {
            let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as _,
                ..Default::default()
            };
            GetMonitorInfoW(mon, &mut info);
            self.monitor = info.rcMonitor;
            OffsetRect(&mut self.monitor, -self.origin.x, -self.origin.y);
            let (mut x, mut y) = (96, 96);
            GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            self.factor = x as i32;
        }
    }
    pub fn update(&mut self, p: POINT) {
        if let Some(a) = self.anchor {
            let x = p.x.clamp(0, self.original.w);
            let y = p.y.clamp(0, self.original.h);
            self.area = rect(x.min(a.x), y.min(a.y), (x - a.x).abs(), (y - a.y).abs())
        }
    }
    pub fn render(&mut self, s: &Surface) {
        s.blit(&self.shade, rect(0, 0, s.w, s.h));
        let m = self.monitor;
        let z = |n: i32| n * self.factor / 96;
        let r = self.area;
        self.buttons = [RECT::default(); 3];
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 2 || h < 2 {
            let hint = rect(
                (m.left + m.right - z(318)) / 2,
                m.top + z(35),
                z(318),
                z(40),
            );
            s.rounded(hint, z(10), DARK);
            s.label(
                "拖动框选   ·   双击复制   ·   Esc 取消",
                hint,
                z(14),
                WHITE,
                false,
            );
            return;
        }
        s.blit(&self.original, r);
        s.border(rect(r.left - 1, r.top - 1, w + 2, h + 2), color(0x24e1be));
        let size = rect(
            r.left.max(m.left).min(m.right - z(125)),
            (r.top - z(31)).max(m.top),
            z(122),
            z(26),
        );
        s.rounded(size, z(6), DARK);
        s.label(&format!("{w} × {h}"), size, z(13), WHITE, true);
        if self.dragging {
            return;
        }
        let tw = z(244);
        let left = (r.right - tw).clamp(m.left + z(5), m.right - tw - z(5));
        let top = if r.bottom + z(58) < m.bottom {
            r.bottom + z(9)
        } else {
            (r.top - z(55)).max(m.top + z(8))
        };
        s.rounded(rect(left, top, tw, z(46)), z(10), WHITE);
        for (i, (dx, ww, label)) in [(6, 99, "复制  ↵"), (108, 83, "保存  S"), (194, 44, "×")]
            .iter()
            .enumerate()
        {
            let b = rect(left + z(*dx), top + z(6), z(*ww), z(34));
            self.buttons[i] = b;
            if i == 0 {
                s.rounded(b, z(7), TEAL)
            }
            s.label(
                label,
                b,
                z(if i == 2 { 21 } else { 14 }),
                if i == 0 { WHITE } else { DARK },
                i == 0,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_edges_and_actions() {
        for scale in [96, 144, 192] {
            let work = rect(-1080, -127, 1080, 1920);
            for point in [POINT { x: -1080, y: -127 }, POINT { x: -1, y: 1792 }] {
                let mut c = Card::new(point);
                c.scale = scale;
                c.toolbar = true;
                let (surface, pos) = c.tools(work).unwrap();
                assert!(pos.x >= work.left && pos.x + surface.w <= work.right);
                assert!(pos.y >= work.top && pos.y + surface.h <= work.bottom);
                for (r, id) in [(c.capture, 1), (c.copy, 2), (c.close, 3), (c.exit, 4)] {
                    assert_eq!(
                        c.hit(POINT {
                            x: (r.left + r.right) / 2,
                            y: (r.top + r.bottom) / 2
                        }),
                        id
                    );
                }
                if scale == 144 && point.x == -1 {
                    save_png(
                        "target/panel.png".as_ref(),
                        surface.w,
                        surface.h,
                        surface.pixels(rect(0, 0, surface.w, surface.h)).unwrap(),
                    )
                    .unwrap();
                }
            }
        }
    }
    #[test]
    fn native_render() {
        let mut c = Card::new(POINT { x: 200, y: 200 });
        c.source = "Select text and click the middle mouse button.".to_owned();
        c.valid = true;
        c.title = "英语 → 中文".into();
        c.body = "选择文本并单击鼠标中键。".into();
        c.scale = 144;
        let (s, _) = c.render().unwrap();
        assert_eq!(c.max_scroll, 0);
        save_png(
            "target/popup.png".as_ref(),
            s.w,
            s.h,
            s.pixels(rect(0, 0, s.w, s.h)).unwrap(),
        )
        .unwrap();
        c.body = "选中一段文字，按下鼠标中键即可翻译。".repeat(60);
        c.render().unwrap();
        assert!(c.max_scroll > 0);
        c.scroll = 99999;
        c.render().unwrap();
        assert_eq!(c.scroll, c.max_scroll);
    }
    #[test]
    fn crop() {
        let (w, h) = (650, 330);
        let src = Surface::new(w, h, None).unwrap();
        src.fill(rect(0, 0, w, h), WHITE);
        src.fill(rect(0, 0, w, 40), MINT);
        src.text(
            "Quick start",
            rect(108, 92, 400, 48),
            26,
            true,
            DARK,
            DT_SINGLELINE,
        );
        src.text(
            "Select text and click the middle mouse button.",
            rect(108, 145, 465, 46),
            18,
            false,
            MUTED,
            DT_SINGLELINE,
        );
        let shade = Surface::new(w, h, None).unwrap();
        shade.fill(rect(0, 0, w, h), DARK);
        unsafe {
            GdiAlphaBlend(
                shade.dc,
                0,
                0,
                w,
                h,
                src.dc,
                0,
                0,
                w,
                h,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 148,
                    AlphaFormat: 0,
                },
            );
        }
        let mut shot = Shot {
            origin: POINT { x: -1080, y: -127 },
            original: src,
            shade,
            anchor: Some(POINT { x: 571, y: 193 }),
            area: RECT::default(),
            dragging: false,
            buttons: [RECT::default(); 3],
            monitor: rect(0, 0, w, h),
            factor: 120,
        };
        shot.update(POINT { x: 86, y: 70 });
        assert_eq!(shot.area.left, 86);
        assert_eq!(shot.area.bottom, 193);
        let dst = Surface::new(w, h, None).unwrap();
        shot.render(&dst);
        assert_eq!(
            &shot.original.pixels(rect(0, 0, 1, 1)).unwrap(),
            &[240, 246, 226, 255]
        );
        assert_eq!(
            shot.original.pixels(shot.area).unwrap().len(),
            485 * 123 * 4
        );
        save_png(
            "target/shot.png".as_ref(),
            w,
            h,
            dst.pixels(rect(0, 0, w, h)).unwrap(),
        )
        .unwrap();
    }
}
