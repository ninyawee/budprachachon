use std::fmt;

/// A date as the card stores it: Buddhist Era year, month and day.
///
/// Two things differ from an ordinary calendar date. People whose birth day
/// or month was never registered have `0` there, and cards issued for life
/// (to holders aged 60 and over) expire in the year 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ThaiDate {
    /// Buddhist Era year (พ.ศ.), 543 ahead of the Gregorian year.
    pub year_be: u16,
    /// 1 to 12, or 0 when unknown.
    pub month: u8,
    /// 1 to 31, or 0 when unknown.
    pub day: u8,
}

const MONTHS_SHORT: [&str; 12] = [
    "ม.ค.",
    "ก.พ.",
    "มี.ค.",
    "เม.ย.",
    "พ.ค.",
    "มิ.ย.",
    "ก.ค.",
    "ส.ค.",
    "ก.ย.",
    "ต.ค.",
    "พ.ย.",
    "ธ.ค.",
];

const MONTHS_ENGLISH: [&str; 12] = [
    "Jan.", "Feb.", "Mar.", "Apr.", "May", "Jun.", "Jul.", "Aug.", "Sep.", "Oct.", "Nov.", "Dec.",
];

impl ThaiDate {
    /// Parses the card's `YYYYMMDD` form, with the year in Buddhist Era.
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        if raw.len() != 8 || !raw.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let date = Self {
            year_be: raw[..4].parse().ok()?,
            month: raw[4..6].parse().ok()?,
            day: raw[6..8].parse().ok()?,
        };
        (date.month <= 12 && date.day <= 31).then_some(date)
    }

    /// The date in Thailand (UTC+7, no daylight saving) at a Unix time.
    /// The core has no clock; the caller brings the time:
    ///
    /// ```
    /// use std::time::{SystemTime, UNIX_EPOCH};
    /// let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    /// let today = budprachachon::ThaiDate::from_unix_seconds(now as i64);
    /// ```
    pub fn from_unix_seconds(secs: i64) -> Self {
        let (y, m, d) = civil_from_days((secs + 7 * 3600).div_euclid(86_400));
        Self {
            year_be: (y + 543) as u16,
            month: m,
            day: d,
        }
    }

    /// The Gregorian (ค.ศ.) year.
    pub fn year_ce(&self) -> i32 {
        self.year_be as i32 - 543
    }

    /// True when both day and month are known.
    pub fn is_complete(&self) -> bool {
        self.month != 0 && self.day != 0
    }

    /// True for the "never expires" date on lifetime cards.
    pub fn is_lifetime(&self) -> bool {
        self.year_be == 9999
    }

    /// Whether a card expiring on this date is expired on `today`.
    /// A card is valid through its expiry date.
    pub fn is_before(&self, today: ThaiDate) -> bool {
        !self.is_lifetime() && *self < today
    }

    /// Full years from this date to `today`; unknown day or month count as
    /// the first.
    pub fn years_until(&self, today: ThaiDate) -> i32 {
        let mut years = today.year_be as i32 - self.year_be as i32;
        if (today.month, today.day) < (self.month.max(1), self.day.max(1)) {
            years -= 1;
        }
        years
    }

    /// `15/01/2538`: day, month, Buddhist Era year, as Thai forms ask for it.
    pub fn dmy_be(&self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year_be)
    }

    /// `15/01/1995`: day, month, Gregorian year.
    pub fn dmy_ce(&self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year_ce())
    }

    /// The English line printed on the card: `15 Jan. 1995`.
    pub fn english(&self) -> String {
        if self.is_lifetime() {
            return "LIFELONG".to_owned();
        }
        let mut out = String::new();
        if self.day != 0 {
            out.push_str(&format!("{} ", self.day));
        }
        if self.month != 0 {
            out.push_str(MONTHS_ENGLISH[self.month as usize - 1]);
            out.push(' ');
        }
        out.push_str(&self.year_ce().to_string());
        out
    }

    /// Gregorian ISO form, `1995-01-15`. Unknown parts show as `00`.
    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year_ce(), self.month, self.day)
    }
}

/// The form printed on the card: `15 ม.ค. 2538`.
impl fmt::Display for ThaiDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_lifetime() {
            return f.write_str("ตลอดชีพ");
        }
        if self.day != 0 {
            write!(f, "{} ", self.day)?;
        }
        if self.month != 0 {
            write!(f, "{} ", MONTHS_SHORT[self.month as usize - 1])?;
        }
        write!(f, "{}", self.year_be)
    }
}

/// Days since 1970-01-01 to (year, month, day). Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> ThaiDate {
        ThaiDate::parse(s).unwrap()
    }

    #[test]
    fn parses_and_formats() {
        let date = d("25380115");
        assert_eq!(date.year_ce(), 1995);
        assert_eq!(date.to_string(), "15 ม.ค. 2538");
        assert_eq!(date.iso(), "1995-01-15");
        assert_eq!(date.dmy_be(), "15/01/2538");
        assert_eq!(date.dmy_ce(), "15/01/1995");
        assert_eq!(date.english(), "15 Jan. 1995");
    }

    #[test]
    fn unknown_day_and_month() {
        let date = d("25000000");
        assert!(!date.is_complete());
        assert_eq!(date.to_string(), "2500");
        assert_eq!(date.years_until(d("25690101")), 69);
    }

    #[test]
    fn rejects_garbage() {
        assert!(ThaiDate::parse("2538011").is_none());
        assert!(ThaiDate::parse("25381301").is_none());
        assert!(ThaiDate::parse("abcdefgh").is_none());
    }

    #[test]
    fn expiry() {
        let today = d("25691210");
        assert!(d("25691209").is_before(today));
        assert!(!d("25691210").is_before(today));
        assert!(!d("99991231").is_before(today));
        assert_eq!(d("99991231").to_string(), "ตลอดชีพ");
    }

    #[test]
    fn age_counts_birthday() {
        assert_eq!(d("25380115").years_until(d("25690114")), 30);
        assert_eq!(d("25380115").years_until(d("25690115")), 31);
    }

    #[test]
    fn thailand_is_seven_hours_ahead() {
        // 2026-12-10 16:59:59 UTC is still the 10th in Bangkok; a second later is the 11th.
        assert_eq!(ThaiDate::from_unix_seconds(1_796_921_999), d("25691210"));
        assert_eq!(ThaiDate::from_unix_seconds(1_796_922_000), d("25691211"));
    }

    #[test]
    fn civil_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_797), (2026, 12, 10));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
