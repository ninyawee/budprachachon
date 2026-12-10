use budprachachon::mock::MockCard;
use budprachachon::{Error, Gender, Reader, ThaiDate, Transport};

fn today() -> ThaiDate {
    ThaiDate::parse("25691210").unwrap()
}

#[test]
fn reads_every_printed_field() {
    let mut reader = Reader::new(MockCard::sample()).unwrap();
    let card = reader.read().unwrap();
    assert_eq!(card.cid.formatted(), "1-2345-67890-12-1");
    assert_eq!(card.name_th.to_string(), "นายสมชาย ใจดี");
    assert_eq!(card.name_en.to_string(), "Mr. Somchai Jaidee");
    assert_eq!(card.birth_date.iso(), "1995-01-15");
    assert_eq!(card.gender, Gender::Male);
    assert_eq!(card.issuer, "ท้องถิ่นเขตบางรัก/กรุงเทพมหานคร");
    assert_eq!(card.issue_date.to_string(), "10 มี.ค. 2565");
    assert_eq!(card.expiry_date.to_string(), "14 ม.ค. 2574");
    assert_eq!(card.address.subdistrict, "แขวงสีลม");
    assert_eq!(
        card.address.to_string(),
        "99/1 หมู่ที่ 4 ซอยสุขใจ ถนนเจริญกรุง แขวงสีลม เขตบางรัก กรุงเทพมหานคร"
    );
}

#[test]
fn photo_is_a_trimmed_jpeg_with_progress() {
    let mut reader = Reader::new(MockCard::sample()).unwrap();
    let mut steps = Vec::new();
    let jpeg = reader
        .read_photo(|done, total| steps.push((done, total)))
        .unwrap();
    assert_eq!(steps.len(), 20);
    assert_eq!(steps.last(), Some(&(20, 20)));
    assert_eq!(jpeg, include_bytes!("../assets/mock-photo.jpg"));
}

#[test]
fn lifetime_card_never_expires() {
    let card = MockCard::sample().with_expiry_date("99991231");
    let card = Reader::new(card).unwrap().read().unwrap();
    assert!(card.expiry_date.is_lifetime());
    assert!(!card.is_expired(today()));
}

#[test]
fn expired_card_and_unknown_birthday() {
    let card = MockCard::sample()
        .with_expiry_date("25600101")
        .with_birth_date("24900000");
    let card = Reader::new(card).unwrap().read().unwrap();
    assert!(card.is_expired(today()));
    assert_eq!(card.age(today()), 79);
    assert_eq!(card.birth_date.to_string(), "2490");
}

#[test]
fn bad_check_digit_is_refused() {
    let card = MockCard::sample().with_cid("1234567890123");
    let error = Reader::new(card).unwrap().read().unwrap_err();
    assert!(matches!(
        error,
        Error::Malformed {
            what: "citizen ID",
            ..
        }
    ));
}

#[test]
fn nhso_and_laser_id() {
    let mut reader = Reader::new(MockCard::sample().with_nhso()).unwrap();
    let nhso = reader.read_nhso().unwrap();
    assert_eq!(nhso.main_hospital, "รพ.เลิดสิน");
    assert!(nhso.expiry_date.unwrap().is_lifetime());
    assert_eq!(nhso.update_date, None);
    assert_eq!(reader.read_laser_id().unwrap(), "ME0123456789");
    // Going back to the identity applet still works.
    assert_eq!(reader.read().unwrap().cid.as_str(), "1234567890121");
}

#[test]
fn missing_nhso_applet_is_an_error_not_a_panic() {
    let mut reader = Reader::new(MockCard::sample()).unwrap();
    assert!(matches!(reader.read_nhso(), Err(Error::Status { .. })));
}

#[test]
fn card_pulled_mid_read() {
    let mut reader = Reader::new(MockCard::sample().removed_after(12)).unwrap();
    assert!(matches!(reader.read(), Err(Error::CardRemoved)));
}

#[test]
fn rides_out_resets_by_other_programs() {
    // Before the first select, between a read and its fetch, and twice mid-photo.
    let card = MockCard::sample().reset_before(&[0, 4, 30, 47]);
    let mut reader = Reader::new(card).unwrap();
    assert_eq!(reader.read().unwrap().name_en.last, "Jaidee");
    assert_eq!(reader.read_photo(|_, _| {}).unwrap().len(), 2373);
}

#[test]
fn endless_resets_give_up() {
    let card = MockCard::sample().reset_before(&[3; 20]);
    assert!(matches!(
        Reader::new(card).unwrap().read(),
        Err(Error::CardReset)
    ));
}

/// A card that is something else entirely, like a bank card.
struct OtherCard;

impl Transport for OtherCard {
    fn atr(&self) -> &[u8] {
        &[0x3B, 0x00]
    }
    fn transmit(&mut self, _: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(vec![0x6A, 0x82])
    }
}

#[test]
fn other_cards_are_recognised_as_not_thai_id() {
    assert!(matches!(Reader::new(OtherCard), Err(Error::NotThaiId)));
}

/// A T=1 style card that answers with data straight away, and one that
/// wants the fetch length corrected first.
struct Direct(MockCard, bool);

impl Transport for Direct {
    fn atr(&self) -> &[u8] {
        self.0.atr()
    }
    fn transmit(&mut self, apdu: &[u8]) -> Result<Vec<u8>, Error> {
        let first = self.0.transmit(apdu)?;
        match (first.as_slice(), apdu) {
            ([0x61, len], [0x80, ..]) if self.1 => self.0.transmit(&[0x00, 0xC0, 0x00, 0x00, *len]),
            _ => Ok(first),
        }
    }
}

#[test]
fn cards_that_answer_directly() {
    let mut reader = Reader::new(Direct(MockCard::sample(), true)).unwrap();
    assert_eq!(reader.read().unwrap().name_th.first, "สมชาย");
    assert_eq!(reader.read_photo(|_, _| {}).unwrap().len(), 2373);
}
