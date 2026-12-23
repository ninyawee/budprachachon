use crate::{Cid, District, Province};

/// What the 13 digits of a citizen ID say, from [`Cid::meaning`].
///
/// They tell how and where the *number* was given, and little about the
/// person:
///
/// - **Not nationality.** The first digit says how the number was given. It
///   does not prove that the holder is Thai, or is not.
/// - **Not place of birth, nor home.** The place is the registration office
///   that gave the number. Numbers were first given in 1984, to people already
///   in a house register wherever they lived then. Provinces have been split
///   since, so an old number can carry the old province. And municipalities
///   have registration offices with codes of their own, which are no
///   district's code.
///
/// The layout follows clause 152 of the Central Registration Office's
/// regulation on civil registration, B.E. 2535 (Royal Gazette vol. 125,
/// special part 180 ง, 26 November 2008). Numbers that start with `00` are laid
/// out in another way, so all but the kind and the check digit is `None` there.
/// They are for foreign workers and their children, under clause 6 of the office's
/// [2018 regulation](https://www.bora.dopa.go.th/wp-content/uploads/2022/01/rules61.pdf).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Meaning {
    /// Digit 1: how the number was given. `None` for 9, which has no known
    /// meaning.
    pub kind: Option<NumberKind>,
    /// Digits 2 to 5: the code of the registration office that gave the
    /// number.
    pub office: Option<String>,
    /// The province in the office's code. `None` when there is no such
    /// province.
    pub province: Option<Province>,
    /// The district whose code the office has. `None` when the code is not a
    /// district's, as with a municipality's office. Check
    /// [`old`](District::old): the code may be from before a province was split.
    pub district: Option<District>,
    /// Digits 6 to 12: a running number, within the kind and the office.
    pub serial: Option<String>,
    /// Digit 13, worked out from the other twelve to catch typing mistakes.
    pub check_digit: u8,
}

/// The first digit of a citizen ID: how its number was given.
///
/// This does not prove nationality. People change nationality, and most kinds
/// hold both Thai and non-Thai people; see
/// [`may_be_non_thai`](NumberKind::may_be_non_thai).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum NumberKind {
    /// 0: people without civil registration status, and foreigners kept on a
    /// separate record. Some of them have a nationality not yet proven, so this
    /// does not mean "foreigner".
    NoCivilStatus,
    /// 1: Thai by birth from 1 January 1984, with the birth reported in time.
    BirthReportedInTime,
    /// 2: Thai by birth from 1 January 1984, with the birth reported late.
    BirthReportedLate,
    /// 3: Thai people, and foreigners with an alien registration certificate,
    /// already in a house register when numbers were first given, up to
    /// 31 May 1984.
    AlreadyRegistered,
    /// 4: the same people as kind 3, who moved into a house register between
    /// 1 January and 31 May 1984 before they had a number.
    MovedBeforeNumbered,
    /// 5: the same people as kind 3, added to a house register later with
    /// approval, for example because the survey missed them.
    AddedLater,
    /// 6: foreigners who entered for a limited time, or unlawfully.
    TemporaryOrUnlawfulEntry,
    /// 7: children of foreigners, born in Thailand. The regulation names the
    /// children of kind 6.
    ChildOfForeigner,
    /// 8: foreigners with permanent residence, and people who were granted
    /// Thai nationality.
    ResidentOrNaturalised,
}

impl NumberKind {
    fn from_digit(digit: u8) -> Option<Self> {
        Some(match digit {
            0 => Self::NoCivilStatus,
            1 => Self::BirthReportedInTime,
            2 => Self::BirthReportedLate,
            3 => Self::AlreadyRegistered,
            4 => Self::MovedBeforeNumbered,
            5 => Self::AddedLater,
            6 => Self::TemporaryOrUnlawfulEntry,
            7 => Self::ChildOfForeigner,
            8 => Self::ResidentOrNaturalised,
            _ => return None,
        })
    }

