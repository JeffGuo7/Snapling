use super::*;
pub struct Card {
    pub point: POINT,
    pub title: String,
    pub source: String,
    pub body: String,
    pub valid: bool,
    pub paste: bool,
    pub copied: bool,
    pub screenshot: bool,
    pub extract: bool,
    pub preview: Option<picture::Preview>,
    pub source_copied: bool,
    pub scroll: i32,
    pub scale: i32,
    pub max_scroll: i32,
    pub wheel: Wheel,
    pub controls: Controls,
    pub middle: bool,
    pub owner: Option<usize>,
    pub failed: bool,
    pub original: bool,
    pub zoom_wheel: Wheel,
    other_scroll: i32,
    paragraph: reading::Paragraph,
    sample: reading::Paragraph,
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
            title: t("轻划翻译").into(),
            source: "".into(),
            body: t("正在翻译…").into(),
            valid: false,
            paste: false,
            copied: false,
            screenshot: false,
            extract: false,
            preview: None,
            source_copied: false,
            scroll: 0,
            scale: (dpi as i32).clamp(96, 288),
            max_scroll: 0,
            wheel: Wheel::default(),
            controls: Controls::default(),
            middle: false,
            owner: None,
            failed: false,
            original: false,
            zoom_wheel: Wheel::default(),
            other_scroll: 0,
            paragraph: reading::Paragraph::default(),
            sample: reading::Paragraph::default(),
        }
    }
    pub fn flip(&mut self) {
        self.original = !self.original;
        std::mem::swap(&mut self.scroll, &mut self.other_scroll);
    }
    pub fn lost_focus(&self) -> bool {
        self.owner
            .is_some_and(|owner| unsafe { GetForegroundWindow() as usize != owner })
    }
    pub fn render(&mut self) -> Option<(Surface, POINT)> {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        unsafe {
            GetMonitorInfoW(
                MonitorFromPoint(self.point, MONITOR_DEFAULTTONEAREST),
                &mut info,
            );
        }
        self.draw(info.rcWork)
    }
    fn draw(&mut self, work: RECT) -> Option<(Surface, POINT)> {
        if let Some(preview) = &self.preview {
            return preview.draw(
                work,
                self.scale,
                &mut self.controls,
                self.copied,
                self.source_copied,
            );
        }
        let scale = self.scale;
        let z = |v: i32| (v * scale + 48) / 96;
        let w = z(
            if (self.failed && self.screenshot)
                || self.body.chars().count() > 76
                || self.source.chars().count() > 90
            {
                456
            } else {
                388
            },
        )
        .min(work.right - work.left - z(12));
        let pad = z(18);
        let area = w - 2 * pad;
        let compare = self.valid && !self.source.is_empty() && !self.extract;
        let source_h = if self.source.is_empty() || self.original {
            0
        } else {
            let text = self.source.split_whitespace().collect::<Vec<_>>().join(" ");
            self.sample
                .measure(&text, z(14), area, reading::Style::Preview)
                + z(8)
        };
        let top = z(51) + source_h;
        let font = z(if self.valid { locale::prefs().font } else { 15 });
        let available = (work.bottom - work.top - top - z(87)).max(z(24));
        let text = if self.original {
            &self.source
        } else {
            &self.body
        };
        let style = if self.valid {
            reading::Style::Body
        } else {
            reading::Style::Message
        };
        let full = self.paragraph.measure(text, font, area, style);
        let shown = full.min(z(302)).min(available);
        let foot = top + shown + z(14);
        let h = foot + z(49);
        let s = Surface::frame(w, h)?;
        s.fill(rect(0, 0, w, h), WHITE);
        self.controls.clear();
        (if self.extract {
            tools::Icon::Plugin(104)
        } else {
            tools::TRANSLATE_ICON
        })
        .paint(&s, pad, z(14), z(22));
        s.text(
            &self.title,
            rect(
                pad + z(30),
                z(9),
                area - z(if compare {
                    204
                } else if self.valid {
                    154
                } else {
                    68
                }),
                z(32),
            ),
            z(13),
            true,
            TEAL,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        s.close_button(&mut self.controls, rect(w - z(42), z(10), z(30), z(30)));
        if self.valid {
            reading::zoom_controls(&s, &mut self.controls, w - z(132), z(10), scale);
        }
        if compare {
            self.controls.button(
                &s,
                rect(w - z(193), z(10), z(56), z(29)),
                Action::Original,
                if self.original {
                    t("看译文")
                } else {
                    t("看原文")
                },
                z(12),
            );
        }
        if source_h > 0 {
            self.sample
                .paint(&s, rect(pad, z(49), area, source_h - z(8)), &mut 0);
        }
        self.max_scroll = self
            .paragraph
            .paint(&s, rect(pad, top, area, shown), &mut self.scroll);
        s.fill(rect(0, foot, w, h - foot), SOFT);
        s.fill(rect(0, foot, w, 1), HAIRLINE);
        let y = foot + z(9);
        let btn = |x, width| rect(x, y, z(width), z(31));
        let show_source = self.screenshot && !self.source.is_empty() && !self.original;
        if show_source {
            self.controls.button(
                &s,
                btn(z(9), 84),
                Action::CopySource,
                if self.source_copied {
                    t("已复制")
                } else {
                    t("复制原文")
                },
                z(13),
            );
        } else {
            self.controls
                .button(&s, btn(z(9), 70), Action::Input, t("全部工具"), z(13));
        }
        self.controls.button(
            &s,
            btn(z(if show_source { 95 } else { 81 }), 78),
            Action::Capture,
            if self.screenshot || self.extract {
                t("重新框选")
            } else {
                t("截图")
            },
            z(13),
        );
        let (action, title) = if self.original {
            (
                Action::CopySource,
                if self.source_copied {
                    t("已复制")
                } else {
                    t("复制原文")
                },
            )
        } else if self.valid {
            (
                Action::Copy,
                if self.copied {
                    t("已复制")
                } else {
                    if self.extract {
                        t("复制文字")
                    } else {
                        t("复制译文")
                    }
                },
            )
        } else if self.paste {
            (Action::Paste, t("粘贴翻译"))
        } else if !self.extract && self.failed && self.screenshot && self.source.is_empty() {
            (Action::Settings, t("模型设置"))
        } else if self.failed && !self.source.is_empty() {
            self.controls.button(
                &s,
                btn(w - z(if self.screenshot { 189 } else { 168 }), 65),
                Action::Settings,
                t("模型设置"),
                z(13),
            );
            (
                Action::Retry,
                if self.screenshot {
                    t("重试文字翻译")
                } else {
                    t("重新翻译")
                },
            )
        } else {
            (Action::None, "")
        };
        if action != Action::None {
            let width = if action == Action::Retry && self.screenshot {
                103
            } else {
                84
            };
            self.controls
                .button(&s, btn(w - z(width + 14), width), action, title, z(13))
        }
        Some((s, near_cursor(work, self.point, w, h, z(6))))
    }
}

