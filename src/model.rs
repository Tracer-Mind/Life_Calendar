use chrono::{Datelike, Duration, NaiveDate as Date};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub const DEFAULT_AGE: i32 = 70;
fn default_age() -> i32 {
    DEFAULT_AGE
}
pub const VIOLET: u32 = 0xff6934d5;
pub const TODAY: u32 = 0xffff902e;
pub const FUTURE: u32 = 0xffd7d6e0;
pub const MONTHS: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];
pub const MONTH_GEN: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

pub fn date(y: i32, m: u32, d: u32) -> Date {
    Date::from_ymd_opt(y, m, d).expect("valid calendar date")
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    let next = if m == 12 {
        date(y + 1, 1, 1)
    } else {
        date(y, m + 1, 1)
    };
    (next - Duration::days(1)).day()
}

pub fn anniversary(birth: Date, age: i32) -> Date {
    let year = birth.year() + age;
    date(
        year,
        birth.month(),
        birth.day().min(days_in_month(year, birth.month())),
    )
}

pub fn age_on(birth: Date, d: Date) -> i32 {
    let years = d.year() - birth.year();
    (years - i32::from(d < anniversary(birth, years))).max(0)
}

pub fn shift_month(d: Date, offset: i32) -> Date {
    let index = d.year() * 12 + d.month0() as i32 + offset;
    date(index.div_euclid(12), index.rem_euclid(12) as u32 + 1, 1)
}

pub fn day(d: Date, count: i64) -> Date {
    d + Duration::days(count)
}
pub fn label(d: Date) -> String {
    format!(
        "{} {} {}",
        d.day(),
        MONTH_GEN[d.month0() as usize],
        d.year()
    )
}
pub fn count(n: i64) -> String {
    if n >= 1000 {
        format!("{} {:03}", n / 1000, n % 1000)
    } else {
        n.to_string()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Span {
    pub from: Date,
    pub to: Date,
    pub color: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Calendar {
    pub birthday: Date,
    pub marks: Vec<Span>,
    #[serde(default = "default_age")]
    pub target_age: i32,
}

impl Calendar {
    pub fn new(birthday: Date) -> Self {
        Self {
            birthday,
            marks: vec![],
            target_age: DEFAULT_AGE,
        }
    }
    pub fn end(&self) -> Date {
        anniversary(self.birthday, self.target_age)
    }
    pub fn limits(&self, today: Date) -> (i32, i32) {
        let min = (age_on(self.birthday, today) / 10 * 10 + 10).max(20);
        (min, 90.max(min))
    }
    pub fn set_age(&mut self, age: i32, today: Date) {
        let (min, max) = self.limits(today);
        self.target_age = age.clamp(min, max) / 10 * 10;
    }
    pub fn total(&self) -> usize {
        (self.end() - self.birthday).num_days() as usize
    }
    pub fn lived(&self, today: Date) -> i64 {
        (today - self.birthday).num_days().max(0)
    }
    pub fn left(&self, today: Date) -> i64 {
        (self.end() - today).num_days().max(0)
    }
    pub fn last(&self, today: Date) -> Date {
        day(self.end(), -1).max(today)
    }

    pub fn mark(&self, d: Date) -> Option<u32> {
        let i = self.marks.partition_point(|s| s.to < d);
        self.marks.get(i).filter(|s| s.from <= d).map(|s| s.color)
    }
    pub fn color(&self, d: Date, today: Date) -> u32 {
        if d <= today {
            if let Some(color) = self.mark(d) {
                return color;
            }
        }
        self.base_color(d, today)
    }
    pub fn base_color(&self, d: Date, today: Date) -> u32 {
        match d.cmp(&today) {
            std::cmp::Ordering::Less => VIOLET,
            std::cmp::Ordering::Equal => TODAY,
            std::cmp::Ordering::Greater => FUTURE,
        }
    }
    // Override a closed interval, preserving colors on either side of it.
    pub fn paint(&mut self, a: Date, b: Date, color: u32, today: Date) {
        self.set_mark(a, b, Some(color), today);
    }
    pub fn set_mark(&mut self, a: Date, b: Date, color: Option<u32>, today: Date) {
        let start = a.min(b).max(self.birthday);
        let end = a.max(b).min(today);
        if end < start {
            return;
        }
        let mut parts = Vec::new();
        for s in self.marks.drain(..) {
            if s.to < start || s.from > end {
                parts.push(s);
                continue;
            }
            if s.from < start {
                parts.push(Span {
                    to: day(start, -1),
                    ..s
                });
            }
            if s.to > end {
                parts.push(Span {
                    from: day(end, 1),
                    ..s
                });
            }
        }
        if let Some(color) = color {
            parts.push(Span {
                from: start,
                to: end,
                color: color | 0xff000000,
            });
        }
        parts.sort_unstable_by_key(|s| s.from);
        for s in parts {
            if let Some(prev) = self.marks.last_mut() {
                if prev.color == s.color && day(prev.to, 1) == s.from {
                    prev.to = s.to;
                    continue;
                }
            }
            self.marks.push(s);
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&serde_json::to_vec(self)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, path)
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let data: Self = serde_json::from_slice(&fs::read(path)?)?;
        if !(1800..=9900).contains(&data.birthday.year())
            || data.marks.iter().any(|s| s.to < s.from)
            || data.marks.windows(2).any(|s| s[0].to >= s[1].from)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid calendar",
            ));
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_days() {
        let cal = Calendar::new(date(1998, 6, 14));
        let today = date(2026, 12, 29);
        assert_eq!(cal.lived(today), 10425);
        assert_eq!(cal.left(today), 15143);
        assert_eq!(cal.total(), 25568);
        assert_eq!(cal.lived(cal.birthday), 0);
        assert_eq!(cal.left(date(2070, 1, 1)), 0);
        assert_eq!(cal.lived(date(2070, 1, 1)), cal.total() as i64 + 566);
    }
    #[test]
    fn leap_dates() {
        assert_eq!(anniversary(date(2000, 2, 29), 70), date(2070, 2, 28));
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(shift_month(date(2025, 1, 31), -1), date(2024, 12, 1));
    }
    #[test]
    fn overlapping_marks_and_limits() {
        let a = date(2024, 2, 27);
        let now = day(a, 8);
        let mut cal = Calendar::new(a);
        let pink = 0xffff80bb;
        cal.paint(day(a, -20), day(now, 5), pink, now);
        assert_eq!(
            cal.marks,
            vec![Span {
                from: a,
                to: now,
                color: pink
            }]
        );
        cal.set_mark(day(a, 6), day(a, 2), None, now);
        assert_eq!(cal.mark(day(a, 1)), Some(pink));
        assert_eq!(cal.mark(day(a, 2)), None);
        assert_eq!(cal.mark(day(a, 7)), Some(pink));
        cal.paint(day(a, 2), day(a, 6), pink, now);
        assert_eq!(cal.marks.len(), 1);
        cal.paint(day(now, 1), day(now, 3), pink, now);
        assert_eq!(cal.color(day(now, 1), now), FUTURE);
        assert_eq!(cal.mark(day(now, 2)), None);
        cal.paint(now, now, VIOLET, now);
        assert_eq!(cal.color(now, now), VIOLET);
        assert_eq!(cal.color(now, day(now, 1)), VIOLET);
    }
}
