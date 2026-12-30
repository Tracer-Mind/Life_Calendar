use crate::draw::*;
use crate::model::*;
use crate::Tool;
use chrono::{Datelike, NaiveDate as Date};
use std::collections::{BTreeSet, VecDeque};
use std::{io::ErrorKind, path::PathBuf};

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Tab {
    Life,
    Year,
    Month,
}
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Dialog {
    None,
    Custom,
}
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Target {
    Tab(Tab),
    Age,
    Eraser,
    ResetZoom,
    Close,
    Custom,
    Slider(usize),
    Choose,
    Wheel(usize),
    Create,
    Mosaic,
    Month(u32),
    Day(Date),
    InactiveDay(Date),
    Shift(i32),
    Now,
    Palette,
    All,
    Swatch(Color),
    Apply,
    Undo,
    Block,
}
#[derive(Copy, Clone)]
pub struct Touch {
    pub target: Target,
    pub x: f32,
    pub y: f32,
    pub last_x: f32,
    pub last_y: f32,
    pub last_time: i64,
    pub velocity: f32,
    pub moved: bool,
}
#[derive(Copy, Clone)]
pub struct Snap {
    pub col: usize,
    pub delta: f32,
    pub time: i64,
}
pub const PICK_STEP: f32 = 52.;
pub const SWATCHES: [Color; 9] = [
    VIOLET, 0xffc298f4, 0xffff8eb4, 0xffff6860, 0xffff8827, 0xffffc535, 0xff64dcb4, 0xff02aaa9,
    0xff3b7afa,
];

