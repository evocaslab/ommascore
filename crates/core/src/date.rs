//! Calendar dates as the standard writes them: strict `YYYY-MM-DD`.
//!
//! Dates stay strings in the record and sort correctly as strings, but only once both sides have this exact shape:
//! an unchecked `never` or `2026-9-30` would compare as later than any real date.

/// True when `text` is a real Gregorian calendar date written as `YYYY-MM-DD` (four, two and two ASCII digits).
#[must_use]
pub fn is_calendar_date(text: &str) -> bool {
    parts(text).is_some()
}

/// The day count of a calendar date (days since 1970-01-01, H. Hinnant's algorithm), for date arithmetic; none when
/// `text` is not one.
pub(crate) fn day_number(text: &str) -> Option<i32> {
    let (year, month, day) = parts(text)?;
    let (year, month, day) = (i32::from(year), i32::from(month), i32::from(day));
    let year = year - i32::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Year, month and day of a strict `YYYY-MM-DD` calendar date.
fn parts(text: &str) -> Option<(u16, u16, u16)> {
    let &[y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = text.as_bytes() else {
        return None;
    };
    let year = number(&[y1, y2, y3, y4])?;
    let month = number(&[m1, m2])?;
    let day = number(&[d1, d2])?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=days).contains(&day).then_some((year, month, day))
}

/// The value of up to four ASCII digits; none when a byte is not a digit.
fn number(digits: &[u8]) -> Option<u16> {
    digits.iter().try_fold(0_u16, |n, b| {
        b.is_ascii_digit().then(|| n * 10 + u16::from(b - b'0'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_dates_in_the_strict_shape_pass() {
        for date in ["2026-12-06", "2026-01-31", "2028-02-29", "2000-02-29"] {
            assert!(is_calendar_date(date), "{date}");
        }
    }

    #[test]
    fn day_numbers_count_days() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_number("2000-03-01"), Some(11_017));
        for (a, b, days) in [
            ("2026-12-31", "2027-01-01", 1),
            ("2028-02-28", "2028-03-01", 2),
            ("2027-02-28", "2027-03-01", 1),
            ("2026-12-01", "2027-03-01", 90),
        ] {
            assert_eq!(
                day_number(b).unwrap() - day_number(a).unwrap(),
                days,
                "{a} {b}"
            );
        }
        assert_eq!(day_number("2027-02-29"), None);
    }

    #[test]
    fn anything_else_is_refused() {
        for text in [
            "",
            "never",
            "2026-9-30",
            "2026/09/30",
            "20260930",
            "+026-09-30",
            " 2026-09-30",
            "2026-09-30T00:00",
            "2026-00-10",
            "2026-13-01",
            "2026-04-31",
            "2026-12-00",
            "2027-02-29",
            "2100-02-29",
        ] {
            assert!(!is_calendar_date(text), "{text:?}");
        }
    }
}