    /// The digit itself, 0 to 8.
    pub fn digit(&self) -> u8 {
        *self as u8
    }

    /// Who gets this kind of number, in Thai.
    pub fn thai(&self) -> &'static str {
        match self {
            Self::NoCivilStatus => "คนที่ยังไม่มีสถานะทางทะเบียน หรือคนต่างด้าวที่ทำทะเบียนประวัติไว้",
            Self::BirthReportedInTime => "คนไทยโดยการเกิด แจ้งเกิดทันกำหนด (ตั้งแต่ 1 ม.ค. 2527)",
            Self::BirthReportedLate => "คนไทยโดยการเกิด แจ้งเกิดช้ากว่ากำหนด (ตั้งแต่ 1 ม.ค. 2527)",
            Self::AlreadyRegistered => "ตอนเริ่มให้เลข มีชื่อในทะเบียนบ้านอยู่แล้ว (ถึง 31 พ.ค. 2527)",
            Self::MovedBeforeNumbered => {
                "ย้ายเข้าทะเบียนบ้านช่วงเริ่มให้เลข ขณะยังไม่มีเลข (1 ม.ค. - 31 พ.ค. 2527)"
            }
            Self::AddedLater => "เพิ่มชื่อในทะเบียนบ้านภายหลัง โดยได้รับอนุมัติ",
            Self::TemporaryOrUnlawfulEntry => "คนต่างด้าวที่เข้ามาชั่วคราว หรือเข้าเมืองโดยไม่ถูกกฎหมาย",
            Self::ChildOfForeigner => "ลูกที่เกิดในไทยของคนต่างด้าว",
            Self::ResidentOrNaturalised => "คนต่างด้าวที่มีถิ่นที่อยู่ถาวร หรือคนที่ได้รับสัญชาติไทยภายหลัง",
        }
    }

    /// Who gets this kind of number, in English.
    pub fn english(&self) -> &'static str {
        match self {
            Self::NoCivilStatus => {
                "No civil registration status yet, or a foreigner on a separate record"
            }
            Self::BirthReportedInTime => {
                "Thai by birth, birth reported in time (from 1 January 1984)"
            }
            Self::BirthReportedLate => "Thai by birth, birth reported late (from 1 January 1984)",
            Self::AlreadyRegistered => {
                "Already in a house register when numbers were first given (up to 31 May 1984)"
            }
            Self::MovedBeforeNumbered => {
                "Moved into a house register before having a number (1 January to 31 May 1984)"
            }
            Self::AddedLater => "Added to a house register later, with approval",
            Self::TemporaryOrUnlawfulEntry => {
                "Foreigner who entered for a limited time, or unlawfully"
            }
            Self::ChildOfForeigner => "Child of a foreigner, born in Thailand",
            Self::ResidentOrNaturalised => {
                "Foreigner with permanent residence, or someone later granted Thai nationality"
            }
        }
    }

    /// Whether the rules give this kind of number to non-Thai people too.
    ///
    /// `true` does not mean the holder is a foreigner. `false` means only that
    /// the kind is for people who were Thai at birth, not that the holder is
    /// Thai today.
    pub fn may_be_non_thai(&self) -> bool {
        !matches!(self, Self::BirthReportedInTime | Self::BirthReportedLate)
    }
}

