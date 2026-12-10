use std::fmt;

use crate::ThaiDate;

/// A 13-digit citizen ID whose check digit has been verified.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "String", into = "String"))]
pub struct Cid(String);

impl Cid {
    /// Accepts 13 digits, with or without dashes and spaces.
    pub fn parse(raw: &str) -> Option<Self> {
        let digits: String = raw.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
        if digits.len() != 13 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let d: Vec<u32> = digits.bytes().map(|b| (b - b'0') as u32).collect();
        let sum: u32 = d[..12]
            .iter()
            .enumerate()
            .map(|(i, n)| n * (13 - i as u32))
            .sum();
        ((11 - sum % 11) % 10 == d[12]).then_some(Self(digits))
    }

    /// The bare 13 digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The form printed on the card: `1-2345-67890-12-1`.
    pub fn formatted(&self) -> String {
        let s = &self.0;
        format!(
            "{}-{}-{}-{}-{}",
            &s[..1],
            &s[1..5],
            &s[5..10],
            &s[10..12],
            &s[12..]
        )
    }
}

impl fmt::Display for Cid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Cid {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Cid::parse(&s).ok_or("not a valid citizen ID")
    }
}

impl From<Cid> for String {
    fn from(cid: Cid) -> String {
        cid.0
    }
}

/// A name as stored on the card, in Thai or in English.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Name {
    /// Title: นาย, นาง, น.ส., Mr., Mrs., Miss.
    pub prefix: String,
    pub first: String,
    /// Empty for most people.
    pub middle: String,
    pub last: String,
}

impl Name {
    /// Parses the card's `prefix#first#middle#last` form.
    pub fn parse(raw: &str) -> Self {
        let mut parts = raw.split('#').map(|p| p.trim().to_owned());
        let mut next = || parts.next().unwrap_or_default();
        Self {
            prefix: next(),
            first: next(),
            middle: next(),
            last: next(),
        }
    }
}

/// The full name. Thai titles join the first name (`นายสมชาย ใจดี`);
/// English titles stand apart (`Mr. Somchai Jaidee`).
impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let gap = if self.prefix.is_ascii() && !self.prefix.is_empty() {
            " "
        } else {
            ""
        };
        write!(f, "{}{gap}{}", self.prefix, self.first)?;
        for part in [&self.middle, &self.last] {
            if !part.is_empty() {
                write!(f, " {part}")?;
            }
        }
        Ok(())
    }
}

/// The registered address. Each part keeps the wording on the card,
/// including its label (`หมู่ที่ 4`, `ตำบลบางรัก`, `แขวงสีลม`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Address {
    /// บ้านเลขที่
    pub house_no: String,
    /// หมู่ที่
    pub moo: String,
    /// ตรอก
    pub trok: String,
    /// ซอย
    pub soi: String,
    /// ถนน
    pub road: String,
    /// ตำบล / แขวง
    pub subdistrict: String,
    /// อำเภอ / เขต
    pub district: String,
    /// จังหวัด
    pub province: String,
}

impl Address {
    /// Parses the card's `#`-separated form. Cards carry eight parts:
    /// house, moo, trok, soi, road, subdistrict, district, province. Shorter
    /// forms are read from both ends, with the middle sorted by its label.
    pub fn parse(raw: &str) -> Self {
        let parts: Vec<&str> = raw.split('#').map(str::trim).collect();
        let mut a = Address::default();
        if parts.len() == 8 {
            let mut p = parts.iter().map(|s| s.to_string());
            let mut next = || p.next().unwrap_or_default();
            a.house_no = next();
            a.moo = next();
            a.trok = next();
            a.soi = next();
            a.road = next();
            a.subdistrict = next();
            a.district = next();
            a.province = next();
            return a;
        }
        let n = parts.len();
        let tail = n.saturating_sub(3).max(1);
        a.house_no = parts[0].to_owned();
        for part in &parts[1..tail] {
            let slot = if part.starts_with("หมู่") {
                &mut a.moo
            } else if part.starts_with("ตรอก") {
                &mut a.trok
            } else if part.starts_with("ซอย") {
                &mut a.soi
            } else {
                &mut a.road
            };
            if !part.is_empty() {
                if !slot.is_empty() {
                    slot.push(' ');
                }
                slot.push_str(part);
            }
        }
        let mut admin = parts[tail..].iter().rev().map(|s| s.to_string());
        a.province = admin.next().unwrap_or_default();
        a.district = admin.next().unwrap_or_default();
        a.subdistrict = admin.next().unwrap_or_default();
        a
    }

