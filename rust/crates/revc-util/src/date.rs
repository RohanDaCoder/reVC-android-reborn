//! Port of `src/save/Date.cpp` - `CDate` comparisons.
//!
//! The original's `operator>`, `operator<` and `operator==` are plain
//! lexicographic comparisons over (year, month, day, hour, minute,
//! second); one `cmp` covers all three.

use std::cmp::Ordering;

/// The save system's `CDate`, ABI-compatible with the C++ class (six plain
/// ints, declared in the same order; the class has no vtable).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RevcDate {
    pub second: i32,
    pub minute: i32,
    pub hour: i32,
    pub day: i32,
    pub month: i32,
    pub year: i32,
}

/// Compares two dates: `Less` when `a` is before `b`, field order
/// (year, month, day, hour, minute, second), exactly like the C++
/// operators.
pub fn cmp(a: &RevcDate, b: &RevcDate) -> Ordering {
    a.year
        .cmp(&b.year)
        .then_with(|| a.month.cmp(&b.month))
        .then_with(|| a.day.cmp(&b.day))
        .then_with(|| a.hour.cmp(&b.hour))
        .then_with(|| a.minute.cmp(&b.minute))
        .then_with(|| a.second.cmp(&b.second))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, mo: i32, d: i32, h: i32, mi: i32, s: i32) -> RevcDate {
        RevcDate {
            second: s,
            minute: mi,
            hour: h,
            day: d,
            month: mo,
            year: y,
        }
    }

    #[test]
    fn ordering_follows_the_field_chain() {
        let base = date(1992, 5, 2, 13, 30, 5);
        // Each field, in the original's precedence order, decides first.
        assert_eq!(cmp(&date(1993, 1, 1, 0, 0, 0), &base), Ordering::Greater);
        assert_eq!(cmp(&date(1991, 12, 31, 23, 59, 59), &base), Ordering::Less);
        assert_eq!(cmp(&date(1992, 6, 1, 0, 0, 0), &base), Ordering::Greater);
        assert_eq!(cmp(&date(1992, 4, 30, 23, 59, 59), &base), Ordering::Less);
        assert_eq!(cmp(&date(1992, 5, 3, 0, 0, 0), &base), Ordering::Greater);
        assert_eq!(cmp(&date(1992, 5, 1, 23, 59, 59), &base), Ordering::Less);
        assert_eq!(cmp(&date(1992, 5, 2, 14, 0, 0), &base), Ordering::Greater);
        assert_eq!(cmp(&date(1992, 5, 2, 12, 59, 59), &base), Ordering::Less);
        assert_eq!(cmp(&date(1992, 5, 2, 13, 31, 0), &base), Ordering::Greater);
        assert_eq!(cmp(&date(1992, 5, 2, 13, 29, 59), &base), Ordering::Less);
        assert_eq!(cmp(&date(1992, 5, 2, 13, 30, 6), &base), Ordering::Greater);
        assert_eq!(cmp(&date(1992, 5, 2, 13, 30, 4), &base), Ordering::Less);
    }

    #[test]
    fn equality_across_all_fields() {
        let a = date(1984, 7, 28, 6, 0, 0);
        assert_eq!(cmp(&a, &a), Ordering::Equal);
        let mut b = a;
        b.second = 1;
        assert_eq!(cmp(&a, &b), Ordering::Less);
        let mut c = a;
        c.year = a.year + 1;
        assert_eq!(cmp(&c, &a), Ordering::Greater);
    }

    #[test]
    fn default_is_the_epoch_like_zero_date() {
        let d = RevcDate::default();
        assert_eq!(
            d,
            RevcDate {
                second: 0,
                minute: 0,
                hour: 0,
                day: 0,
                month: 0,
                year: 0,
            }
        );
    }
}
