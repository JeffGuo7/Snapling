//! The picker owns one frozen desktop plus a card-sized patch. Restore that
//! patch before sampling, even when the pointer jumps across the old card.
use super::*;

fn hex(pixel: u32) -> String {
    format!("#{:06X}", color(pixel))
}

#[derive(Default)]
struct Lens {
    saved: Option<(RECT, Surface)>,
}

impl Lens {
    fn restore(&self, screen: &Surface) -> Option<()> {
        if let Some((r, patch)) = &self.saved
            && unsafe {
                BitBlt(
                    screen.dc, r.left, r.top, patch.w, patch.h, patch.dc, 0, 0, SRCCOPY,
                )
            } == 0
        {
            return None;
        }
        Some(())
    }

    // Point and monitor are both relative to the virtual desktop bitmap.
    fn draw(
        &mut self,
        screen: &Surface,
        point: POINT,
        monitor: RECT,
        dpi: i32,
    ) -> Option<(RECT, String)> {
        self.restore(screen)?;
        let pixel = unsafe { GetPixel(screen.dc, point.x, point.y) };
        if pixel == u32::MAX {
            return None;
        }
        let text = hex(pixel);
        let dpi = dpi
            .clamp(96, 288)
            .min((monitor.right - monitor.left) * 96 / 296)
            .min((monitor.bottom - monitor.top) * 96 / 130)
            .max(1);
        let z = |n| (n * dpi + 48) / 96;
        let (w, h) = (z(264), z(104));
        let beside = point.x + w + z(24) <= monitor.right;
        let left = point.x - w - z(16);
        let x = if beside {
            point.x + z(16)
        } else {
            left.max(monitor.left)
        };
        let y = if !beside && left < monitor.left {
            // Portrait displays may have insufficient room on either side.
            if point.y + h + z(24) <= monitor.bottom {
                point.y + z(16)
            } else {
                point.y - h - z(16)
            }
        } else {
            point.y - h / 2
        };
        let y = y.clamp(monitor.top, (monitor.bottom - h).max(monitor.top));
        let r = rect(x, y, w, h);
        let patch = self
            .saved
            .take()
            .map(|(_, p)| p)
            .filter(|p| p.w == w && p.h == h)
            .or_else(|| Surface::new(w, h, None))?;
        if unsafe { BitBlt(patch.dc, 0, 0, w, h, screen.dc, x, y, SRCCOPY) } == 0 {
            return None;
        }
        self.saved = Some((r, patch));
        let area = |a, b, c, d| rect(x + z(a), y + z(b), z(c), z(d));
        screen.rounded(area(1, 1, 262, 102), z(13), color(0x95a4ac));
        screen.rounded(area(2, 2, 260, 100), z(12), WHITE);
        // A nearest-neighbour loupe. Clamp the source at physical monitor
        // edges, leaving the missing cells empty rather than shifting center.
        let cell = z(9).max(1);
        let (a, b) = (
            x + z(52) - cell * 4 - cell / 2,
            y + z(52) - cell * 4 - cell / 2,
        );
        screen.fill(rect(a, b, cell * 9, cell * 9), SOFT);
        let left = (point.x - 4).max(monitor.left);
        let top = (point.y - 4).max(monitor.top);
        let cols = (point.x + 5).min(monitor.right) - left;
        let rows = (point.y + 5).min(monitor.bottom) - top;
        unsafe {
            SetStretchBltMode(screen.dc, COLORONCOLOR);
            StretchBlt(
                screen.dc,
                a + (left - point.x + 4) * cell,
                b + (top - point.y + 4) * cell,
                cols * cell,
                rows * cell,
                screen.dc,
                left,
                top,
                cols,
                rows,
                SRCCOPY,
            );
        }
        screen.border(rect(a, b, cell * 9, cell * 9), HAIRLINE);
        for (inset, ink) in [(1, DARK), (0, WHITE)] {
            screen.border(
                rect(
                    a + 4 * cell - inset,
                    b + 4 * cell - inset,
                    cell + 2 * inset,
                    cell + 2 * inset,
                ),
                ink,
            );
        }
        screen.rounded(area(104, 14, 24, 24), z(6), HAIRLINE);
        screen.rounded(area(105, 15, 22, 22), z(5), pixel);
        let flags = DT_SINGLELINE | DT_VCENTER;
        screen.text(&text, area(136, 10, 121, 30), z(18), true, DARK, flags);
        let [red, green, blue, _] = pixel.to_le_bytes();
        screen.text(
            &format!("RGB   {red}, {green}, {blue}"),
            area(104, 41, 149, 23),
            z(13),
            false,
            MUTED,
            flags,
        );
        screen.text(
            t("单击复制  ·  Esc 取消"),
            area(104, 67, 149, 23),
            z(12),
            false,
            TEAL,
            flags,
        );
        Some((r, text))
    }
}