    /// The non-empty parts in card order, each split into its label word
    /// and the bare value a form field wants: `ตำบลบางรัก` gives `ตำบล` and
    /// `บางรัก`, `หมู่ที่ 4` gives `หมู่ที่` and `4`.
    pub fn fields(&self) -> Vec<AddressField<'_>> {
        const KINDS: [(&str, &[&str]); 8] = [
            ("เลขที่", &[]),
            ("หมู่ที่", &["หมู่ที่", "หมู่"]),
            ("ตรอก", &["ตรอก"]),
            ("ซอย", &["ซอย"]),
            ("ถนน", &["ถนน"]),
            ("ตำบล", &["ตำบล", "แขวง"]),
            ("อำเภอ", &["อำเภอ", "เขต"]),
            ("จังหวัด", &["จังหวัด"]),
        ];
        let texts = [
            &self.house_no,
            &self.moo,
            &self.trok,
            &self.soi,
            &self.road,
            &self.subdistrict,
            &self.district,
            &self.province,
        ];
        let mut fields = Vec::new();
        for ((kind, labels), text) in KINDS.into_iter().zip(texts) {
            if text.is_empty() {
                continue;
            }
            let found = labels
                .iter()
                .find_map(|label| text.strip_prefix(label).map(|rest| (*label, rest.trim())));
            // A part made only of its label word (rare, but seen) stays whole.
            let (label, bare) = match found {
                Some((label, rest)) if !rest.is_empty() => (label, rest),
                _ => (kind, text.as_str()),
            };
            fields.push(AddressField { label, bare, text });
        }
        fields
    }

    fn parts(&self) -> impl Iterator<Item = &str> {
        [
            &self.house_no,
            &self.moo,
            &self.trok,
            &self.soi,
            &self.road,
            &self.subdistrict,
            &self.district,
            &self.province,
        ]
        .into_iter()
        .map(String::as_str)
        .filter(|p| !p.is_empty())
    }
}

/// One part of an [`Address`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressField<'a> {
    /// The label word: the one on the card (`แขวง`), or the usual one when
    /// the card gives none (`เลขที่`, `จังหวัด` for กรุงเทพมหานคร).
    pub label: &'static str,
    /// The value without its label: `สีลม`.
    pub bare: &'a str,
    /// The part as written on the card: `แขวงสีลม`.
    pub text: &'a str,
}

/// The address on one line, parts separated by spaces.
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.parts().collect::<Vec<_>>().join(" "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "1" => Some(Gender::Male),
            "2" => Some(Gender::Female),
            _ => None,
        }
    }

    pub fn thai(&self) -> &'static str {
        match self {
            Gender::Male => "ชาย",
            Gender::Female => "หญิง",
        }
    }

    pub fn english(&self) -> &'static str {
        match self {
            Gender::Male => "Male",
            Gender::Female => "Female",
        }
    }
}

/// Everything printed on a Thai national ID card, except the photo, which
/// is read separately because it takes far longer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IdCard {
    pub cid: Cid,
    pub name_th: Name,
    pub name_en: Name,
    pub birth_date: ThaiDate,
    pub gender: Gender,
    /// The office that issued the card.
    pub issuer: String,
    pub issue_date: ThaiDate,
    pub expiry_date: ThaiDate,
    pub address: Address,
}

/// Formats a laser ID the way it is engraved on the back of the card:
/// `ME0123456789` becomes `ME0-1234567-89`. Anything of another shape is
/// returned as it is.
pub fn format_laser_id(raw: &str) -> String {
    if raw.len() == 12 && raw.is_ascii() {
        format!("{}-{}-{}", &raw[..3], &raw[3..10], &raw[10..])
    } else {
        raw.to_owned()
    }
}

