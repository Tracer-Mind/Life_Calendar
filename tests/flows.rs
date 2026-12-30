use lifedays::{model::*, App};
use std::path::PathBuf;

// Drive the same Rust pointer and frame interface as the Android View.
struct Phone {
    state: App,
    clock: i64,
    h: f32,
}
impl Phone {
    fn open(name: &str, h: f32) -> Self {
        let file =
            std::env::temp_dir().join(format!("lifedays-{}-{}.json", std::process::id(), name));
        let state = App::new(file, date(2026, 12, 29), 0);
        let mut phone = Self { state, clock: 0, h };
        phone.draw();
        phone
    }
    fn draw(&mut self) {
        self.clock += 950;
        self.state.frame(self.h, self.clock, true);
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.state.event(0, x, y, self.clock + 1);
        self.state.event(1, x, y, self.clock + 40);
        self.draw();
    }
    fn swipe(&mut self, x: f32, y: f32, x2: f32, y2: f32) {
        self.state.event(0, x, y, self.clock + 1);
        self.state.event(2, x2, y2, self.clock + 200);
        self.state.event(1, x2, y2, self.clock + 330);
        self.draw();
    }
    fn button(&mut self) {
        self.tap(200., self.h - 38.);
    }
    fn path(&self) -> PathBuf {
        self.state.file.clone()
    }
}
impl Drop for Phone {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.path());
    }
}

#[test]
fn date_entry_restore_and_animations() {
    let mut p = Phone::open("enter", 720.);
    let mid = 720. - 167. - 4.;
    assert!(p.state.onboarding());
    p.tap(72., mid + 52.);
    p.tap(188., mid - 52.);
    p.swipe(310., mid, 310., mid - 104.);
    assert_eq!(p.state.draft, date(2000, 5, 15));
    p.button();
    assert_eq!(p.state.data.as_ref().unwrap().birthday, date(2000, 5, 15));
    assert!(!p.state.onboarding());
    p.tap(357., 28.);
    assert!(!p.state.can_back());
    let mut reopened = App::new(p.path(), p.state.today, 0);
    assert!(!reopened.onboarding());
    assert_eq!(reopened.data, p.state.data);
    assert_eq!(reopened.frame(720., 20, false)[0] & 9, 0);
    assert!(!reopened.motion());
}

#[test]
fn month_drag_repaint_all_and_undo() {
    let mut p = Phone::open("range", 720.);
    p.button();
    p.button();
    let from = date(2026, 12, 14);
    let to = date(2026, 12, 16);
    p.swipe(42., 313., 144., 313.);
    assert_eq!(p.state.selection_range(), Some((from, to)));
    p.tap(250., 572.);
    let mint = p.state.color;
    assert_eq!(mint, 0xff64dcb4);
    p.button();
    let cal = Calendar::load(&p.path()).unwrap();
    assert_eq!(
        cal.marks,
        vec![Span {
            from,
            to,
            color: mint
        }]
    );
    p.tap(100., 625.);
    p.tap(104., 572.);
    p.button();
    let all = Calendar::load(&p.path()).unwrap();
    assert_eq!(all.marks.len(), 1);
    assert_eq!(all.marks[0].from, all.birthday);
    assert_eq!(all.marks[0].to, p.state.today);
    assert_eq!(all.mark(day(p.state.today, 1)), None);
    p.tap(320., 494.);
    assert_eq!(Calendar::load(&p.path()).unwrap(), cal);
    p.tap(143., 408.); // December 30 is tomorrow.
    assert_eq!(p.state.selection_range(), None);
    p.button();
    assert_eq!(Calendar::load(&p.path()).unwrap(), cal);
}

