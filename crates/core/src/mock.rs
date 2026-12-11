//! A simulated card, for tests and demos without hardware.

use crate::apdu::{self, Field};
use crate::{Error, Transport, tis620};

/// A [`Transport`] that answers like a real Thai ID card.
///
/// [`MockCard::sample`] holds an invented person. Use the `with_*` methods to
/// change fields and to rehearse failures.
#[derive(Debug, Clone)]
pub struct MockCard {
    atr: Vec<u8>,
    identity: Vec<u8>,
    nhso: Option<Vec<u8>>,
    laser_id: Option<String>,
    selected: Option<[u8; 8]>,
    pending: Vec<u8>,
    transmits_left: Option<usize>,
    resets_at: Vec<usize>,
    transmits: usize,
}

const SAMPLE_PHOTO: &[u8] = include_bytes!("../assets/mock-photo.jpg");

impl MockCard {
    /// A card for นายสมชาย ใจดี, an invented person.
    pub fn sample() -> Self {
        let mut card = Self {
            atr: vec![
                0x3B, 0x79, 0x18, 0x00, 0x00, 0x54, 0x48, 0x20, 0x4E, 0x49, 0x44, 0x20, 0x31,
            ],
            identity: vec![0x20; apdu::ADDRESS.offset as usize + apdu::ADDRESS.len as usize],
            nhso: None,
            laser_id: Some("ME0123456789".into()),
            selected: None,
            pending: Vec::new(),
            transmits_left: None,
            resets_at: Vec::new(),
            transmits: 0,
        };
        card.set(apdu::CID, "1234567890121");
        card.set(apdu::NAME_TH, "นาย#สมชาย##ใจดี");
        card.set(apdu::NAME_EN, "Mr.#Somchai##Jaidee");
        card.set(apdu::BIRTH_DATE, "25380115");
        card.set(apdu::GENDER, "1");
        card.set(apdu::ISSUER, "ท้องถิ่นเขตบางรัก/กรุงเทพมหานคร");
        card.set(apdu::ISSUE_DATE, "25650310");
        card.set(apdu::EXPIRY_DATE, "25740114");
        card.set(
            apdu::ADDRESS,
            "99/1#หมู่ที่ 4##ซอยสุขใจ#ถนนเจริญกรุง#แขวงสีลม#เขตบางรัก#กรุงเทพมหานคร",
        );
        card.with_photo(SAMPLE_PHOTO)
    }

    pub fn with_cid(mut self, cid: &str) -> Self {
        self.set(apdu::CID, cid);
        self
    }

    /// `prefix#first#middle#last`
    pub fn with_name_th(mut self, raw: &str) -> Self {
        self.set(apdu::NAME_TH, raw);
        self
    }

    /// `prefix#first#middle#last`
    pub fn with_name_en(mut self, raw: &str) -> Self {
        self.set(apdu::NAME_EN, raw);
        self
    }

    /// `1` male, `2` female.
    pub fn with_gender(mut self, raw: &str) -> Self {
        self.set(apdu::GENDER, raw);
        self
    }

    /// `YYYYMMDD`, Buddhist Era.
    pub fn with_birth_date(mut self, raw: &str) -> Self {
        self.set(apdu::BIRTH_DATE, raw);
        self
    }

    /// `YYYYMMDD`, Buddhist Era. `99991231` makes a lifetime card.
    pub fn with_expiry_date(mut self, raw: &str) -> Self {
        self.set(apdu::EXPIRY_DATE, raw);
        self
    }

    pub fn with_address(mut self, raw: &str) -> Self {
        self.set(apdu::ADDRESS, raw);
        self
    }

    /// Replaces the photo. At most 5,100 bytes fit on a card.
    pub fn with_photo(mut self, jpeg: &[u8]) -> Self {
        let start = apdu::PHOTO_OFFSET as usize;
        let room = apdu::PHOTO_CHUNKS * apdu::PHOTO_CHUNK as usize;
        assert!(jpeg.len() <= room, "photo does not fit on a card");
        self.identity[start..start + room].fill(0x20);
        self.identity[start..start + jpeg.len()].copy_from_slice(jpeg);
        self
    }