pub struct App {
    pub file: PathBuf,
    pub data: Option<Calendar>,
    pub undo: VecDeque<Vec<Span>>,
    pub tool: Tool,
    pub stroke: BTreeSet<usize>,
    pub today: Date,
    pub draft: Date,
    pub tab: Tab,
    pub previous: Tab,
    pub cursor: Date,
    pub dialog: Dialog,
    pub selection: Option<(Date, Date)>,
    pub waiting_end: bool,
    pub all: bool,
    pub color: Color,
    pub hsv: [f32; 3],
    pub touch: Option<Touch>,
    pub hits: Vec<(Rect, Target)>,
    pub board: Board,
    pub zoom: Zoom,
    pinch_last: Option<(f32, f32, f32)>,
    pub age_slide: Option<(i32, i64)>,
    pub dirty: bool,
    pub hover: Option<Date>,
    pub offset: f32,
    pub snap: Option<Snap>,
    pub toast: Option<(&'static str, i64)>,
    pub transition: i64,
    pub tab_time: i64,
    pub start: i64,
    pub dialog_time: i64,
    pub direction: f32,
    pub feedback: bool,
    pub failed_load: bool,
    pub system_motion: bool,
    pub h: f32,
}

impl App {
    pub fn new(file: PathBuf, today: Date, time: i64) -> Self {
        let (data, failed_load) = match Calendar::load(&file) {
            Ok(mut cal) => {
                cal.set_age(cal.target_age, today);
                (Some(cal), false)
            }
            Err(e) => (None, e.kind() != ErrorKind::NotFound),
        };
        let draft = data
            .as_ref()
            .map_or(date(1998, 6, 14).min(today), |c| c.birthday);
        Self {
            file,
            data,
            undo: VecDeque::new(),
            tool: Tool::Brush,
            stroke: BTreeSet::new(),
            today,
            draft,
            tab: Tab::Life,
            previous: Tab::Life,
            cursor: today,
            dialog: Dialog::None,
            selection: None,
            waiting_end: false,
            all: false,
            color: SWATCHES[4],
            hsv: to_hsv(SWATCHES[4]),
            touch: None,
            hits: vec![],
            board: Board::default(),
            zoom: Zoom::default(),
            pinch_last: None,
            age_slide: None,
            dirty: true,
            hover: None,
            offset: 0.,
            snap: None,
            toast: None,
            transition: time,
            tab_time: time,
            start: time,
            dialog_time: time,
            direction: 0.,
            feedback: false,
            failed_load,
            system_motion: true,
            h: 720.,
        }
    }
    pub fn onboarding(&self) -> bool {
        self.data.is_none()
    }
    pub fn motion(&self) -> bool {
        self.system_motion
    }
    pub fn can_back(&self) -> bool {
        self.zoom.factor > 1. || self.dialog != Dialog::None || self.tab != Tab::Life
    }
    pub fn update_day(&mut self, d: Date) {
        if self.today == d {
            return;
        }
        let follow = self.cursor == self.today && !self.waiting_end;
        self.today = d;
        self.dirty = true;
        if let Some(cal) = self.data.as_mut() {
            let old = cal.target_age;
            cal.set_age(old, d);
            if old != cal.target_age {
                if cal.save(&self.file).is_err() {
                    self.toast = Some(("Не удалось сохранить данные", self.transition));
                }
                self.age_slide = None;
                self.touch = None;
                self.reset_zoom();
            }
        }
        if follow {
            self.cursor = d;
            self.select_cursor();
        }
        if self.selection.is_some_and(|(a, b)| a > d || b > d) {
            self.selection = None;
            self.waiting_end = false;
        }
    }
    fn commit(&mut self, c: Calendar, t: i64) -> bool {
        if c.save(&self.file).is_err() {
            self.toast = Some(("Не удалось сохранить данные", t));
            return false;
        }
        self.data = Some(c);
        self.feedback = true;
        self.dirty = true;
        true
    }
    pub(crate) fn commit_marks(&mut self, cal: Calendar, time: i64) -> bool {
        let old = &self.data.as_ref().unwrap().marks;
        if *old == cal.marks {
            return true;
        }
        let before = old.clone();
        if !self.commit(cal, time) {
            return false;
        }
        if self.undo.len() >= 20 {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        true
    }
    pub fn wheel_value(&self, col: usize, delta: i32) -> Date {
        let mut y = self.draft.year();
        let mut m = self.draft.month();
        let mut d = self.draft.day();
        match col {
            0 => d = 1 + (d as i32 - 1 + delta).rem_euclid(days_in_month(y, m) as i32) as u32,
            1 => m = 1 + (m as i32 - 1 + delta).rem_euclid(12) as u32,
            _ => y = (y + delta).clamp(1800, self.today.year()),
        }
        date(y, m, d.min(days_in_month(y, m)))
    }
    fn wheel_step(&mut self, col: usize, delta: i32) {
        let d = self.wheel_value(col, delta);
        if self.draft != d {
            self.draft = d;
            self.feedback = true;
        }
    }
    fn slide(&mut self, direction: f32, t: i64) {
        self.transition = t;
        self.direction = direction;
        self.toast = None;
    }
    fn set_tab(&mut self, next: Tab, t: i64) {
        self.age_slide = None;
        let old = self.tab;
        if old == next {
            return;
        }
        self.previous = old;
        self.tool = Tool::Brush;
        self.tab = next;
        self.tab_time = t;
        self.slide((next as i32 - old as i32).signum() as f32, t);
        self.all = false;
        if next == Tab::Month {
            self.select_cursor();
        }
    }
    fn select_cursor(&mut self) {
        self.waiting_end = false;
        self.selection = None;
        if let Some(cal) = &self.data {
            if (cal.birthday..=self.today).contains(&self.cursor) {
                self.selection = Some((self.cursor, self.cursor));
                self.color = cal.mark(self.cursor).unwrap_or(SWATCHES[4]);
            }
        }
    }
    pub fn can_shift(&self, sign: i32) -> bool {
        let Some(cal) = &self.data else {
            return false;
        };
        let limit = if sign < 0 {
            cal.birthday
        } else {
            cal.last(self.today)
        };
        if self.tab == Tab::Year {
            self.cursor.year() != limit.year()
        } else {
            shift_month(self.cursor, 0) != shift_month(limit, 0)
        }
    }
    fn shift(&mut self, sign: i32, t: i64) {
        if self.tab == Tab::Life || !self.can_shift(sign) {
            return;
        }
        let cal = self.data.as_ref().unwrap();
        let first = shift_month(
            self.cursor,
            if self.tab == Tab::Year {
                sign * 12
            } else {
                sign
            },
        );
        let target = date(
            first.year(),
            first.month(),
            self.cursor
                .day()
                .min(days_in_month(first.year(), first.month())),
        );
        self.cursor = target.clamp(cal.birthday, cal.last(self.today));
        self.slide(sign as f32, t);
        self.selection = None;
        self.waiting_end = false;
        self.all = false;
    }
    pub fn selection_range(&self) -> Option<(Date, Date)> {
        let cal = self.data.as_ref()?;
        if self.all {
            return (cal.birthday <= self.today).then_some((cal.birthday, self.today));
        }
        self.selection.map(|(a, b)| (a.min(b), a.max(b)))
    }
    fn back(&mut self, t: i64) -> bool {
        self.cancel_touch();
        self.toast = None;
        if self.dialog != Dialog::None {
            self.dialog = Dialog::None;
        } else if self.tab == Tab::Life && self.zoom.factor > 1. {
            self.reset_zoom();
        } else if self.tab == Tab::Month && self.previous == Tab::Year {
            self.set_tab(Tab::Year, t);
        } else if self.tab != Tab::Life {
            self.set_tab(Tab::Life, t);
        } else {
            return false;
        }
        true
    }
    fn activate(&mut self, target: Target, t: i64) {
        use Target as T;
        match target {
            T::Eraser => {
                self.tool = match self.tool {
                    Tool::Brush => Tool::Eraser,
                    Tool::Eraser => Tool::Brush,
                };
                self.feedback = true;
            }
            T::ResetZoom => self.reset_zoom(),
            T::Close => {
                self.back(t);
            }
            T::Create => {
                if self.failed_load {
                    self.toast = Some(("Ошибка чтения календаря", t));
                    return;
                }
                if self.draft > self.today {
                    self.toast = Some(("Выберите дату не позже сегодняшней", t));
                    return;
                }
                if self.data.is_some() {
                    return;
                }
                let mut cal = Calendar::new(self.draft);
                cal.set_age(DEFAULT_AGE, self.today);
                if !self.commit(cal, t) {
                    return;
                }
                self.tab = Tab::Life;
                self.previous = Tab::Life;
                self.undo.clear();
                self.cursor = self.today;
                self.start = t;
                self.slide(0., t);
            }
            T::Tab(next) => self.set_tab(next, t),
            T::Shift(sign) => self.shift(sign, t),
            T::Now => {
                self.cursor = self.today;
                self.select_cursor();
                self.all = false;
                self.slide(0., t);
            }
            T::Palette => {
                if self.cursor > self.today {
                    self.cursor = self.today;
                }
                self.set_tab(Tab::Month, t);
            }
            T::Month(m) => {
                let start = date(self.cursor.year(), m, 1);
                let cal = self.data.as_ref().unwrap();
                self.cursor = if shift_month(self.today, 0) == start {
                    self.today
                } else {
                    start.max(cal.birthday)
                };
                self.set_tab(Tab::Month, t);
                if self.cursor != self.today {
                    self.selection = None;
                }
            }
            T::Day(d) => {
                self.all = false;
                if let Some((a, _)) = self.selection.filter(|_| self.waiting_end) {
                    self.selection = Some((a, d));
                    self.waiting_end = false;
                } else {
                    self.selection = Some((d, d));
                    self.waiting_end = true;
                    if let Some(color) = self.data.as_ref().unwrap().mark(d) {
                        self.color = color;
                    }
                }
                self.cursor = d;
                self.feedback = true;
            }
            T::InactiveDay(d) => {
                self.selection = None;
                self.waiting_end = false;
                self.all = false;
                self.toast = Some((
                    if d > self.today {
                        "Этот день ещё впереди"
                    } else {
                        "Это раньше даты рождения"
                    },
                    t,
                ));
            }
            T::All => {
                self.all = !self.all;
                self.waiting_end = false;
            }
            T::Swatch(color) => {
                self.color = color;
                if self.tab == Tab::Life {
                    self.tool = Tool::Brush;
                }
                self.feedback = true;
            }
            T::Custom => {
                self.hsv = to_hsv(self.color);
                self.dialog = Dialog::Custom;
                self.dialog_time = t;
            }
            T::Choose => {
                self.color = hsv(self.hsv[0], self.hsv[1], self.hsv[2]);
                if self.tab == Tab::Life {
                    self.tool = Tool::Brush;
                }
                self.dialog = Dialog::None;
            }
            T::Apply => {
                if let Some((a, b)) = self.selection_range() {
                    let mut cal = self.data.clone().unwrap();
                    cal.paint(a, b, self.color, self.today);
                    if self.commit_marks(cal, t) {
                        self.selection = None;
                        self.waiting_end = false;
                        self.all = false;
                        self.toast = Some(("Цвет сохранён", t));
                    }
                } else {
                    self.toast = Some(("Сначала выберите прожитые дни", t));
                }
            }
            T::Undo => {
                if let Some(old) = self.undo.back() {
                    let mut cal = self.data.clone().unwrap();
                    cal.marks.clone_from(old);
                    if self.commit(cal, t) {
                        self.undo.pop_back();
                        self.selection = None;
                        self.waiting_end = false;
                        self.all = false;
                        if self.tab == Tab::Month {
                            self.toast = Some(("Изменение отменено", t));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    fn hit(&self, x: f32, y: f32) -> Target {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(x, y))
            .map_or(Target::Block, |v| v.1)
    }
    pub fn overview(&self) -> Board {
        self.data.as_ref().map_or(Board::default(), |cal| {
            Board::new(rect(20., 199., 350., self.h - 311.), cal.total())
        })
    }
    pub(crate) fn reset_zoom(&mut self) {
        self.tool = Tool::Brush;
        self.stroke.clear();
        self.zoom = Zoom::default();
        self.hover = None;
        self.pinch_last = None;
    }
    fn cancel_touch(&mut self) {
        self.touch = None;
        self.stroke.clear();
        self.pinch_last = None;
        self.offset = 0.;
        self.hover = None;
    }
    pub fn pinch(&mut self, x: f32, y: f32, span: f32) {
        if span <= 0. || !span.is_finite() || !x.is_finite() || !y.is_finite() {
            // Inverse gestures can leave a tiny scale error and a toolbar
            // that reads 1.0×. Snap to the overview when fingers lift.
            if self.pinch_last.take().is_some() && self.zoom.factor < 1.05 {
                self.reset_zoom();
            }
            return;
        }
        if self.tab != Tab::Life || self.onboarding() || self.dialog != Dialog::None {
            return;
        }
        let area = self.overview().area;
        let sample = (x, y, span.max(1.));
        if let Some(old) = self.pinch_last {
            self.zoom.pinch(area, old, sample);
            if self.zoom.factor == 1. {
                self.tool = Tool::Brush;
            }
        } else {
            self.cancel_touch();
            if !area.has(x, y) {
                return;
            }
            self.age_slide = None;
        }
        self.pinch_last = Some(sample);
    }
    fn swipe_age(&mut self, dx: f32, dy: f32, time: i64) {
        if dx.abs() < 20. || dx.abs() < dy.abs() * 1.25 {
            return;
        }
        let mut cal = self.data.as_ref().unwrap().clone();
        let old = cal.target_age;
        cal.set_age(old + if dx < 0. { 10 } else { -10 }, self.today);
        if old == cal.target_age {
            return;
        }
        let cursor = self.cursor.clamp(cal.birthday, cal.last(self.today));
        if self.commit(cal, time) {
            self.age_slide = Some((old, time));
            self.cursor = cursor;
            self.reset_zoom();
        }
    }
    fn hover_at(&self, x: f32, y: f32) -> Option<Date> {
        self.board
            .index(x, y)
            .map(|i| day(self.data.as_ref().unwrap().birthday, i as i64))
    }
    pub fn event(&mut self, kind: i32, x: f32, y: f32, t: i64) -> bool {
        if kind == 4 {
            return self.back(t);
        }
        if kind == 3 {
            self.cancel_touch();
            return true;
        }
        if kind == 0 {
            let target = self.hit(x, y);
            self.toast = None;
            self.touch = Some(Touch {
                target,
                x,
                y,
                last_x: x,
                last_y: y,
                last_time: t,
                velocity: 0.,
                moved: false,
            });
            match target {
                Target::Wheel(_) => {
                    self.offset = 0.;
                    self.snap = None;
                }
                Target::Mosaic if self.zoom.factor > 1. => {
                    self.stroke.clear();
                    self.trace_stroke((x, y), (x, y));
                }
                Target::Mosaic => self.hover = self.hover_at(x, y),
                Target::Slider(i) => self.hsv[i] = ((x - 28.) / 334.).clamp(0., 1.),
                _ => {}
            }
            return true;
        }
        let Some(mut finger) = self.touch.take() else {
            return false;
        };
        let dx = x - finger.x;
        let dy = y - finger.y;
        let up = kind == 1;
        let prev = finger.moved;
        finger.moved |= dx.hypot(dy) > 7.;
        let swipe = dx.abs() > 48.
            && dx.abs() > dy.abs() * 1.35
            && self.dialog == Dialog::None
            && !self.onboarding()
            && self.tab != Tab::Life
            && (self.tab == Tab::Year || finger.y < month_top(self.h));
        match finger.target {
            Target::Age => {
                if up {
                    self.swipe_age(dx, dy, t);
                }
            }
            Target::Wheel(col) => {
                let dist = y - finger.last_y;
                if t > finger.last_time && (dist.abs() > 0.5 || t - finger.last_time > 60) {
                    finger.velocity = dist / (t - finger.last_time) as f32;
                    finger.last_time = t;
                }
                finger.last_y = y;
                self.offset += dist;
                let steps = (-self.offset / PICK_STEP).round() as i32;
                if steps != 0 {
                    self.wheel_step(col, steps);
                    self.offset += steps as f32 * PICK_STEP;
                }
                if up {
                    let tap = (finger.y - wheel_center(self.h)) / PICK_STEP;
                    let extra = if !finger.moved {
                        tap.round() as i32
                    } else if t - finger.last_time < 85 {
                        (-finger.velocity * 1.5).round().clamp(-9., 9.) as i32
                    } else {
                        0
                    };
                    if extra != 0 {
                        self.wheel_step(col, extra);
                    }
                    self.snap = Some(Snap {
                        col,
                        delta: self.offset + extra.clamp(-2, 2) as f32 * PICK_STEP,
                        time: t,
                    });
                    self.offset = 0.;
                }
            }
            Target::Mosaic if self.zoom.factor > 1. => {
                self.trace_stroke((finger.last_x, finger.last_y), (x, y));
                finger.last_x = x;
                finger.last_y = y;
                if up {
                    self.finish_stroke(t);
                }
            }
            Target::Mosaic => {
                self.hover = self.hover_at(x, y);
                if up {
                    if let Some(d) = self.hover.take() {
                        self.cursor = d;
                        self.set_tab(Tab::Month, t);
                    }
                }
            }
            Target::Slider(i) => self.hsv[i] = ((x - 28.) / 334.).clamp(0., 1.),
            Target::Day(anchor) if finger.moved => {
                if let Target::Day(end) = self.hit(x, y) {
                    self.all = false;
                    self.selection = Some((anchor, end));
                    self.waiting_end = false;
                    self.cursor = end;
                }
            }
            Target::Block if self.dialog != Dialog::None && up && dy > 65. => {
                self.dialog = Dialog::None;
            }
            _ if swipe && up => self.shift(if dx < 0. { 1 } else { -1 }, t),
            _ if up && !prev && !finger.moved && self.hit(x, y) == finger.target => {
                self.activate(finger.target, t)
            }
            _ => {}
        }
        if !up {
            self.touch = Some(finger);
        }
        true
    }
}
pub fn month_top(h: f32) -> f32 {
    h - (h * 0.378).clamp(243., 302.)
}
pub fn wheel_center(h: f32) -> f32 {
    h - 167. - (h - 680.) * 0.1
}
