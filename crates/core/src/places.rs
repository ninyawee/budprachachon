use crate::Address;

mod data;

/// One of Thailand's 77 provinces.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Province {
    /// Two digits: `50`.
    pub code: &'static str,
    /// Without จังหวัด: `เชียงใหม่`.
    pub name_th: &'static str,
    /// `Chiang Mai`
    pub name_en: &'static str,
}

impl Province {
    /// All 77, in code order.
    pub fn all() -> &'static [Province] {
        data::PROVINCES
    }

    /// Looks up a two-digit code.
    pub fn by_code(code: &str) -> Option<Self> {
        find(data::PROVINCES, code, |p| p.code)
    }
}

/// A district: an อำเภอ, or a เขต of Bangkok.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct District {
    /// Four digits, the first two being the province: `5001`.
    pub code: &'static str,
    /// Without อำเภอ or เขต: `เมืองเชียงใหม่`.
    pub name_th: &'static str,
    /// `Mueang Chiang Mai`
    pub name_en: &'static str,
    /// True for a code given up when the province was split. The district
    /// has another code today, in another province.
    pub old: bool,
}

impl District {
    /// Today's 928 districts, in code order. Old codes are left out; only
    /// [`District::by_code`] finds them.
    pub fn all() -> &'static [District] {
        data::DISTRICTS
    }

    /// Looks up a four-digit code, today's or [old](District::old). `None`
    /// for anything else, such as the code of a municipality's office.
    pub fn by_code(code: &str) -> Option<Self> {
        find(data::DISTRICTS, code, |d| d.code)
            .or_else(|| find(data::OLD_DISTRICTS, code, |d| d.code))
    }
}

fn find<T: Copy>(sorted: &[T], code: &str, of: fn(&T) -> &'static str) -> Option<T> {
    let at = sorted.binary_search_by(|place| of(place).cmp(code)).ok()?;
    Some(sorted[at])
}

/// A place is read back by its code alone; the names come from the table.
/// Written by hand because derive cannot fill `&'static str` fields.
#[cfg(feature = "serde")]
mod read_back {
    use serde::de::{Deserialize, Deserializer, Error};

    use super::{District, Province};

    #[derive(serde::Deserialize)]
    struct Code {
        code: String,
    }

    impl<'de> Deserialize<'de> for Province {
        fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
            let Code { code } = Code::deserialize(from)?;
            Province::by_code(&code).ok_or_else(|| D::Error::custom("not a province code"))
        }
    }

    impl<'de> Deserialize<'de> for District {
        fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
            let Code { code } = Code::deserialize(from)?;
            District::by_code(&code).ok_or_else(|| D::Error::custom("not a district code"))
        }
    }
}

/// Codes for the address on the card. Names must match today's official ones
/// exactly, apart from the label word and `เมือง` alone for the capital
/// district; anything else gives `None`.
impl Address {
    /// The province of this address.
    pub fn find_province(&self) -> Option<Province> {
        let name = without_label(&self.province, &["จังหวัด"]);
        data::PROVINCES.iter().find(|p| p.name_th == name).copied()
    }

    /// The district of this address. `อำเภอเมือง` alone is the province's
    /// capital district.
    pub fn find_district(&self) -> Option<District> {
        let province = self.find_province()?;
        let name = without_label(&self.district, &["อำเภอ", "เขต"]);
        data::DISTRICTS
            .iter()
            .filter(|d| d.code.starts_with(province.code))
            .find(|d| {
                d.name_th == name
                    || name == "เมือง" && d.name_th.strip_prefix(name) == Some(province.name_th)
            })
            .copied()
    }
}