// During a drag the shared interior already contains the right pixels. Keep the
// selection outlines and both labels in the region, including at screen edges.
pub struct Damage(pub HRGN);
impl Drop for Damage {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
impl Damage {
    unsafe fn new(r: RECT) -> Option<Self> {
        let handle = CreateRectRgnIndirect(&r);
        if handle.is_null() {
            None
        } else {
            Some(Self(handle))
        }
    }
    unsafe fn add(&self, r: RECT, mode: RGN_COMBINE_MODE) -> Option<()> {
        let other = Self::new(r)?;
        (CombineRgn(self.0, self.0, other.0, mode) != 0).then_some(())
    }
    unsafe fn between((prev, tag): (RECT, RECT), next: RECT, label: RECT) -> Option<Self> {
        let mut bounds = RECT::default();
        UnionRect(&mut bounds, &prev, &next);
        InflateRect(&mut bounds, 1, 1);
        let diff = Self::new(bounds)?;
        let mut inside = RECT::default();
        if IntersectRect(&mut inside, &prev, &next) != 0 {
            diff.add(inside, RGN_DIFF)?;
        }
        for mut r in [tag, label] {
            InflateRect(&mut r, 1, 1);
            diff.add(r, RGN_OR)?;
        }
        Some(diff)
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum ShotAction {
    Copy,
    Translate,
    Save,
    Cancel,
}
const SHOT_BUTTONS: [(ShotAction, i32, i32, &str); 4] = [
    (ShotAction::Copy, 6, 88, "复制  ↵"),
    (ShotAction::Translate, 98, 106, "翻译  T"),
    (ShotAction::Save, 208, 79, "保存  S"),
    (ShotAction::Cancel, 290, 40, "×"),
];
pub struct Shot {
    pub extract: bool,
    last_drag: Option<(RECT, RECT)>,
    pub origin: POINT,
    pub original: Surface,
    pub drag: Option<region::Drag>,
    pub area: RECT,
    buttons: [RECT; SHOT_BUTTONS.len()],
    pub monitor: RECT,
    pub factor: i32,
}
impl Shot {
    pub fn hit(&self, p: POINT) -> Option<ShotAction> {
        self.buttons
            .iter()
            .position(|&r| contains(r, p))
            .map(|i| SHOT_BUTTONS[i].0)
    }
    pub fn capture() -> Option<Self> {
        unsafe {
            let origin = POINT {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            };
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            // Private integration desktops cannot read the live screen. Exercise
            // the real crop UI on a synthetic frame, never the user's desktop.
            #[cfg(test)]
            let source = None;
            #[cfg(not(test))]
            let source = Some(origin);
            let original = Surface::new(w, h, source)?;
            #[cfg(test)]
            original.fill(rect(0, 0, w, h), color(0x19716d));
            let mut v = Self {
                origin,
                original,
                drag: None,
                last_drag: None,
                extract: false,
                area: RECT::default(),
                buttons: [RECT::default(); SHOT_BUTTONS.len()],
                monitor: RECT::default(),
                factor: 96,
            };
            v.target(cursor());
            Some(v)
        }
    }
    // Blend into the clipped destination. A third desktop-sized bitmap
    // would cost another 31.6 MiB at 4K, even before extracting the crop.
    fn dim(&self, s: &Surface) {
        let (w, h) = (s.w, s.h);
        s.fill(rect(0, 0, w, h), color(0x0b1825));
        unsafe {
            if GdiAlphaBlend(
                s.dc,
                0,
                0,
                w,
                h,
                self.original.dc,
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
                s.blit(&self.original, rect(0, 0, w, h));
            }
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
    pub fn begin(&mut self, p: POINT) {
        self.drag = Some(region::Drag {
            start: p,
            original: self.area,
            edit: region::hit(self.area, p, self.factor),
        });
        self.update(p);
    }
    pub fn update(&mut self, p: POINT) {
        if let Some(drag) = self.drag {
            self.area = drag.bounds(p, self.original.w, self.original.h);
        }
    }
    pub fn render(&mut self, s: &Surface) -> Option<Damage> {
        let prev = self.last_drag.take();
        let m = self.monitor;
        let z = |n: i32| n * self.factor / 96;
        let r = self.area;
        self.buttons = [RECT::default(); SHOT_BUTTONS.len()];
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 2 || h < 2 {
            self.dim(s);
            let hint_w = z(if locale::ui() == locale::Language::Zh {
                348
            } else {
                440
            })
            .min(m.right - m.left - z(12));
            let hint = rect(
                (m.left + m.right - hint_w) / 2,
                m.top + z(35),
                hint_w,
                z(40),
            );
            s.rounded(hint, z(10), DARK);
            s.label(
                t("拖动框选  ·  T 翻译  ·  双击复制  ·  Esc 取消"),
                hint,
                z(14),
                WHITE,
                false,
            );
            return None;
        }
        let size = rect(
            r.left.max(m.left).min(m.right - z(125)),
            (r.top - z(31)).max(m.top),
            z(122),
            z(26),
        );
        let damage = if self.drag.is_some() {
            self.last_drag = Some((r, size));
            prev.and_then(|old| unsafe { Damage::between(old, r, size) })
                .filter(|d| unsafe { SelectClipRgn(s.dc, d.0) != 0 })
        } else {
            None
        };
        self.dim(s);
        s.blit(&self.original, r);
        s.border(rect(r.left - 1, r.top - 1, w + 2, h + 2), color(0x24e1be));
        if damage.is_some() {
            unsafe {
                SelectClipRgn(s.dc, null_mut());
            }
        }
        s.rounded(size, z(6), DARK);
        s.label(&format!("{w} × {h}"), size, z(13), WHITE, true);
        if self.drag.is_some() {
            return damage;
        }
        // Handles are an overlay only. Copy, save and OCR read the original pixels.
        if w >= z(26) && h >= z(26) {
            let a = z(4).max(2);
            for x in [r.left, (r.left + r.right) / 2, r.right] {
                for y in [r.top, (r.top + r.bottom) / 2, r.bottom] {
                    if x != r.left && x != r.right && y != r.top && y != r.bottom {
                        continue;
                    }
                    s.rounded(rect(x - a, y - a, 2 * a, 2 * a), a, TEAL);
                    let v = (a - z(1).max(1)).max(1);
                    s.rounded(rect(x - v, y - v, 2 * v, 2 * v), v, WHITE);
                }
            }
        }
        // Keep all actions reachable on narrow portrait displays.
        let scale = self.factor.min(((m.right - m.left) * 96 / 348).max(1));
        let z = |n: i32| (n * scale + 48) / 96;
        let tw = z(336);
        let left = (r.right - tw).clamp(m.left + z(5), (m.right - tw - z(5)).max(m.left + z(5)));
        let top = if r.bottom + z(58) < m.bottom {
            r.bottom + z(9)
        } else {
            (r.top - z(55)).max(m.top + z(8))
        };
        s.rounded(rect(left, top, tw, z(46)), z(10), WHITE);
        for (i, &(action, dx, ww, label)) in SHOT_BUTTONS.iter().enumerate() {
            let mut b = rect(left + z(dx), top + z(6), z(ww), z(34));
            self.buttons[i] = b;
            let ink = match action {
                ShotAction::Copy => {
                    s.rounded(b, z(7), TEAL);
                    WHITE
                }
                ShotAction::Translate => {
                    s.rounded(b, z(7), MINT);
                    (if self.extract {
                        tools::Icon::Plugin(104)
                    } else {
                        tools::TRANSLATE_ICON
                    })
                    .paint(s, b.left + z(8), b.top + z(6), z(22));
                    b.left += z(25);
                    TEAL
                }
                _ => DARK,
            };
            let label = match action {
                ShotAction::Copy if self.extract => t("复制 C"),
                ShotAction::Translate if self.extract => t("提取 ↵"),
                _ => t(label),
            };
            s.label(
                label,
                b,
                z(if action == ShotAction::Cancel { 21 } else { 13 }),
                ink,
                matches!(action, ShotAction::Copy | ShotAction::Translate),
            );
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "native rendering benchmark"]
    fn render_bench() {
        let (w, h) = (3840, 2160);
        let mut shot = Shot {
            origin: POINT::default(),
            original: Surface::new(w, h, None).unwrap(),
            last_drag: None,
            extract: false,
            drag: None,
            area: RECT::default(),
            buttons: [RECT::default(); SHOT_BUTTONS.len()],
            monitor: rect(0, 0, w, h),
            factor: 144,
        };
        shot.original.fill(shot.monitor, WHITE);
        let frame = Surface::new(w, h, None).unwrap();
        shot.begin(POINT { x: 90, y: 120 });
        let mut samples = vec![];
        for i in 0..210 {
            let start = std::time::Instant::now();
            shot.update(POINT {
                x: 2400 + i * 4,
                y: 1380 + i * 2,
            });
            shot.render(&frame);
            unsafe {
                GdiFlush();
            }
            if i >= 10 {
                samples.push(start.elapsed().as_micros());
            }
        }
        samples.sort_unstable();
        println!("4K drag us: median {} p95 {}", samples[100], samples[189]);
    }

    #[test]
    fn card_edges_and_actions() {
        let work = rect(-1080, -127, 1080, 1920);
        for scale in [96, 120, 144, 192, 288] {
            for point in [POINT { x: -1080, y: -127 }, POINT { x: -1, y: 1792 }] {
                let mut c = Card::new(point);
                c.scale = scale;
                c.valid = true;
                let (s, p) = c.draw(work).unwrap();
                assert!(
                    p.x >= work.left
                        && p.x + s.w <= work.right
                        && p.y >= work.top
                        && p.y + s.h <= work.bottom
                );
                let z = |v: i32| (v * scale + 48) / 96;
                let hit = |x, y| c.controls.hit(POINT { x, y });
                assert_eq!(hit(s.w - z(28), z(26)), Action::Dismiss);
                assert_eq!(hit(s.w - z(54), s.h - z(23)), Action::Copy);
                assert_eq!(hit(z(46), s.h - z(23)), Action::Input);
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
        c.source =
            "Please translate this text in the desktop application without switching windows. "
                .repeat(5);
        let (long, _) = c.render().unwrap();
        save_png(
            "target/popup-long.png".as_ref(),
            long.w,
            long.h,
            long.pixels(rect(0, 0, long.w, long.h)).unwrap(),
        )
        .unwrap();
        c.render().unwrap();
        assert!(c.max_scroll > 0);
        c.scroll = 99999;
        c.render().unwrap();
        assert_eq!(c.scroll, c.max_scroll);
    }
    #[test]
    #[ignore = "requires Windows Chinese and English OCR"]
    fn screenshot_translation() -> Result<(), Box<dyn std::error::Error>> {
        let seq = unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        // Exercise real OCR and layout with fixed replies. No provider receives test images.
        let en = "Please send me the file.";
        let zh = "请把文件发给我。";
        for (sample, body, pair) in [(en, zh, "en-zh"), (zh, en, "zh-en")] {
            let src = Surface::new(700, 200, None).unwrap();
            src.fill(rect(0, 0, 700, 200), WHITE);
            src.text(
                "Not selected",
                rect(12, 5, 550, 50),
                28,
                false,
                DARK,
                DT_SINGLELINE,
            );
            src.text(
                sample,
                rect(47, 96, 630, 60),
                32,
                false,
                DARK,
                DT_SINGLELINE,
            );
            let crop = ocr::Crop {
                width: 620,
                height: 90,
                pixels: src.pixels(rect(30, 80, 620, 90)).unwrap(),
            };
            let layout = super::ocr::recognize(&crop, Default::default())?;
            println!("{:?}", layout.boxes);
            save_png(
                format!("target/source-{pair}.png").as_ref(),
                crop.width,
                crop.height,
                crop.pixels.clone(),
            )?;
            let source = layout.text;
            assert_eq!(source, sample);
            assert_eq!(engine::direction(&source).1, engine::detect(body));
            assert_ne!(engine::direction(body), engine::direction(&source));
            let mut card = Card::new(POINT { x: 160, y: 180 });
            card.valid = true;
            card.screenshot = true;
            let pixels = picture::compose(&crop, &layout.boxes, &source, body, || false)
                .expect("aligned translation");
            assert_ne!(pixels, crop.pixels);
            let mut preview = picture::Preview::new(std::sync::Arc::new(crop), card.point);
            preview.translated = Some(pixels);
            card.preview = Some(preview);
            card.source = source;
            card.title = format!(
                "截图翻译  ·  {}",
                if pair == "en-zh" {
                    "英语 → 中文"
                } else {
                    "中文 → 英语"
                }
            );
            card.body = body.into();
            card.scale = 144;
            let (s, _) = card.draw(rect(0, 0, 1920, 1080)).unwrap();
            for (x, action) in [
                (60, Action::Compare),
                (160, Action::CopySource),
                (290, Action::Copy),
                (s.w - 145, Action::CopyImage),
            ] {
                assert_eq!(card.controls.hit(POINT { x, y: s.h - 35 }), action);
            }
            save_png(
                format!("target/ocr-{pair}.png").as_ref(),
                s.w,
                s.h,
                s.pixels(rect(0, 0, s.w, s.h)).unwrap(),
            )?;
        }
        assert_eq!(seq, unsafe {
            windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber()
        });
        Ok(())
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop, checks capture in memory only"]
    fn desktop_capture_available() {
        let shot = Shot::capture().expect("desktop capture unavailable");
        assert!(shot.original.w > 0 && shot.original.h > 0);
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
        let mut shot = Shot {
            origin: POINT { x: -1080, y: -127 },
            original: src,
            last_drag: None,
            extract: false,
            drag: None,
            area: RECT::default(),
            buttons: [RECT::default(); SHOT_BUTTONS.len()],
            monitor: rect(0, 0, w, h),
            factor: 120,
        };
        shot.begin(POINT { x: 571, y: 193 });
        shot.update(POINT { x: 86, y: 70 });
        let drag = shot.drag.take();
        assert_eq!(shot.area.left, 86);
        assert_eq!(shot.area.bottom, 193);
        let dst = Surface::new(w, h, None).unwrap();
        shot.render(&dst);
        for (i, button) in shot.buttons.iter().enumerate() {
            assert!(button.left >= 0 && button.right <= w && button.bottom <= h);
            assert_eq!(
                shot.hit(POINT {
                    x: (button.left + button.right) / 2,
                    y: (button.top + button.bottom) / 2
                }),
                Some(SHOT_BUTTONS[i].0)
            );
        }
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
        // Change direction, cross the anchor, hit edges and shrink to zero.
        let reference = Surface::new(w, h, None).unwrap();
        shot.drag = drag;
        for (x, y) in [
            (0, 0),
            (40, 2),
            (41, 7),
            (570, 192),
            (606, 298),
            (580, 280),
            (650, 330),
            (23, 250),
            (20, 60),
            (11, 51),
            (16, 55),
        ] {
            shot.update(POINT { x, y });
            let incremental = shot.render(&dst);
            let last = shot.last_drag.take();
            shot.render(&reference);
            shot.last_drag = last;
            let actual = dst.pixels(shot.monitor).unwrap();
            let expected = reference.pixels(shot.monitor).unwrap();
            assert!(actual == expected, "drag mismatch at {x},{y}");
            if x == 41 {
                assert!(incremental.is_some());
            }
        }
    }
}
