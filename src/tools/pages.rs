//! Stable pages for the manager. Spread the remainder over the first pages so
//! seven results with six available slots become 4 + 3, never 6 + 1.
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pages {
    count: usize,
    pages: usize,
    small: usize,
    large_count: usize,
}

impl Pages {
    pub fn new(count: usize, capacity: usize) -> Self {
        let pages = count.div_ceil(capacity.max(1)).max(1);
        Self {
            count,
            pages,
            small: count / pages,
            large_count: count % pages,
        }
    }
    pub fn total(self) -> usize {
        self.pages
    }
    pub fn rows(self) -> usize {
        self.small + usize::from(self.large_count > 0)
    }
    pub fn page_of(self, index: usize) -> usize {
        let index = index.min(self.count.saturating_sub(1));
        let boundary = self.large_count * (self.small + 1);
        if index < boundary {
            index / (self.small + 1)
        } else {
            self.large_count + (index - boundary) / self.small.max(1)
        }
    }
    pub fn range(self, page: usize) -> Range<usize> {
        let page = page.min(self.pages - 1);
        let start = page * self.small + page.min(self.large_count);
        start..start + self.small + usize::from(page < self.large_count)
    }
    pub fn jump(self, index: usize, forward: bool) -> usize {
        if self.count == 0 {
            return 0;
        }
        let index = index.min(self.count - 1);
        let current = self.page_of(index);
        let next = self.range(if forward {
            current + 1
        } else {
            current.saturating_sub(1)
        });
        (next.start + index - self.range(current).start).min(next.end - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_cover_all_items_once_and_retain_keyboard_row() {
        for count in 0..=300 {
            for capacity in 0..=10 {
                let p = Pages::new(count, capacity);
                assert!(p.rows() <= capacity.max(1));
                let mut cursor = 0;
                for page in 0..p.total() {
                    let range = p.range(page);
                    assert_eq!(cursor, range.start);
                    assert!(p.rows() - range.len() <= 1);
                    for i in range {
                        assert_eq!(p.page_of(i), page);
                        assert_eq!(p.page_of(p.jump(i, false)), page.saturating_sub(1));
                        assert_eq!(p.page_of(p.jump(i, true)), (page + 1).min(p.total() - 1));
                        cursor += 1;
                    }
                }
                assert_eq!(cursor, count);
            }
        }
        let list = Pages::new(13, 6);
        assert_eq!(
            [list.range(0), list.range(1), list.range(2)],
            [0..5, 5..9, 9..13]
        );
        assert_eq!(list.jump(4, true), 8);
        assert_eq!(list.jump(12, true), 12);
    }
}