impl IdCard {
    /// Whether the card is past its expiry date on `today`.
    pub fn is_expired(&self, today: ThaiDate) -> bool {
        self.expiry_date.is_before(today)
    }

    /// The holder's age in full years on `today`.
    pub fn age(&self, today: ThaiDate) -> i32 {
        self.birth_date.years_until(today)
    }
}

/// Health coverage data from the card's NHSO (สปสช.) applet. Many cards
/// have this applet empty, so every field may be blank.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Nhso {
    pub main_inscl: String,
    pub sub_inscl: String,
    pub main_hospital: String,
    pub sub_hospital: String,
    pub paid_type: String,
    pub issue_date: Option<ThaiDate>,
    pub expiry_date: Option<ThaiDate>,
    pub update_date: Option<ThaiDate>,
    pub hospital_changes: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cid_check_digit() {
        assert!(Cid::parse("1234567890121").is_some());
        assert!(Cid::parse("1234567890123").is_none());
        assert!(Cid::parse("123456789012").is_none());
        let cid = Cid::parse("1-2345-67890-12-1").unwrap();
        assert_eq!(cid.as_str(), "1234567890121");
        assert_eq!(cid.formatted(), "1-2345-67890-12-1");
    }

    #[test]
    fn names() {
        assert_eq!(Name::parse("นาย#สมชาย##ใจดี").to_string(), "นายสมชาย ใจดี");
        let en = Name::parse("Mr.#Somchai#Van#Jaidee");
        assert_eq!(en.middle, "Van");
        assert_eq!(en.to_string(), "Mr. Somchai Van Jaidee");
    }

    #[test]
    fn address_eight_parts() {
        let a = Address::parse("99/1#หมู่ที่ 4##ซอยสุขใจ#ถนนเจริญกรุง#ตำบลบางรัก#อำเภอเมือง#จังหวัดเชียงใหม่");
        assert_eq!(a.house_no, "99/1");
        assert_eq!(a.moo, "หมู่ที่ 4");
        assert_eq!(a.trok, "");
        assert_eq!(a.soi, "ซอยสุขใจ");
        assert_eq!(a.province, "จังหวัดเชียงใหม่");
        assert_eq!(
            a.to_string(),
            "99/1 หมู่ที่ 4 ซอยสุขใจ ถนนเจริญกรุง ตำบลบางรัก อำเภอเมือง จังหวัดเชียงใหม่"
        );
    }

    #[test]
    fn address_fields_split_label_from_value() {
        let a = Address::parse("99/1#หมู่ที่ 4##ซอยสุขใจ#ถนนเจริญกรุง#แขวงสีลม#เขตบางรัก#กรุงเทพมหานคร");
        let got: Vec<(&str, &str)> = a.fields().iter().map(|f| (f.label, f.bare)).collect();
        assert_eq!(
            got,
            [
                ("เลขที่", "99/1"),
                ("หมู่ที่", "4"),
                ("ซอย", "สุขใจ"),
                ("ถนน", "เจริญกรุง"),
                ("แขวง", "สีลม"),
                ("เขต", "บางรัก"),
                ("จังหวัด", "กรุงเทพมหานคร"),
            ]
        );
        assert_eq!(a.fields()[4].text, "แขวงสีลม");
    }

    #[test]
    fn laser_id_format() {
        assert_eq!(format_laser_id("ME0123456789"), "ME0-1234567-89");
        assert_eq!(format_laser_id("short"), "short");
    }

    #[test]
    fn address_short_forms() {
        let a = Address::parse("12#ซอยอารีย์ 1#แขวงพญาไท#เขตพญาไท#กรุงเทพมหานคร");
        assert_eq!(a.soi, "ซอยอารีย์ 1");
        assert_eq!(a.subdistrict, "แขวงพญาไท");
        assert_eq!(a.district, "เขตพญาไท");
        assert_eq!(a.province, "กรุงเทพมหานคร");
        let lone = Address::parse("12 ถนนสีลม กรุงเทพมหานคร");
        assert_eq!(lone.house_no, "12 ถนนสีลม กรุงเทพมหานคร");
        assert_eq!(lone.province, "");
    }
}
