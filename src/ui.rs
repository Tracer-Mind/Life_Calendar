use crate::Tool;
use crate::{app::*, draw::*, model::*, sunset::sunset};
use chrono::Datelike;
use Target as T;

struct Scene<'a> {
    app: &'a App,
    d: Draw,
    hits: Vec<(Rect, Target)>,
    board: Board,
    h: f32,
    t: i64,
    phase: f32,
    animating: bool,
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

impl App {
    pub fn frame(&mut self, height: f32, now: i64, system_motion: bool) -> Vec<u8> {
        if self.h != height {
            self.reset_zoom();
        }
        self.h = height;
        self.system_motion = system_motion;
        let mut s = Scene {
            app: self,
            d: Draw::default(),
            hits: vec![],
            board: Board::default(),
            h: height,
            t: now,
            phase: if self.motion() {
                (now - self.start) as f32 * 0.001
            } else {
                0.
            },
            animating: false,
        };
        s.d.bytes.push(0);
        if self.onboarding() {
            s.welcome();
        } else {
            let cal = self.data.as_ref().unwrap();
            s.header(cal);
            let k = s.progress(self.transition, 265.);
            s.d.layer(
                (1. - k) * self.direction * 40.,
                (1. - k) * 11.,
                0.3 + 0.7 * k,
            );
            match self.tab {
                Tab::Life => s.life(cal),
                Tab::Year => s.year(cal),
                Tab::Month => s.month(cal, k),
            }
            s.d.restore();
            if self.dialog != Dialog::None {
                s.dialog();
            }
        }
        if let Some((msg, start)) = self.toast {
            let elapsed = (now - start) as f32;
            if elapsed < 1700. {
                let k = if self.motion() {
                    ease(elapsed / 165.).min(ease((1700. - elapsed) / 240.))
                } else {
                    1.
                };
                let width = (msg.chars().count() as f32 * 8.5 + 44.).clamp(155., 352.);
                let y = if self.tab == Tab::Month && !self.onboarding() {
                    month_top(height) - 29.
                } else {
                    height - 99.
                };
                s.d.layer(0., (1. - k) * 8., k);
                s.d.fill(
                    rect(195. - width / 2., y - 18., width, 36.),
                    18.,
                    0xf5381544,
                );
                s.d.text(195., y, 15., 5, WHITE, CENTER, width - 15., msg);
                s.d.restore();
                s.animating = true;
            }
        }
        let marker_visible = self.data.as_ref().is_some_and(|cal| {
            if self.tab != Tab::Life || self.today < cal.birthday || self.today >= cal.end() {
                return false;
            }
            let (x, y) = s.board.center(cal.lived(self.today) as usize);
            self.overview().area.grow(s.board.step).has(x, y)
        });
        let ambient =
            self.motion() && self.dialog == Dialog::None && (self.onboarding() || marker_visible);
        s.d.bytes[0] = (s.animating as u8)
            | ((self.can_back() as u8) << 1)
            | ((self.feedback as u8) << 2)
            | ((ambient as u8) << 3);
        let Scene { d, board, hits, .. } = s;
        self.feedback = false;
        self.board = board;
        if self.board.len > 0 {
            self.dirty = false;
        }
        self.hits = hits;
        d.bytes
    }
}