    /// Fills the NHSO applet, which a sample card otherwise lacks.
    pub fn with_nhso(mut self) -> Self {
        let mut image = vec![0x20; 0x015E];
        write(
            &mut image,
            apdu::NHSO_MAIN_INSCL,
            "(UCS) สิทธิหลักประกันสุขภาพแห่งชาติ",
        );
        write(&mut image, apdu::NHSO_MAIN_HOSPITAL, "รพ.เลิดสิน");
        write(&mut image, apdu::NHSO_PAID_TYPE, "1");
        write(&mut image, apdu::NHSO_ISSUE_DATE, "25650310");
        write(&mut image, apdu::NHSO_EXPIRY_DATE, "99991231");
        self.nhso = Some(image);
        self
    }

    /// Pulls the card out after this many exchanges.
    pub fn removed_after(mut self, transmits: usize) -> Self {
        self.transmits_left = Some(transmits);
        self
    }

    /// Has another program reset the card just before each of these
    /// exchanges (counted from 0), as a GnuPG daemon polling the reader does.
    pub fn reset_before(mut self, transmits: &[usize]) -> Self {
        self.resets_at = transmits.to_vec();
        self
    }

    fn set(&mut self, field: Field, text: &str) {
        write(&mut self.identity, field, text);
    }
}

fn write(image: &mut [u8], field: Field, text: &str) {
    let slot = &mut image[field.offset as usize..][..field.len as usize];
    let bytes = tis620::encode(text);
    assert!(bytes.len() <= slot.len(), "{} does not fit", field.what);
    slot.fill(0x20);
    slot[..bytes.len()].copy_from_slice(&bytes);
}

const OK: [u8; 2] = [0x90, 0x00];
const NOT_FOUND: [u8; 2] = [0x6A, 0x82];

impl Transport for MockCard {
    fn atr(&self) -> &[u8] {
        &self.atr
    }

    fn transmit(&mut self, command: &[u8]) -> Result<Vec<u8>, Error> {
        if let Some(left) = &mut self.transmits_left {
            if *left == 0 {
                return Err(Error::CardRemoved);
            }
            *left -= 1;
        }
        if let Some(at) = self.resets_at.iter().position(|&at| at == self.transmits) {
            self.resets_at.remove(at);
            self.selected = None;
            self.pending.clear();
            return Err(Error::CardReset);
        }
        self.transmits += 1;
        let response = match *command {
            [0x00, 0xA4, 0x04, 0x00, 0x08, ref aid @ ..] => {
                let known = aid == apdu::AID_IDENTITY
                    || (aid == apdu::AID_NHSO && self.nhso.is_some())
                    || (aid == apdu::AID_CARD && self.laser_id.is_some());
                self.selected = known.then(|| aid.try_into().expect("matched eight bytes"));
                if known {
                    vec![0x61, 0x0A]
                } else {
                    NOT_FOUND.to_vec()
                }
            }
            [0x80, 0xB0, hi, lo, 0x02, 0x00, len] => {
                let image = match self.selected {
                    Some(apdu::AID_IDENTITY) => Some(&self.identity),
                    Some(apdu::AID_NHSO) => self.nhso.as_ref(),
                    _ => None,
                };
                let start = u16::from_be_bytes([hi, lo]) as usize;
                match image.and_then(|image| image.get(start..start + len as usize)) {
                    Some(data) => {
                        self.pending = data.to_vec();
                        vec![0x61, len]
                    }
                    None => NOT_FOUND.to_vec(),
                }
            }
            [0x80, 0x00, 0x00, 0x00, _] if self.selected == Some(apdu::AID_CARD) => {
                self.pending = self.laser_id.clone().unwrap_or_default().into_bytes();
                vec![0x61, self.pending.len() as u8]
            }
            [0x00, 0xC0, 0x00, _, len] if self.pending.len() == len as usize => {
                let mut data = std::mem::take(&mut self.pending);
                data.extend(OK);
                data
            }
            [0x00, 0xC0, 0x00, _, _] => vec![0x6C, self.pending.len() as u8],
            _ => vec![0x6D, 0x00],
        };
        Ok(response)
    }
}