fn without_label<'a>(text: &'a str, labels: &[&str]) -> &'a str {
    let text = text.trim();
    labels
        .iter()
        .find_map(|label| text.strip_prefix(label))
        .map_or(text, str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_whole_and_sorted() {
        assert_eq!(Province::all().len(), 77);
        assert_eq!(District::all().len(), 928);
        assert_eq!(data::OLD_DISTRICTS.len(), 26);
        assert!(Province::all().is_sorted_by(|a, b| a.code < b.code));
        assert!(District::all().is_sorted_by(|a, b| a.code < b.code));
        assert!(data::OLD_DISTRICTS.is_sorted_by(|a, b| a.code < b.code));
        for p in Province::all() {
            assert!(p.code.len() == 2 && !p.name_th.is_empty() && !p.name_en.is_empty());
            assert_eq!(Province::by_code(p.code), Some(*p));
            assert!(District::all().iter().any(|d| d.code.starts_with(p.code)));
        }
        for d in District::all().iter().chain(data::OLD_DISTRICTS) {
            assert!(d.code.len() == 4 && !d.name_th.is_empty() && !d.name_en.is_empty());
            // Also shows that no old code is in use today.
            assert_eq!(District::by_code(d.code), Some(*d));
            assert!(Province::by_code(&d.code[..2]).is_some());
        }
    }

    #[test]
    fn lookup_by_code() {
        assert_eq!(Province::by_code("50").unwrap().name_en, "Chiang Mai");
        assert_eq!(District::by_code("1004").unwrap().name_th, "บางรัก");
        assert!(!District::by_code("2701").unwrap().old);
        let old = District::by_code("2504").unwrap();
        assert_eq!((old.name_th, old.old), ("สระแก้ว", true));
        for code in ["", "00", "28", "5", "501", "ก"] {
            assert_eq!(Province::by_code(code), None);
        }
        for code in ["", "0000", "1099", "3899", "50", "50010"] {
            assert_eq!(District::by_code(code), None);
        }
    }

    fn codes(district: &str, province: &str) -> (Option<&'static str>, Option<&'static str>) {
        let address = Address {
            district: district.into(),
            province: province.into(),
            ..Default::default()
        };
        (
            address.find_province().map(|p| p.code),
            address.find_district().map(|d| d.code),
        )
    }

    #[test]
    fn every_district_is_found_by_its_name() {
        for d in District::all() {
            let province = Province::by_code(&d.code[..2]).unwrap();
            for label in ["", "อำเภอ", "เขต"] {
                assert_eq!(
                    codes(&format!("{label}{}", d.name_th), province.name_th),
                    (Some(province.code), Some(d.code))
                );
            }
        }
    }

    #[test]
    fn address_names() {
        assert_eq!(
            codes("เขตบางรัก", "กรุงเทพมหานคร"),
            (Some("10"), Some("1004"))
        );
        assert_eq!(
            codes("อำเภอเมือง", "จังหวัดเชียงใหม่"),
            (Some("50"), Some("5001"))
        );
        assert_eq!(
            codes(" อำเภอ เมืองเชียงใหม่ ", "จังหวัด เชียงใหม่"),
            (Some("50"), Some("5001"))
        );
        // A district that has เมือง in its own name.
        assert_eq!(
            codes("อำเภอเมืองปาน", "จังหวัดลำปาง"),
            (Some("52"), Some("5213"))
        );
    }

    #[test]
    fn unsure_addresses_give_nothing() {
        // Neither province has a district called เมือง.
        assert_eq!(codes("อำเภอเมือง", "จังหวัดพระนครศรีอยุธยา"), (Some("14"), None));
        assert_eq!(codes("เขตเมือง", "กรุงเทพมหานคร"), (Some("10"), None));
        // An address from before บึงกาฬ became a province.
        assert_eq!(codes("อำเภอบึงกาฬ", "จังหวัดหนองคาย"), (Some("43"), None));
        assert_eq!(codes("อำเภอเชียงดา", "จังหวัดเชียงใหม่"), (Some("50"), None));
        assert_eq!(codes("อำเภอ", "จังหวัดเชียงใหม่"), (Some("50"), None));
        assert_eq!(codes("เขตบางรัก", "กทม."), (None, None));
        assert_eq!(codes("เขตบางรัก", ""), (None, None));
        assert_eq!(codes("", ""), (None, None));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn places_are_read_back_by_code() {
        use serde::Deserialize;
        use serde::de::value::{Error, MapDeserializer};
        // Names in the input do not matter; the table has them.
        let raw =
            |code| MapDeserializer::<_, Error>::new([("code", code), ("name_en", "?")].into_iter());
        assert_eq!(
            Province::deserialize(raw("50")).ok(),
            Province::by_code("50")
        );
        assert_eq!(
            District::deserialize(raw("2504")).ok(),
            District::by_code("2504")
        );
        assert!(Province::deserialize(raw("28")).is_err());
        assert!(District::deserialize(raw("5099")).is_err());
    }
}