impl Scene<'_> {
    fn progress(&mut self, start: i64, duration: f32) -> f32 {
        if !self.app.motion() {
            return 1.;
        }
        let k = (self.t - start) as f32 / duration;
        if k < 1. {
            self.animating = true;
        }
        ease(k)
    }
    fn hit(&mut self, a: Rect, t: Target) {
        self.hits.push((a, t));
    }
    fn pressed(&self, t: Target) -> bool {
        self.app.touch.is_some_and(|p| !p.moved && p.target == t)
    }
    fn button(&mut self, label: &str, target: Target) {
        let bg = target == T::Palette;
        let r = rect(15., self.h - 66., 360., 53.);
        self.hit(r.grow(3.), target);
        let a = if self.pressed(target) {
            r.grow(-1.8)
        } else {
            r
        };
        let (fill, fg) = if bg {
            (0xffdec8fa, 0xff43125e)
        } else {
            (PURPLE, WHITE)
        };
        self.d.fill(a, 20., fill);
        let y = a.mid();
        let mut x = 195.;
        if bg {
            self.d.palette(121., y);
            x += 17.;
        } else if target == T::Create {
            x -= 14.;
            self.d
                .line(&[(302., y), (316., y), (309., y - 7.)], 2.4, WHITE);
            self.d.line(&[(316., y), (309., y + 7.)], 2.4, WHITE);
        }
        self.d.text(
            x,
            y,
            20.,
            7,
            fg,
            CENTER,
            if bg { 200. } else { 235. },
            label,
        );
    }
    fn welcome(&mut self) {
        let mid = wheel_center(self.h);
        let title = mid - 184. + (680. - self.h).max(0.) * 0.20;
        let app = self.app;
        let enter = self.progress(app.transition, 420.);
        self.d.layer(0., (1. - enter) * 12., 0.3 + enter * 0.7);
        sunset(&mut self.d, title - 43., self.phase);
        self.d.text(31., title, 53., 8, INK, LEFT, 332., "Когда вы");
        self.d
            .text(31., title + 51., 53., 8, INK, LEFT, 332., "родились?");
        self.d.restore();
        let bar = rect(20., mid - 26.5, 350., 53.);
        self.d.fill(bar, 18., 0xffe8d1fb);
        self.d.clip(rect(0., mid - 80., 390., 160.));
        for (i, (x, w)) in [(71., 100.), (187., 132.), (311., 109.)]
            .into_iter()
            .enumerate()
        {
            let target = T::Wheel(i);
            self.hit(rect(x - w / 2. - 4., mid - 80., w + 8., 160.), target);
            let delta = if app.touch.is_some_and(|p| p.target == target) {
                app.offset
            } else if let Some(s) = app.snap.filter(|v| v.col == i) {
                s.delta * (1. - self.progress(s.time, 230.))
            } else {
                0.
            };
            for j in -4i32..=4 {
                let dy = j as f32 * PICK_STEP + delta;
                if dy.abs() > 79. {
                    continue;
                }
                let date = app.wheel_value(i, j);
                if i == 2 && j != date.year() - app.draft.year() {
                    continue;
                }
                let s = match i {
                    0 => date.day().to_string(),
                    1 => MONTH_GEN[date.month0() as usize].to_owned(),
                    _ => date.year().to_string(),
                };
                let k = (dy.abs() / PICK_STEP).min(1.);
                let opacity = ((80. - dy.abs()) / 26.).clamp(0., 1.);
                self.d.text(
                    x,
                    mid + dy,
                    29. - k * 9.,
                    if k < 0.51 { 7 } else { 4 },
                    alpha(mix(INK, 0xffa697a3, k), opacity),
                    CENTER,
                    w + 2.,
                    &s,
                );
            }
        }
        self.d.restore();
        if app.draft > app.today {
            self.d.text(
                195.,
                mid + 87.,
                13.,
                5,
                0xffb5325d,
                CENTER,
                350.,
                "Дата рождения не может быть в будущем",
            );
        }
        self.button("Создать календарь", T::Create);
    }
    fn header(&mut self, cal: &Calendar) {
        let app = self.app;
        let life = app.tab == Tab::Life;
        self.d
            .text(195., 28., 28., 8, INK, CENTER, 325., "Календарь жизни");
        let top = if life { 146. } else { 62. };
        if life {
            let k = self.progress(app.start, 760.);
            let lived = cal.lived(app.today);
            let left = cal.left(app.today);
            self.d.text(
                18.,
                86.,
                54.,
                8,
                INK,
                LEFT,
                192.,
                &count((lived as f32 * k).round() as i64),
            );
            self.d
                .text(21., 121., 15., 5, MUTED, LEFT, 186., "Дней прожито");
            self.d.fill(rect(219., 65., 1.2, 53.), 0.5, 0xffdfd3e1);
            self.d.text(
                246.,
                84.,
                32.,
                7,
                INK,
                LEFT,
                132.,
                &count((left as f32 * k).round() as i64),
            );
            self.hit(rect(224., 57., 154., 83.), T::Age);
            let shift = app.age_slide.map_or(0., |(old, t)| {
                let dir = (cal.target_age - old).signum() as f32;
                dir * (1. - self.progress(t, 200.))
            });
            self.d.text(
                247. + shift * 8.,
                116.,
                15.,
                5,
                MUTED,
                LEFT,
                128.,
                &format!("До {} лет", cal.target_age),
            );
            if app.zoom.factor > 1. {
                self.hit(rect(327., 6., 60., 44.), T::ResetZoom);
                self.d.fill(rect(328., 14., 52., 28.), 14., PALE);
                let factor = if app.zoom.factor < 10. {
                    format!("{:.1}×", app.zoom.factor).replace('.', ",")
                } else {
                    format!("{:.0}×", app.zoom.factor)
                };
                self.d.text(347., 28., 12., 6, PURPLE, CENTER, 27., &factor);
                self.d.line(&[(364., 25.), (370., 31.)], 1.6, PURPLE);
                self.d.line(&[(370., 25.), (364., 31.)], 1.6, PURPLE);
            }
        }
        let a = rect(15., top, 360., 39.);
        self.d.fill(a, 17., 0xfff6eff6);
        self.d.stroke(a, 17., 1., 0xffe1d1e7);
        let selected = app.tab as i32;
        let previous = app.previous as i32;
        let k = self.progress(app.tab_time, 235.);
        let active = selected as f32 + (previous - selected) as f32 * (1. - k);
        for i in 1..=2 {
            if i - 1 != selected && i != selected {
                self.d.fill(
                    rect(15. + 120. * i as f32, top + 2., 1., 35.),
                    0.,
                    0xffddcee1,
                );
            }
        }
        self.d.fill(
            rect(17. + 120. * active, top + 2., 116., 35.),
            15.,
            0xffd7b8fa,
        );
        for (tab, label) in [
            (Tab::Life, "Вся жизнь"),
            (Tab::Year, "Год"),
            (Tab::Month, "Месяц"),
        ] {
            let x = 75. + 120. * tab as i32 as f32;
            self.hit(rect(x - 60., top - 3., 120., 45.), T::Tab(tab));
            self.d.text(
                x,
                top + 19.5,
                16.,
                if app.tab == tab { 7 } else { 5 },
                INK,
                CENTER,
                112.,
                label,
            );
        }
    }
    fn swatches(&mut self, y: f32, selected: bool) {
        let app = self.app;
        for (i, &c) in SWATCHES.iter().enumerate() {
            let x = 30. + 36.65 * i as f32;
            self.hit(rect(x - 18.3, y - 22., 36.6, 44.), T::Swatch(c));
            self.d.circle(
                x,
                y,
                if self.pressed(T::Swatch(c)) {
                    14.
                } else {
                    16.4
                },
                c,
            );
            if selected && app.color == c {
                self.d.check(x, y, contrast(c));
            }
        }
        let x = 360.;
        self.d.circle(x, y, 16.5, PALE);
        self.d.palette(x, y);
        if selected && !SWATCHES.contains(&app.color) {
            self.d.circle(x, y, 13., app.color);
            self.d.check(x, y, contrast(app.color));
        }
        self.hit(rect(342., y - 23., 40., 46.), T::Custom);
    }
    fn brush_tools(&mut self) {
        let app = self.app;
        let h = self.h;
        self.swatches(h - 88., app.tool == Tool::Brush);
        let y = h - 37.;
        let erase = app.tool == Tool::Eraser;
        let eraser = rect(15., y - 24., 175., 48.);
        self.hit(eraser, T::Eraser);
        self.d.fill(eraser, 18., if erase { PURPLE } else { PALE });
        let c = if erase { WHITE } else { 0xff592e80 };
        self.d.line(
            &[
                (54., y + 1.),
                (65., y - 10.),
                (67., y - 10.),
                (76., y - 1.),
                (76., y + 1.),
                (68., y + 9.),
                (61., y + 9.),
                (54., y + 2.),
                (54., y + 1.),
            ],
            2.,
            c,
        );
        self.d.line(&[(59., y - 4.), (70., y + 7.)], 2., c);
        self.d.line(&[(66., y + 9.), (77., y + 9.)], 2., c);
        self.d.text(87., y, 16., 6, c, LEFT, 94., "Ластик");

        let undo = rect(200., y - 24., 175., 48.);
        let enabled = !app.undo.is_empty();
        if enabled {
            self.hit(undo, T::Undo);
        }
        let c = if enabled { 0xff592e80 } else { 0xff9885ac };
        self.d.fill(
            undo,
            18.,
            if self.pressed(T::Undo) {
                0xffdcc2fb
            } else {
                PALE
            },
        );
        self.d
            .line(&[(238., y - 10.), (232., y - 4.), (238., y + 2.)], 2.4, c);
        self.d.line(
            &[
                (233., y - 4.),
                (246., y - 4.),
                (250., y - 3.),
                (253., y),
                (253., y + 4.),
                (250., y + 8.),
                (246., y + 9.),
                (240., y + 9.),
            ],
            2.4,
            c,
        );
        self.d.text(263., y, 16., 6, c, LEFT, 102., "Отменить");
    }
    fn life(&mut self, cal: &Calendar) {
        let h = self.h;
        let app = self.app;
        let base = app.overview();
        let board = base.magnified(app.zoom);
        self.board = board;
        self.hit(base.area, T::Mosaic);
        let zoomed = app.zoom.factor > 1.;
        self.d.clip(if zoomed {
            base.area
        } else {
            base.area.grow(6.)
        });
        self.d
            .board(board, cal, app.today, app.dirty, app.zoom.factor);
        for &i in &app.stroke {
            let (x, y) = board.center(i);
            let r = board.step * 0.41;
            self.d.fill(
                rect(x - r, y - r, 2. * r, 2. * r),
                0.,
                app.stroke_color(cal, i),
            );
        }
        if (cal.birthday..cal.end()).contains(&app.today) {
            let (x, y) = board.center(cal.lived(app.today) as usize);
            let r = (board.step * 0.44).max(3.8);
            let pulse = (self.phase * 3.).sin() * 0.5 + 0.5;
            self.d.circle(
                x,
                y,
                r + 1.2 + pulse * 3.,
                alpha(TODAY, 0.23 - 0.13 * pulse),
            );
            self.d.fill(
                rect(x - r - 0.8, y - r - 0.8, 2. * r + 1.6, 2. * r + 1.6),
                2.,
                WHITE,
            );
            self.d.fill(rect(x - r, y - r, 2. * r, 2. * r), 1.4, TODAY);
            let mark = if app.stroke.contains(&(cal.lived(app.today) as usize)) {
                (app.tool == Tool::Brush).then_some(app.color)
            } else {
                cal.mark(app.today)
            };
            if let Some(mark) = mark {
                let s = r * 0.75;
                self.d.fill(rect(x - s, y - s, 2. * s, 2. * s), 1.4, mark);
            }
        }
        if board.step >= 16. {
            let col0 = ((base.area.x - board.area.x) / board.step) as usize;
            let row0 = ((base.area.y - board.area.y) / board.step) as usize;
            let w = (base.area.w / board.step).ceil() as usize + 1;
            let h = (base.area.h / board.step).ceil() as usize + 1;
            for row in row0..row0 + h {
                for col in col0..(col0 + w).min(board.cols) {
                    let i = row * board.cols + col;
                    if i >= board.len {
                        break;
                    }
                    let dt = day(cal.birthday, i as i64);
                    let (x, y) = board.center(i);
                    if !base.area.grow(-board.step * 0.28).has(x, y) {
                        continue;
                    }
                    self.d.text(
                        x,
                        y,
                        board.step * 0.41,
                        6,
                        contrast(if app.stroke.contains(&i) {
                            app.stroke_color(cal, i)
                        } else {
                            cal.color(dt, app.today)
                        }),
                        CENTER,
                        board.step * 0.7,
                        &dt.day().to_string(),
                    );
                }
            }
        }
        self.d.restore();
        if let Some(d) = app.hover {
            let (x, y) = board.center((d - cal.birthday).num_days() as usize);
            let cy = if y < 240. { y + 46. } else { y - 47. };
            let cx = x.clamp(104., 286.);
            self.d.circle(x, y, 5.6, WHITE);
            self.d.circle(x, y, 4.1, cal.color(d, app.today));
            self.d.fill(rect(cx - 91., cy - 17., 182., 34.), 15., INK);
            self.d.text(cx, cy, 15., 5, WHITE, CENTER, 166., &label(d));
        }
        if zoomed {
            self.brush_tools();
            return;
        } else {
            for (x, col, label) in [
                (35., VIOLET, "Прожито"),
                (158., TODAY, "Сегодня"),
                (276., FUTURE, "Впереди"),
            ] {
                let chip = rect(x, h - 97., 13., 13.);
                self.d.fill(chip, 3., col);
                self.d
                    .text(x + 22., h - 90.5, 14., 4, INK, LEFT, 77., label);
            }
        }
        self.button("Изменить цвет", T::Palette);
    }
    fn nav(&mut self, title: &str) {
        let y = 133.;
        self.d.text(195., y, 24., 7, INK, CENTER, 274., title);
        self.hit(rect(60., y - 21., 270., 42.), T::Now);
        for (x, sign) in [(34., -1), (356., 1)] {
            let on = self.app.can_shift(sign);
            if on {
                self.hit(rect(x - 24., y - 23., 48., 46.), T::Shift(sign));
            }
            self.d
                .arrow(x, y, sign == 1, if on { INK } else { 0xffdccee0 });
        }
    }
    fn year(&mut self, cal: &Calendar) {
        let app = self.app;
        let year = app.cursor.year();
        self.nav(&year.to_string());
        let bh = (self.h - 248.) / 4.;
        for i in 0..12 {
            let x = 15. + (i % 3) as f32 * 122.;
            let y = 160. + (i / 3) as f32 * bh;
            let m = i + 1;
            let start = date(year, m, 1);
            let count = days_in_month(year, m);
            let available = start <= cal.last(app.today) && date(year, m, count) >= cal.birthday;
            let now = shift_month(app.today, 0) == start;
            let a = rect(x, y, 116., bh - 6.);
            if available {
                self.hit(a, T::Month(m));
            }
            let shade = if self.pressed(T::Month(m)) {
                PALE
            } else if now {
                0xfff3e7ff
            } else {
                0xfff8f1f6
            };
            self.d.fill(a, 12., shade);
            if now {
                self.d.stroke(a, 12., 1.3, 0xffcda1f2);
            }
            self.d.text(
                x + 58.,
                y + 15.,
                14.,
                6,
                if available { INK } else { 0xffb2a5b4 },
                CENTER,
                108.,
                MONTHS[i as usize],
            );
            let pitch = ((a.h - 32.) / 6.).min(13.7);
            let left = a.cx() - pitch * 3.5;
            let py = y + 27. + (a.h - 31. - pitch * 6.) * 0.5;
            for d in 0..count {
                let dt = day(start, d as i64);
                let k = d + start.weekday().num_days_from_monday();
                let cell = rect(
                    left + (k % 7) as f32 * pitch + 0.8,
                    py + (k / 7) as f32 * pitch + 0.8,
                    pitch - 1.6,
                    pitch - 1.6,
                );
                let c = if dt < cal.birthday || dt > cal.last(app.today) {
                    0xffebe4ea
                } else {
                    cal.color(dt, app.today)
                };
                self.d.fill(cell, 2., c);
                if dt == app.today {
                    self.d.stroke(cell.grow(0.2), 2., 1.2, TODAY);
                }
            }
        }
        self.button("Изменить цвет", T::Palette);
    }
    fn month(&mut self, cal: &Calendar, k: f32) {
        let app = self.app;
        let d = app.cursor;
        let start = shift_month(d, 0);
        self.nav(&format!("{} {}", MONTHS[d.month0() as usize], d.year()));
        for (i, weekday) in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
            .iter()
            .enumerate()
        {
            self.d.text(
                41. + i as f32 * 51.33,
                170.,
                15.,
                5,
                MUTED,
                CENTER,
                49.,
                weekday,
            );
        }
        let count = days_in_month(d.year(), d.month());
        let shift = start.weekday().num_days_from_monday();
        let rows = (count + shift).div_ceil(7);
        let top = month_top(self.h);
        let pitch = ((top - 202.) / rows as f32).min(55.);
        let origin = 191. + (top - 202. - pitch * rows as f32) * 0.35;
        let range = app.selection_range();
        let width = 360. / 7.;
        for i in 0..count {
            let dt = day(start, i as i64);
            let index = i + shift;
            let a = rect(
                15. + (index % 7) as f32 * width,
                origin + (index / 7) as f32 * pitch,
                width,
                pitch,
            );
            let b = a.grow(-1.6);
            let lived = (cal.birthday..=app.today).contains(&dt);
            let inside = dt >= cal.birthday && dt <= cal.last(app.today);
            let selected = lived && range.is_some_and(|(a, b)| dt >= a && dt <= b);
            self.hit(
                a,
                if lived {
                    T::Day(dt)
                } else {
                    T::InactiveDay(dt)
                },
            );
            let c = if selected {
                app.color
            } else if inside {
                cal.color(dt, app.today)
            } else {
                0xfff3edf1
            };
            let fg = if !inside { 0xffbcafbb } else { contrast(c) };
            self.d.fill(b, 7., c);
            if selected {
                self.d.stroke(b.grow(-0.9), 6.5, 1.8, mix(c, fg, 0.6));
            }
            self.d.text(
                b.cx(),
                b.mid(),
                19f32.min(pitch * 0.49),
                7,
                fg,
                CENTER,
                b.w - 5.,
                &(i + 1).to_string(),
            );
            if dt == app.today && c != TODAY {
                self.d.circle(b.x + b.w - 6.5, b.y + 6.5, 3.6, WHITE);
                self.d.circle(b.x + b.w - 6.5, b.y + 6.5, 2.6, TODAY);
            }
        }
        self.d.layer(0., (1. - k) * 120., 1.);
        self.sheet(top);
        let h = self.h - top;
        self.d
            .text(19., top + 0.17 * h, 32., 8, INK, LEFT, 345., "Цвет дней");
        if !app.undo.is_empty() {
            let y = top + 0.17 * h;
            self.hit(rect(258., y - 19., 117., 38.), T::Undo);
            self.d.fill(rect(271., y - 14., 101., 28.), 14., PALE);
            self.d
                .text(321.5, y, 14., 5, PURPLE, CENTER, 93., "Отменить");
        }
        let desc = if app.all {
            "Все прожитые дни, включая сегодня".to_string()
        } else if let Some((a, b)) = range {
            let m = MONTH_GEN[a.month0() as usize];
            if a == b {
                format!("{} {}", a.day(), m)
            } else {
                format!("{}–{} {}", a.day(), b.day(), m)
            }
        } else {
            "Выберите день или проведите по датам".to_string()
        };
        self.d
            .text(20., top + 0.295 * h, 17., 4, MUTED, LEFT, 350., &desc);
        let y = top + h * 0.456;
        self.swatches(y, true);
        let y = (y + 17. + self.h - 66.) * 0.5;
        self.hit(rect(15., y - 21., 360., 42.), T::All);
        let a = rect(21., y - 10., 20., 20.);
        if app.all {
            self.d.fill(a, 4., PURPLE);
            self.d.check(31., y, WHITE);
        } else {
            self.d.stroke(a, 4., 2.2, MUTED);
        }
        self.d
            .text(55., y, 17., 4, INK, LEFT, 310., "Все прожитые дни");
        self.button("Применить", T::Apply);
        self.d.restore();
    }
    fn sheet(&mut self, top: f32) {
        let a = rect(0., top, 390., self.h - top + 25.);
        self.d.fill(a, 23., BG);
        self.d.stroke(a, 23., 0.9, 0xffefe4df);
        self.d.fill(rect(169., top + 12., 52., 5.), 3., 0xffb5a8b6);
    }
    fn dialog(&mut self) {
        let app = self.app;
        let k = self.progress(app.dialog_time, 240.);
        self.d
            .fill(rect(0., 0., 390., self.h), 0., alpha(INK, 0.25 * k));
        self.hit(rect(0., 0., 390., self.h), T::Close);
        let top = self.h - 365.;
        self.hit(rect(0., top, 390., self.h - top), T::Block);
        self.d.layer(0., (1. - k) * (self.h - top), 1.);
        self.sheet(top);
        self.d
            .text(21., top + 48., 30., 8, INK, LEFT, 298., "Свой цвет");
        let x = 353.;
        let y = top + 47.;
        self.d.circle(x, y, 15., PALE);
        self.d.line(&[(x - 5., y - 5.), (x + 5., y + 5.)], 2., INK);
        self.d.line(&[(x - 5., y + 5.), (x + 5., y - 5.)], 2., INK);
        self.hit(rect(x - 22., y - 22., 44., 44.), T::Close);
        {
            let [h, s, v] = app.hsv;
            let col = hsv(h, s, v);
            self.d.fill(rect(219., top + 31., 103., 34.), 12., col);
            self.d.text(
                270.5,
                top + 48.,
                16.,
                6,
                contrast(col),
                CENTER,
                93.,
                &format!("#{:06X}", col & 0xffffff),
            );
            for (i, name) in ["Оттенок", "Насыщенность", "Яркость"].iter().enumerate()
            {
                let y = top + 118. + i as f32 * 68.;
                self.d.text(25., y - 26., 16., 5, INK, LEFT, 250., name);
                let value = if i == 0 {
                    format!("{:.0}°", h * 360.)
                } else {
                    format!("{:.0} %", app.hsv[i] * 100.)
                };
                self.d
                    .text(337., y - 26., 15., 5, MUTED, CENTER, 68., &value);
                let x = 28. + 334. * app.hsv[i];
                self.hit(rect(14., y - 22., 362., 44.), T::Slider(i));
                self.d.fill(rect(24., y - 4., 342., 8.), 4., PALE);
                self.d
                    .fill(rect(24., y - 4., x - 20., 8.), 4., hsv(h, 0.8, 0.84));
                self.d.circle(x, y, 12., 0x55000000);
                self.d.circle(x, y, 10.7, WHITE);
                self.d.circle(x, y, 7.7, col);
            }
            self.button("Выбрать цвет", T::Choose);
        }
        self.d.restore();
    }
}