impl Cid {
    /// What the digits say: how the number was given, and by which
    /// registration office. It proves neither nationality nor place of birth;
    /// see [`Meaning`].
    ///
    /// ```
    /// let cid = budprachachon::Cid::parse("3-1009-00123-45-5").unwrap();
    /// let meaning = cid.meaning();
    /// assert_eq!(meaning.kind.unwrap().digit(), 3);
    /// assert_eq!(meaning.province.unwrap().name_en, "Bangkok");
    /// assert_eq!(meaning.district.unwrap().name_th, "พระโขนง");
    /// ```
    pub fn meaning(&self) -> Meaning {
        let digits = self.as_str();
        let value = |at: usize| digits.as_bytes()[at] - b'0';
        // The regulation's layout does not hold for numbers that start with 00.
        let laid_out = !digits.starts_with("00");
        let office = laid_out.then(|| &digits[1..5]);
        Meaning {
            kind: NumberKind::from_digit(value(0)),
            office: office.map(str::to_owned),
            province: office.and_then(|code| Province::by_code(&code[..2])),
            district: office.and_then(District::by_code),
            serial: laid_out.then(|| digits[5..12].to_owned()),
            check_digit: value(12),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The meaning of twelve invented digits, with their check digit added.
    fn meaning(twelve: &str) -> Meaning {
        (0..10)
            .find_map(|check| Cid::parse(&format!("{twelve}{check}")))
            .unwrap()
            .meaning()
    }

    #[test]
    fn every_first_digit() {
        for digit in 0..=8 {
            let kind = meaning(&format!("{digit}10040000000")).kind.unwrap();
            assert_eq!(kind.digit(), digit);
            assert_eq!(kind.may_be_non_thai(), !matches!(digit, 1 | 2));
            assert!(!kind.thai().is_empty() && kind.english().is_ascii());
        }
        assert_eq!(meaning("910040000000").kind, None);
    }

    #[test]
    fn a_district_office() {
        let m = meaning("350010012345");
        assert_eq!(m.kind, Some(NumberKind::AlreadyRegistered));
        assert_eq!(m.office.as_deref(), Some("5001"));
        assert_eq!(m.province.unwrap().name_th, "เชียงใหม่");
        assert_eq!(m.district.unwrap().name_th, "เมืองเชียงใหม่");
        assert_eq!(m.serial.as_deref(), Some("0012345"));
    }

    #[test]
    fn check_digit() {
        assert_eq!(
            Cid::parse("3100900123455").unwrap().meaning().check_digit,
            5
        );
    }

    #[test]
    fn an_office_that_is_not_a_district() {
        // 5099 is the office of Chiang Mai's city municipality.
        let m = meaning("150990000000");
        assert_eq!(m.office.as_deref(), Some("5099"));
        assert_eq!(m.province.unwrap().code, "50");
        assert_eq!(m.district, None);
    }

    #[test]
    fn a_code_from_before_a_split() {
        // สระแก้ว was a district of ปราจีนบุรี before it became a province.
        let m = meaning("325040000000");
        assert_eq!(m.province.unwrap().name_th, "ปราจีนบุรี");
        let district = m.district.unwrap();
        assert_eq!((district.name_th, district.old), ("สระแก้ว", true));
    }

    #[test]
    fn unknown_province() {
        let m = meaning("128010000000");
        assert_eq!(m.office.as_deref(), Some("2801"));
        assert_eq!((m.province, m.district), (None, None));
    }

    #[test]
    fn numbers_starting_with_00_name_no_office() {
        // Read as usual, digits 2 to 5 would be 0100, and 3 to 6 are 1004.
        let m = meaning("001004000000");
        assert_eq!(m.kind, Some(NumberKind::NoCivilStatus));
        assert_eq!((m.office, m.serial), (None, None));
        assert_eq!((m.province, m.district), (None, None));
        // Other numbers of kind 0 keep the usual layout.
        assert_eq!(meaning("010040000000").district.unwrap().code, "1004");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn meaning_goes_both_ways() {
        // A district, an old code, no district, no province, 00, and no kind.
        for twelve in [
            "350010012345",
            "325040000000",
            "150990000000",
            "128010000000",
            "001004000000",
            "910040000000",
        ] {
            let meaning = meaning(twelve);
            let json = serde_json::to_string(&meaning).unwrap();
            assert_eq!(serde_json::from_str::<Meaning>(&json).unwrap(), meaning);
        }
    }
}
