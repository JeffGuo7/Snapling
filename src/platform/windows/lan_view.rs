//! Scale logical coordinates once for drawing and hit testing.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const WIDTH: i32 = 424;
pub(super) const COMPACT: i32 = 304;
pub(super) const HEIGHT: i32 = 456;
pub(super) const ROWS: usize = 3;
const BLUE: u32 = color(0x385add);
const PALE: u32 = color(0xecf1ff);
const GREY: u32 = color(0xf4f6fa);
const RED: u32 = color(0xb13549);

fn size(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{:.1} MiB", n as f64 / 1048576.)
    }
}
fn time_left(end: u64, now: u64) -> String {
    let secs = end.saturating_sub(now).div_ceil(1000).min(1800);
    format!("{:02}:{:02}", secs / 60, secs % 60)
}
type Box4 = [i32; 4];

impl Panel {
    pub(super) fn z(&self, n: i32) -> i32 {
        (n * self.dpi + 48) / 96
    }
    fn area(&self, [x, y, w, h]: Box4) -> RECT {
        rect(self.z(x), self.z(y), self.z(w), self.z(h))
    }
    fn label(&self, s: &Surface, t: &str, b: Box4, px: i32, ink: u32, bold: bool) {
        s.text(
            t,
            self.area(b),
            self.z(px),
            bold,
            ink,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }
    fn card(&self, s: &Surface, b: Box4, ink: u32) {
        s.rounded(self.area(b), self.z(9), ink);
    }
    fn line(&self, s: &Surface, points: &[(i32, i32)], ink: u32) {
        let scaled: Vec<_> = points
            .iter()
            .map(|(x, y)| (self.z(*x), self.z(*y)))
            .collect();
        s.stroke(&scaled, self.z(2).max(1), ink);
    }
    fn button(&mut self, s: &Surface, k: Hit, b: Box4, title: &str) {
        let r = self.area(b);
        let hot = self.hover == Some(k) || self.focus == Some(k);
        let (bg, fg) = match k {
            Hit::Start | Hit::Choose => (if hot { color(0x2946bb) } else { BLUE }, WHITE),
            Hit::Stop | Hit::Remove(_) | Hit::Cancel => {
                (if hot { color(0xffeff1) } else { GREY }, RED)
            }
            Hit::Minimize | Hit::Exit => (if hot { GREY } else { WHITE }, DARK),
            _ => (if hot { color(0xdce6ff) } else { PALE }, BLUE),
        };
        if self.focus == Some(k) {
            let d = self.z(2);
            let outer = RECT {
                left: r.left - d,
                top: r.top - d,
                right: r.right + d,
                bottom: r.bottom + d,
            };
            s.rounded(outer, self.z(10), color(0x92afff))
        }
        s.rounded(r, self.z(8), bg);
        s.label(
            title,
            r,
            self.z(if k == Hit::Start { 15 } else { 13 }),
            fg,
            true,
        );
        self.zones.push((r, k));
    }
    fn heading(&mut self, s: &Surface) {
        s.icon(111, self.z(20), self.z(14), self.z(29));
        self.label(s, t("局域网传文件"), [59, 10, 155, 36], 17, DARK, true);
        self.button(s, Hit::Minimize, [335, 12, 31, 31], "");
        self.button(s, Hit::Exit, [371, 12, 32, 31], "");
        self.line(s, &[(345, 28), (357, 28)], MUTED);
        self.line(s, &[(382, 23), (392, 33)], MUTED);
        self.line(s, &[(382, 33), (392, 23)], MUTED);
        s.fill(rect(self.z(20), self.z(55), self.z(384), 1), HAIRLINE);
    }
    fn compact(&mut self, s: &Surface) {
        // Laptop, phone and bidirectional arrows, all vector drawn.
        self.card(s, [20, 72, 384, 82], color(0xf1f5ff));
        s.rounded(self.area([35, 94, 51, 34]), self.z(5), BLUE);
        s.rounded(self.area([38, 97, 45, 28]), self.z(3), WHITE);
        s.rounded(self.area([31, 129, 59, 4]), self.z(2), BLUE);
        s.rounded(self.area([75, 102, 23, 36]), self.z(5), color(0x16988e));
        s.rounded(self.area([78, 105, 17, 28]), self.z(3), WHITE);
        self.line(s, &[(47, 107), (65, 107), (61, 103)], BLUE);
        self.line(s, &[(65, 115), (47, 115), (51, 119)], BLUE);
        self.label(
            s,
            t("手机、电脑，轻松互传"),
            [116, 82, 274, 31],
            16,
            DARK,
            true,
        );
        self.label(
            s,
            t("连上同一个 Wi-Fi，扫码或打开链接"),
            [116, 112, 276, 27],
            13,
            MUTED,
            false,
        );
        let title = if self.dead {
            t("服务未启动，请检查安装文件").into()
        } else if !self.state.is_object() {
            t("正在获取本机网络…").into()
        } else {
            self.interfaces()
                .iter()
                .find(|n| n["ip"] == self.ip)
                .map(network_name)
                .unwrap_or_else(|| t("暂无局域网，点击刷新网络").into())
        };
        let b = [20, 169, 384, 40];
        self.card(
            s,
            b,
            if self.hover == Some(Hit::Network) || self.focus == Some(Hit::Network) {
                PALE
            } else {
                GREY
            },
        );
        self.label(s, &title, [34, 169, 327, 40], 14, DARK, false);
        if !self.dead {
            self.line(s, &[(377, 187), (382, 192), (387, 187)], MUTED);
            self.zones.push((self.area(b), Hit::Network));
        }
        let b = [20, 221, 384, 43];
        if self.waiting || self.ip.is_empty() || self.dead {
            self.card(s, b, GREY);
            s.label(
                if self.waiting {
                    t("正在开启…")
                } else {
                    t("开始共享")
                },
                self.area(b),
                self.z(15),
                MUTED,
                true,
            );
        } else {
            self.button(s, Hit::Start, b, t("开始共享"))
        }
    }

    fn qr(&self, s: &Surface) {
        let Some(rows) = self.state["qr"].as_array() else {
            return;
        };
        let n = rows.len() as i32;
        if !(21..=177).contains(&n) {
            return;
        }
        // Integer module size and four white modules around the symbol.
        let side = (self.z(152) / (n + 8)).max(1);
        let x = self.z(94) - side * n / 2;
        let y = self.z(138) - side * n / 2;
        for (i, line) in rows.iter().enumerate() {
            let Some(bits) = line.as_str().filter(|b| b.len() == n as usize) else {
                continue;
            };
            let mut run = None;
            for (j, b) in bits.bytes().chain(std::iter::once(b'0')).enumerate() {
                if b == b'1' {
                    run.get_or_insert(j as i32);
                } else if let Some(first) = run.take() {
                    s.fill(
                        rect(
                            x + first * side,
                            y + i as i32 * side,
                            (j as i32 - first) * side,
                            side,
                        ),
                        color(0x102039),
                    )
                }
            }
        }
    }
    fn sharing(&mut self, s: &Surface) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let clock = time_left(self.state["expiresAt"].as_u64().unwrap_or_default(), now);
        self.card(s, [211, 15, 108, 26], MINT);
        s.label(
            &format!("{}  {clock}", t("共享中")),
            self.area([211, 15, 108, 26]),
            self.z(12),
            TEAL,
            true,
        );
        self.qr(s);
        self.label(s, t("扫码连接"), [184, 76, 212, 29], 17, DARK, true);
        self.label(
            s,
            t("请在同一局域网内打开"),
            [184, 105, 218, 24],
            13,
            MUTED,
            false,
        );
        self.label(s, &self.ip, [184, 127, 218, 22], 13, MUTED, false);
        self.button(s, Hit::Copy, [184, 160, 105, 35], t("复制链接"));
        self.button(s, Hit::Stop, [298, 160, 105, 35], t("结束共享"));
        let used = size(self.state["used"].as_u64().unwrap_or_default());
        let count = self.files().len();
        self.label(
            s,
            &format!("{}  {count}", t("共享文件")),
            [21, 218, 102, 30],
            15,
            DARK,
            true,
        );
        self.label(
            s,
            &format!("{used} / 1 GiB"),
            [126, 218, 154, 30],
            12,
            MUTED,
            false,
        );
        if self.sending {
            self.button(s, Hit::Cancel, [293, 215, 110, 35], t("取消传输"))
        } else {
            self.button(s, Hit::Choose, [293, 215, 110, 35], t("＋ 选择文件"))
        }
        if count == 0 {
            self.card(s, [20, 263, 384, 146], GREY);
            self.line(s, &[(212, 285), (212, 310)], BLUE);
            self.line(s, &[(203, 294), (212, 285), (221, 294)], BLUE);
            self.line(s, &[(196, 305), (196, 316), (228, 316), (228, 305)], BLUE);
            s.label(
                t("拖入文件，或点击选择文件"),
                self.area([26, 328, 372, 26]),
                self.z(14),
                DARK,
                true,
            );
            s.label(
                t("单个文件最大 512 MiB"),
                self.area([26, 355, 372, 22]),
                self.z(12),
                MUTED,
                false,
            );
            if !self.sending {
                self.zones
                    .push((self.area([20, 263, 384, 146]), Hit::Choose))
            }
        } else {
            for row in 0..ROWS.min(count - self.offset) {
                let index = count - 1 - row - self.offset;
                let file = &self.files()[index];
                let y = 260 + row as i32 * 50;
                s.fill(rect(self.z(20), self.z(y), self.z(383), 1), HAIRLINE);
                let mine = file["mine"] == true;
                let col = if mine { BLUE } else { TEAL };
                self.card(s, [20, y + 9, 31, 31], if mine { PALE } else { MINT });
                let a = if mine { 1 } else { -1 };
                self.line(s, &[(35, y + 25 + a * 7), (35, y + 25 - a * 7)], col);
                self.line(
                    s,
                    &[(29, y + 25 - a), (35, y + 25 - a * 7), (41, y + 25 - a)],
                    col,
                );
                let meta = format!(
                    "{}  ·  {}",
                    if mine {
                        t("本机发送")
                    } else {
                        t("收到文件")
                    },
                    size(file["size"].as_u64().unwrap_or_default())
                );
                self.label(
                    s,
                    file["name"].as_str().unwrap_or_default(),
                    [61, y + 3, if mine { 268 } else { 212 }, 24],
                    13,
                    DARK,
                    true,
                );
                self.label(s, &meta, [61, y + 25, 210, 20], 12, MUTED, false);
                if !mine && !self.sending {
                    self.button(s, Hit::Save(index), [279, y + 10, 58, 30], t("另存为"))
                }
                self.button(s, Hit::Remove(index), [340, y + 10, 62, 30], t("移除"));
            }
            if count > ROWS {
                let len = self.z(150);
                let height = (len * ROWS as i32 / count as i32).max(self.z(12));
                let top = self.z(260) + (len - height) * self.offset as i32 / (count - ROWS) as i32;
                s.rounded(
                    rect(self.z(405), top, self.z(3), height),
                    self.z(1),
                    color(0xc6d2e5),
                );
            }
        }
    }
    pub(super) fn paint(&mut self) -> Option<Surface> {
        self.zones.clear();
        let height = if self.active() { HEIGHT } else { COMPACT };
        let s = Surface::frame(self.z(WIDTH), self.z(height))?;
        s.fill(rect(0, 0, s.w, s.h), WHITE);
        s.border(rect(0, 0, s.w, s.h), HAIRLINE);
        self.heading(&s);
        if self.active() {
            self.sharing(&s)
        } else {
            self.compact(&s)
        }
        let (mut text, mut ink) = if self.active() {
            (
                t("请及时另存收到的文件，结束共享会清除临时文件。").to_string(),
                MUTED,
            )
        } else {
            (
                t("仅在可信网络使用  ·  HTTP 明文  ·  30 分钟后结束").to_string(),
                MUTED,
            )
        };
        if let Some((msg, bad, _)) = &self.status {
            text = msg.clone();
            ink = if *bad { RED } else { TEAL }
        }
        if let Some((name, percent)) = &self.progress {
            text = format!("{percent}%   {name}");
            ink = BLUE;
        }
        s.label(
            &text,
            self.area([9, height - 35, WIDTH - 18, 28]),
            self.z(12),
            ink,
            false,
        );
        Some(s)
    }
}

#[test]
fn readable_size_and_countdown() {
    assert_eq!(size(0), "0 B");
    assert_eq!(size(1048576), "1.0 MiB");
    assert_eq!(time_left(5000, 3000), "00:02");
    assert_eq!(time_left(1, 100), "00:00");
    assert_eq!(time_left(1800000, 0), "30:00");
}