impl App {
    pub unsafe fn pick_color(&mut self) {
        self.hide();
        DwmFlush();
        let Some(shot) = Shot::capture() else {
            notice(t("无法截取当前桌面。"));
            return;
        };
        let (origin, w, h) = (shot.origin, shot.original.w, shot.original.h);
        FRAME.set(Some(shot.original));
        SHOT.store(true, Ordering::Relaxed);
        place(self.overlay, origin, w, h, 0);
        SetForegroundWindow(self.overlay);
        SetFocus(self.overlay);
        SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
        InvalidateRect(self.overlay, null(), 0);
        let result = pick(self.overlay, origin, shot.monitor, shot.factor);
        SHOT.store(false, Ordering::Relaxed);
        ShowWindow(self.overlay, SW_HIDE);
        FRAME.set(None);
        match result {
            Err(()) => notice(t("无法读取屏幕颜色，请重试。")),
            Ok(Some(value)) if !copy_text(self.host, &value) => notice(t("剪贴板被占用，请重试。")),
            _ => {}
        }
    }
}

unsafe fn pick(
    overlay: HWND,
    origin: POINT,
    mut monitor: RECT,
    mut dpi: i32,
) -> Result<Option<String>, ()> {
    let mut lens = Lens::default();
    let mut pos = cursor();
    let mut choose = false;
    loop {
        let point = POINT {
            x: pos.x - origin.x,
            y: pos.y - origin.y,
        };
        if !contains(monitor, point) {
            let mon = MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as _,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut info) == 0 {
                return Err(());
            }
            monitor = info.rcMonitor;
            OffsetRect(&mut monitor, -origin.x, -origin.y);
            let (mut dx, mut dy) = (96, 96);
            GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            dpi = dx as i32;
        }
        if let Some((old, _)) = &lens.saved {
            InvalidateRect(overlay, old, 0);
        }
        let (next, value) = FRAME
            .with_borrow(|frame| lens.draw(frame.as_ref()?, point, monitor, dpi))
            .ok_or(())?;
        if choose {
            return Ok(Some(value));
        }
        InvalidateRect(overlay, &next, 0);
        UpdateWindow(overlay);

        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => return Err(()),
                0 => {
                    PostQuitMessage(msg.wParam as _);
                    return Ok(None);
                }
                _ => {}
            }
            match msg.message {
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if msg.hwnd == overlay => {
                    choose = msg.message != WM_MOUSEMOVE;
                    let next = POINT {
                        x: origin.x + msg.lParam as i16 as i32,
                        y: origin.y + (msg.lParam >> 16) as i16 as i32,
                    };
                    if next.x == pos.x && next.y == pos.y {
                        if choose {
                            return Ok(Some(value));
                        }
                        continue;
                    }
                    pos = next;
                    break;
                }
                WM_KEYDOWN if msg.wParam as u16 == VK_RETURN => return Ok(Some(value)),
                WM_KEYDOWN if msg.wParam as u16 == VK_ESCAPE => return Ok(None),
                WM_RBUTTONDOWN | WM_CLOSE | WM_DISPLAYCHANGE | HIDE => return Ok(None),
                TRAY if !matches!(msg.lParam as u32, WM_LBUTTONUP | WM_RBUTTONUP) => continue,
                QUIT | TRAY | bar::OPEN | WM_HOTKEY | RESTORE => {
                    PostMessageW(msg.hwnd, msg.message, msg.wParam, msg.lParam);
                    return Ok(None);
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_rgb_and_the_lens_never_contaminates_the_next_sample() {
        let (w, h) = (1440, 800);
        let screen = Surface::new(w, h, None).unwrap();
        let work = rect(0, 0, w, h);
        let mut lens = Lens::default();
        screen.fill(work, color(0xF0F4F7));
        screen.fill(rect(250, 200, 300, 300), color(0x138d79));
        screen.fill(rect(250, 200, 300, 28), color(0x0d6557));
        screen.fill(rect(250, 234, 300, 20), color(0x32b395));
        let original = screen.pixels(work).unwrap();
        for dpi in [96, 120, 144, 192, 288] {
            let (old, value) = lens
                .draw(&screen, POINT { x: 280, y: 230 }, work, dpi)
                .unwrap();
            assert_eq!(value, "#138D79");
            let covered = POINT {
                x: old.left + 38,
                y: 230,
            };
            let (_, value) = lens.draw(&screen, covered, work, dpi).unwrap();
            assert_eq!(value, "#138D79");
            if dpi == 144 {
                save_png(
                    "target/picker-card.png".as_ref(),
                    630,
                    270,
                    screen.pixels(rect(205, 96, 630, 270)).unwrap(),
                )
                .unwrap();
            }
            for (x, y) in [(0, 0), (0, h - 1), (w - 1, 0), (w - 1, h - 1)] {
                let (area, value) = lens.draw(&screen, POINT { x, y }, work, dpi).unwrap();
                assert_eq!(value, "#F0F4F7");
                assert!(area.left >= 0 && area.top >= 0 && area.right <= w && area.bottom <= h);
            }
            lens.restore(&screen).unwrap();
            assert!(screen.pixels(work).unwrap() == original);
            let point = POINT { x: 400, y: 230 };
            let (area, _) = lens
                .draw(&screen, point, rect(0, 0, 800, 800), dpi)
                .unwrap();
            assert!(!contains(area, point));
        }
    }
}