#[test]
fn real_midnight_and_leap_day() {
    let mut p = Phone::open("midnight", 760.);
    p.state.update_day(date(2024, 2, 28));
    p.state.draft = date(2000, 2, 29);
    p.button();
    let len = p.state.board.len;
    assert_eq!(len, p.state.data.as_ref().unwrap().total());
    let birthday = p.state.data.as_ref().unwrap().birthday;
    let before = p.state.data.as_ref().unwrap().lived(p.state.today);
    p.button();
    p.state.update_day(date(2024, 2, 29));
    assert_eq!(p.state.cursor, date(2024, 2, 29));
    p.state.update_day(date(2024, 3, 1));
    assert_eq!(p.state.cursor, date(2024, 3, 1));
    let cal = p.state.data.as_ref().unwrap();
    assert_eq!(before + 2, cal.lived(p.state.today));
    assert_eq!(cal.color(date(2024, 2, 29), p.state.today), VIOLET);
    assert_eq!(cal.color(date(2024, 3, 1), p.state.today), TODAY);
    p.state.update_day(anniversary(birthday, 70));
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 80);
    assert!(p.state.data.as_ref().unwrap().left(p.state.today) > 0);
    p.tap(77., 83.);
    assert!(p.state.board.len > len);
    assert_eq!(Calendar::load(&p.path()).unwrap().target_age, 80);
}

#[test]
fn mosaic_maps_every_cell_on_short_and_tall_displays() {
    let mut p = Phone::open("mosaic", 640.);
    p.button();
    for height in [640., 680., 715., 820., 910.] {
        p.h = height;
        p.draw();
        let board = p.state.board;
        assert!(board.area.y >= 198.9 && board.area.y + board.area.h <= height - 111.9);
        for i in 0..board.len {
            let (x, y) = board.center(i);
            assert_eq!(board.index(x, y), Some(i));
        }
        let (x, y) = board.center(15);
        p.tap(x, y);
        assert_eq!(p.state.cursor, date(1998, 6, 29));
        assert!(!p.state.can_shift(-1));
        p.tap(77., 83.);
    }
}

#[test]
fn invalid_and_leap_birthdays() {
    let mut p = Phone::open("validation", 680.);
    p.state.draft = date(2026, 12, 30);
    p.button();
    assert!(p.state.onboarding() && !p.path().exists());
    p.state.draft = date(2000, 1, 31);
    p.tap(187., 565.);
    assert_eq!(p.state.draft, date(2000, 2, 29));
    p.tap(310., 565.);
    assert_eq!(p.state.draft, date(2001, 2, 28));
}

#[test]
fn malformed_local_data_is_not_overwritten() {
    let mut p = Phone::open("corrupt", 720.);
    std::fs::write(p.path(), b"damaged").unwrap();
    p.state = App::new(p.path(), p.state.today, 0);
    p.draw();
    p.button();
    assert_eq!(std::fs::read(p.path()).unwrap(), b"damaged");
    assert!(p.state.failed_load);
}

#[test]
fn swiping_age_text_only_allows_future_birthdays() {
    let mut p = Phone::open("age-picker", 740.);
    p.state.draft = date(2006, 12, 30);
    p.button();
    let len = p.state.board.len;
    p.tap(278., 116.);
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 70);
    assert!(!p.state.can_back());
    p.swipe(274., 116., 271., 48.);
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 70);
    p.swipe(290., 116., 210., 116.);
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 80);
    assert!(p.state.board.len > len);
    for _ in 0..2 {
        p.swipe(290., 116., 160., 116.);
    }
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 90);
    for _ in 0..9 {
        p.swipe(260., 116., 355., 116.);
    }
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 20);
    assert_eq!(p.state.data.as_ref().unwrap().left(p.state.today), 1);
    assert_eq!(
        p.state.board.len,
        Calendar::load(&p.path()).unwrap().total()
    );
    p.state.update_day(date(2026, 12, 30));
    p.draw();
    assert_eq!(p.state.data.as_ref().unwrap().target_age, 30);
    p.swipe(260., 116., 355., 116.);
    assert_eq!(Calendar::load(&p.path()).unwrap().target_age, 30);
    p.swipe(290., 116., 210., 116.);
    assert_eq!(Calendar::load(&p.path()).unwrap().target_age, 40);

    assert_eq!(p.state.data.as_ref().unwrap().end(), date(2046, 12, 30));
    let again = App::new(p.path(), p.state.today, 0);
    assert_eq!(again.data, p.state.data);
}

