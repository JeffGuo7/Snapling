//! All coordinates are relative to the unscaled virtual desktop bitmap.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Edit {
    New,
    Move,
    Resize(i32, i32),
}

pub fn hit(r: RECT, p: POINT, dpi: i32) -> Edit {
    if r.right - r.left < 2 || r.bottom - r.top < 2 {
        return Edit::New;
    }
    let gap = (5 * dpi / 96).max(3);
    let edge = |at: i32, min: i32, max: i32| {
        if (at - min).abs() <= gap && at <= (min + max) / 2 {
            -1
        } else if (at - max).abs() <= gap {
            1
        } else {
            0
        }
    };
    if p.x < r.left - gap || p.x > r.right + gap || p.y < r.top - gap || p.y > r.bottom + gap {
        return Edit::New;
    }
    match (edge(p.x, r.left, r.right), edge(p.y, r.top, r.bottom)) {
        (0, 0) => Edit::Move,
        (x, y) => Edit::Resize(x, y),
    }
}
impl Edit {
    pub fn cursor(self) -> *const u16 {
        match self {
            Self::New => IDC_CROSS,
            Self::Move => IDC_SIZEALL,
            Self::Resize(0, _) => IDC_SIZENS,
            Self::Resize(_, 0) => IDC_SIZEWE,
            Self::Resize(x, y) if x == y => IDC_SIZENWSE,
            _ => IDC_SIZENESW,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Drag {
    pub start: POINT,
    pub original: RECT,
    pub edit: Edit,
}
impl Drag {
    pub fn bounds(self, p: POINT, w: i32, h: i32) -> RECT {
        let (dx, dy) = (p.x - self.start.x, p.y - self.start.y);
        let r = self.original;
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        match self.edit {
            Edit::New => {
                let x = p.x.clamp(0, w);
                let y = p.y.clamp(0, h);
                let x0 = self.start.x.clamp(0, w);
                let y0 = self.start.y.clamp(0, h);
                rect(x.min(x0), y.min(y0), (x - x0).abs(), (y - y0).abs())
            }
            Edit::Move => rect(
                (r.left + dx).clamp(0, w - width),
                (r.top + dy).clamp(0, h - height),
                width,
                height,
            ),
            Edit::Resize(x, y) => {
                let mut out = r;
                if x < 0 {
                    out.left = (r.left + dx).clamp(0, r.right - 2);
                }
                if x > 0 {
                    out.right = (r.right + dx).clamp(r.left + 2, w);
                }
                if y < 0 {
                    out.top = (r.top + dy).clamp(0, r.bottom - 2);
                }
                if y > 0 {
                    out.bottom = (r.bottom + dy).clamp(r.top + 2, h);
                }
                out
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_grabs_preserve_the_offset_and_never_invert() {
        let r = rect(30, 40, 170, 110);
        for dpi in [96, 144, 192, 288] {
            for (x, a) in [(29, -1), (100, 0), (201, 1)] {
                for (y, b) in [(39, -1), (90, 0), (151, 1)] {
                    let start = POINT { x, y };
                    let edit = hit(r, start, dpi);
                    assert_eq!(
                        edit,
                        if (a, b) == (0, 0) {
                            Edit::Move
                        } else {
                            Edit::Resize(a, b)
                        }
                    );
                    let drag = Drag {
                        start,
                        original: r,
                        edit,
                    };
                    let same = drag.bounds(start, 300, 200);
                    assert_eq!(
                        (same.left, same.top, same.right, same.bottom),
                        (30, 40, 200, 150)
                    );
                    for end in [POINT { x: -500, y: -500 }, POINT { x: 500, y: 500 }] {
                        let dest = drag.bounds(end, 300, 200);
                        assert!(
                            dest.left >= 0
                                && dest.right <= 300
                                && dest.top >= 0
                                && dest.bottom <= 200
                        );
                        let dims = (dest.right - dest.left, dest.bottom - dest.top);
                        assert!(dims.0 >= 2 && dims.1 >= 2);
                        if edit == Edit::Move {
                            assert_eq!(dims, (170, 110));
                        }
                    }
                }
            }
        }
        assert_eq!(hit(r, POINT { x: 3, y: 3 }, 144), Edit::New);
    }
}
