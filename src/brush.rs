use crate::app::App;
use crate::draw::{Board, Color, Rect};
use crate::model::{day, Calendar};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tool {
    #[default]
    Brush,
    Eraser,
}

// Split a pointer segment at every visible grid line. Sampling each open
// interval avoids skipping cells on fast strokes and does not paint a whole
// calendar interval when the finger crosses a row boundary.
fn trace(board: Board, clip: Rect, a: (f32, f32), b: (f32, f32), mut visit: impl FnMut(usize)) {
    if board.step <= 0. {
        return;
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut sample = |t: f32| {
        let (x, y) = (a.0 + t * dx, a.1 + t * dy);
        if clip.has(x, y) {
            if let Some(i) = board.index(x, y) {
                visit(i);
            }
        }
    };
    sample(0.);
    if dx == 0. && dy == 0. {
        return;
    }
    let mut cuts = vec![0., 1.];
    for (start, delta, origin, edge, size) in [
        (a.0, dx, board.area.x, clip.x, clip.w),
        (a.1, dy, board.area.y, clip.y, clip.h),
    ] {
        if delta == 0. {
            continue;
        }
        let lo = start.min(start + delta).max(edge);
        let hi = start.max(start + delta).min(edge + size);
        if hi < lo {
            return;
        }
        let mut split = |at: f32| {
            let t = (at - start) / delta;
            if t > 0. && t < 1. {
                cuts.push(t);
            }
        };
        split(edge);
        split(edge + size);
        let first = ((lo - origin) / board.step).ceil() as i32;
        let last = ((hi - origin) / board.step).floor() as i32;
        for line in first..=last {
            split(origin + line as f32 * board.step);
        }
    }
    cuts.sort_unstable_by(f32::total_cmp);
    for pair in cuts.windows(2) {
        if pair[1] - pair[0] > 0.000001 {
            sample((pair[0] + pair[1]) * 0.5);
        }
    }
    sample(1.);
}

impl App {
    pub(crate) fn trace_stroke(&mut self, a: (f32, f32), b: (f32, f32)) {
        let Some(cal) = self.data.as_ref() else {
            return;
        };
        if self.today < cal.birthday {
            return;
        }
        let limit = cal.lived(self.today) as usize;
        let viewport = self.overview().area;
        trace(self.board, viewport, a, b, |i| {
            if i <= limit {
                self.stroke.insert(i);
            }
        });
    }
    pub(crate) fn stroke_color(&self, cal: &Calendar, i: usize) -> Color {
        if self.tool == Tool::Eraser {
            cal.base_color(day(cal.birthday, i as i64), self.today)
        } else {
            self.color
        }
    }
    pub(crate) fn finish_stroke(&mut self, time: i64) {
        if self.stroke.is_empty() {
            return;
        }
        let visited = std::mem::take(&mut self.stroke);
        let mut cal = self.data.as_ref().unwrap().clone();
        let color = (self.tool == Tool::Brush).then_some(self.color);
        for (start, end) in runs(visited) {
            let a = day(cal.birthday, start as i64);
            let b = day(cal.birthday, end as i64);
            cal.set_mark(a, b, color, self.today);
        }
        self.commit_marks(cal, time);
    }
}

fn runs(visited: BTreeSet<usize>) -> impl Iterator<Item = (usize, usize)> {
    let mut cells = visited.into_iter().peekable();
    std::iter::from_fn(move || {
        let start = cells.next()?;
        let mut end = start;
        while cells.next_if_eq(&(end + 1)).is_some() {
            end += 1;
        }
        Some((start, end))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect;
    #[test]
    fn fast_diagonal_and_clipping() {
        let board = Board::new(rect(0., 0., 100., 100.), 100);
        let clip = rect(10., 10., 65., 65.);
        let mut seen = BTreeSet::new();
        trace(board, clip, (0., 0.), (95., 95.), |i| {
            seen.insert(i);
        });
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            vec![11, 22, 33, 44, 55, 66, 77]
        );
        let mut seen = BTreeSet::new();
        trace(board, clip, (88., 35.), (5., 35.), |i| {
            seen.insert(i);
        });
        assert_eq!(runs(seen).collect::<Vec<_>>(), vec![(31, 37)]);
    }
}