#[test]
fn older_users_and_old_format_are_supported() {
    let mut p = Phone::open("migration", 740.);
    std::fs::write(p.path(),r#"{"birthday":"1956-12-29","animated":false,"marks":[{"from":"2026-12-10","to":"2026-12-14","color":4284800180}]}"#).unwrap();
    p.state = App::new(p.path(), p.state.today, 0);
    p.draw();
    let cal = p.state.data.as_ref().unwrap();
    assert_eq!(cal.target_age, 80);
    assert_eq!(cal.mark(date(2026, 12, 11)), Some(4284800180));
    assert_eq!(cal.limits(date(2046, 12, 29)), (100, 100));
    assert_eq!(cal.limits(date(2056, 12, 29)), (110, 110));
    p.tap(269., 115.);
    p.swipe(280., 115., 210., 115.);
    assert_eq!(Calendar::load(&p.path()).unwrap().target_age, 90);
    assert_eq!(Calendar::load(&p.path()).unwrap().marks.len(), 1);
}

#[test]
fn all_decades_share_flat_colors_and_preserve_custom_marks() {
    let mut cal = Calendar::new(date(1992, 2, 29));
    cal.target_age = 90;
    for i in 0..cal.total() {
        let d = day(cal.birthday, i as i64);
        assert_eq!(cal.color(d, date(2084, 1, 1)), VIOLET);
        if i > 0 {
            assert_eq!(cal.color(d, cal.birthday), FUTURE);
        }
    }
    let now = date(2026, 12, 29);
    cal.paint(date(2001, 1, 1), date(2017, 12, 31), 0xffafa123, now);
    assert_eq!(
        cal.color(date(2001, 3, 16), now),
        cal.color(date(2016, 3, 16), now)
    );
    assert_eq!(cal.color(now, now), TODAY);
}

#[test]
fn pinch_is_anchored_pannable_and_bounded() {
    let mut p = Phone::open("zoom", 740.);
    p.button();
    let (x, y) = (155., 357.);
    let original = p.state.board.index(x, y);
    p.state.event(0, x, y, 1);
    p.state.pinch(x, y, 24.);
    p.state.pinch(x, y, 240.);
    p.state.pinch(0., 0., 0.);
    p.state.event(1, x, y, 20);
    p.draw();
    assert_eq!(p.state.board.index(x, y), original);
    assert_eq!(p.state.zoom.factor, 10.);
    p.state.pinch(x, y, 90.);
    p.state.pinch(x + 70., y - 20., 90.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    assert_eq!(p.state.zoom.factor, 10.);
    assert_eq!(p.state.board.index(x + 70., y - 20.), original);
    p.state.pinch(x, y, 10.);
    p.state.pinch(x, y, 1000.);
    assert_eq!(p.state.zoom.factor, 16.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    p.tap(351., 28.);
    assert_eq!(p.state.zoom.factor, 1.);
    assert_eq!(p.state.board.index(x, y), original);
    p.state.pinch(x, y, 10.);
    p.state.pinch(x, y, 60.);
    p.state.pinch(x, y, 2.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    assert_eq!(p.state.zoom.factor, 1.);
    assert_eq!(p.state.board.index(x, y), original);
    assert!(!p.state.can_back());
    p.state.pinch(x, y, 100.);
    p.state.pinch(x, y, 104.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    assert_eq!(p.state.zoom.factor, 1.);
    assert_eq!(p.state.tool, lifedays::Tool::Brush);
}

#[test]
fn one_finger_draws_immediately_and_a_second_finger_cancels_before_pan_and_zoom() {
    let mut p = Phone::open("direct-touch", 740.);
    p.button();
    let (x, y) = (160., 300.);
    p.state.pinch(x, y, 50.);
    p.state.pinch(x, y, 200.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    let board = p.state.board;
    let index = board.index(x, y).unwrap();
    let (x, y) = board.center(index);
    p.state.event(0, x, y, 1000);
    p.state.event(2, x + board.step, y, 1010);
    assert_eq!(p.state.stroke.len(), 2);
    p.state.pinch(x, y, 60.);
    p.state.pinch(x + 50., y + 40., 120.);
    p.state.pinch(0., 0., 0.);
    p.state.event(1, x + 50., y + 40., 1200);
    p.draw();
    assert_eq!(p.state.zoom.factor, 8.);
    assert!(p.state.stroke.is_empty());
    assert!(Calendar::load(&p.path()).unwrap().marks.is_empty());
    let (x, y) = (x + 50., y + 40.);
    assert_eq!(p.state.board.index(x, y), Some(index));
    p.swipe(x, y, x + p.state.board.step * 2., y);
    let cal = Calendar::load(&p.path()).unwrap();
    assert_eq!(cal.marks.len(), 1);
    assert_eq!(cal.marks[0].from, day(cal.birthday, index as i64));
    assert_eq!(cal.marks[0].to, day(cal.birthday, index as i64 + 2));
    assert_eq!(p.state.board.index(x, y), Some(index));
}

#[test]
fn brush_paints_only_crossed_cells_in_one_undo_step() {
    let mut p = Phone::open("brush", 740.);
    p.button();
    p.state.pinch(190., 330., 20.);
    p.state.pinch(190., 330., 200.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    let board = p.state.board;
    let a = board.index(97., 305.).unwrap();
    let b = a + 5;
    let c = b + board.cols * 3;
    let (x1, y1) = board.center(a);
    let (x2, y2) = board.center(b);
    let (x3, y3) = board.center(c);
    p.tap(250., 652.);
    assert_eq!(p.state.tool, lifedays::Tool::Brush);
    let now = p.clock;
    p.state.event(0, x1, y1, now);
    p.state.event(2, x2, y2, now + 20);
    assert_eq!(p.state.stroke.len(), 6);
    p.state.frame(740., now + 21, true);
    assert!(Calendar::load(&p.path()).unwrap().marks.is_empty());
    p.state.event(1, x3, y3, now + 40);
    p.draw();
    let cal = Calendar::load(&p.path()).unwrap();
    assert_eq!(p.state.board.len, board.len);
    assert_eq!(cal.marks.len(), 4);
    for i in a..=c {
        let hit = i <= b || (i - b).is_multiple_of(board.cols);
        assert_eq!(
            cal.mark(day(cal.birthday, i as i64)),
            hit.then_some(0xff64dcb4)
        );
    }
    p.tap(100., 703.); // eraser
    p.tap(x1, y1);
    assert_eq!(
        Calendar::load(&p.path())
            .unwrap()
            .mark(day(cal.birthday, a as i64)),
        None
    );
    p.tap(350., 703.);
    assert_eq!(Calendar::load(&p.path()).unwrap(), cal);
    p.tap(350., 703.);
    assert!(Calendar::load(&p.path()).unwrap().marks.is_empty());
    p.tap(100., 703.); // toggle eraser off
    assert_eq!(p.state.tool, lifedays::Tool::Brush);
    p.swipe(x1, y1, x2, y2);
    assert!(p.state.zoom.factor > 1.);
    assert!(p.state.board.len > 0);
    assert_eq!(p.state.data.as_ref().unwrap().marks.len(), 1);
}

#[test]
fn brush_skips_future_and_cancels_on_pinch() {
    let mut p = Phone::open("brush-cancel", 740.);
    p.button();
    let i = p.state.data.as_ref().unwrap().lived(p.state.today) as usize;
    let (x, y) = p.state.board.center(i);
    p.state.pinch(x, y, 20.);
    p.state.pinch(x, y, 180.);
    p.state.pinch(0., 0., 0.);
    p.draw();
    p.tap(103., 652.);
    let (x, y) = p.state.board.center(i);
    let step = p.state.board.step;
    p.state.event(0, x - step * 2., y, 1000);
    p.state.event(2, x, y, 1030);
    p.state.event(3, 0., 0., 1040);
    assert!(p.state.stroke.is_empty());
    assert!(Calendar::load(&p.path()).unwrap().marks.is_empty());
    p.swipe(x - step * 2., y, x + step * 3., y);
    let cal = Calendar::load(&p.path()).unwrap();
    assert_eq!(cal.marks.len(), 1);
    assert_eq!(cal.marks[0].from, day(p.state.today, -2));
    assert_eq!(cal.marks[0].to, p.state.today);
    assert_eq!(cal.mark(day(p.state.today, 1)), None);
    assert_eq!(cal.mark(p.state.today), Some(0xffff8eb4));
}
