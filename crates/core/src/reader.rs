use crate::apdu::{self, Field};
use crate::{Address, Cid, Error, Gender, IdCard, Name, Nhso, ThaiDate, tis620};

/// The error type for transports that fail in their own way.
pub type TransportError = Box<dyn std::error::Error + Send + Sync + 'static>;

/// A connection to one card: PC/SC, a phone's USB host, NFC, or a simulation.
pub trait Transport {
    /// The card's Answer To Reset.
    fn atr(&self) -> &[u8];

    /// Sends one command APDU and returns the response, status word included.
    ///
    /// Return [`Error::CardReset`] when the card lost its state but is still
    /// there (another program reset it) and the connection is usable again;
    /// the reader then selects its applet afresh and repeats the command.
    fn transmit(&mut self, apdu: &[u8]) -> Result<Vec<u8>, Error>;
}

impl<T: Transport + ?Sized> Transport for Box<T> {
    fn atr(&self) -> &[u8] {
        (**self).atr()
    }
    fn transmit(&mut self, apdu: &[u8]) -> Result<Vec<u8>, Error> {
        (**self).transmit(apdu)
    }
}

/// Reads a Thai national ID card over a [`Transport`].
pub struct Reader<T> {
    transport: T,
    selected: [u8; 8],
}

/// How many times in a row a reset by another program is ridden out.
const RESET_RETRIES: usize = 5;

impl<T: Transport> Reader<T> {
    /// Takes a connected card and checks that it is a Thai ID card.
    pub fn new(transport: T) -> Result<Self, Error> {
        let mut reader = Self {
            transport,
            selected: apdu::AID_IDENTITY,
        };
        reader.select(&apdu::AID_IDENTITY, Error::NotThaiId)?;
        Ok(reader)
    }

    pub fn into_transport(self) -> T {
        self.transport
    }

    /// Reads everything printed on the card except the photo.
    pub fn read(&mut self) -> Result<IdCard, Error> {
        self.select(&apdu::AID_IDENTITY, Error::NotThaiId)?;
        let cid = self.text(apdu::CID)?;
        Ok(IdCard {
            cid: Cid::parse(&cid).ok_or(Error::Malformed {
                what: apdu::CID.what,
                value: cid,
            })?,
            name_th: Name::parse(&self.text(apdu::NAME_TH)?),
            name_en: Name::parse(&self.text(apdu::NAME_EN)?),
            birth_date: self.date(apdu::BIRTH_DATE)?,
            gender: {
                let raw = self.text(apdu::GENDER)?;
                Gender::parse(&raw).ok_or(Error::Malformed {
                    what: apdu::GENDER.what,
                    value: raw,
                })?
            },
            issuer: self.text(apdu::ISSUER)?,
            issue_date: self.date(apdu::ISSUE_DATE)?,
            expiry_date: self.date(apdu::EXPIRY_DATE)?,
            address: Address::parse(&self.text(apdu::ADDRESS)?),
        })
    }

    /// Reads the holder's photo as JPEG bytes. This is twenty round trips,
    /// about two seconds on most readers; `progress` gets `(done, total)`
    /// after each.
    pub fn read_photo(&mut self, mut progress: impl FnMut(usize, usize)) -> Result<Vec<u8>, Error> {
        self.select(&apdu::AID_IDENTITY, Error::NotThaiId)?;
        let chunk = apdu::PHOTO_CHUNK;
        let mut jpeg = Vec::with_capacity(apdu::PHOTO_CHUNKS * chunk as usize);
        for i in 0..apdu::PHOTO_CHUNKS {
            let offset = apdu::PHOTO_OFFSET + i as u16 * chunk as u16;
            jpeg.extend(self.exchange("photo", &apdu::read_binary(offset, chunk), chunk)?);
            progress(i + 1, apdu::PHOTO_CHUNKS);
        }
        // The photo area is padded past the JPEG's end-of-image marker.
        match jpeg.windows(2).rposition(|w| w == [0xFF, 0xD9]) {
            Some(end) if jpeg.starts_with(&[0xFF, 0xD8]) => jpeg.truncate(end + 2),
            _ => {
                return Err(Error::Malformed {
                    what: "photo",
                    value: "not a JPEG".into(),
                });
            }
        }
        Ok(jpeg)
    }

    /// Reads health coverage data from the NHSO applet.
    pub fn read_nhso(&mut self) -> Result<Nhso, Error> {
        self.select(&apdu::AID_NHSO, status_error("NHSO data"))?;
        let nhso = Nhso {
            main_inscl: self.text(apdu::NHSO_MAIN_INSCL)?,
            sub_inscl: self.text(apdu::NHSO_SUB_INSCL)?,
            main_hospital: self.text(apdu::NHSO_MAIN_HOSPITAL)?,
            sub_hospital: self.text(apdu::NHSO_SUB_HOSPITAL)?,
            paid_type: self.text(apdu::NHSO_PAID_TYPE)?,
            issue_date: ThaiDate::parse(&self.text(apdu::NHSO_ISSUE_DATE)?),
            expiry_date: ThaiDate::parse(&self.text(apdu::NHSO_EXPIRY_DATE)?),
            update_date: ThaiDate::parse(&self.text(apdu::NHSO_UPDATE_DATE)?),
            hospital_changes: self.text(apdu::NHSO_HOSPITAL_CHANGES)?,
        };
        Ok(nhso)
    }

    /// Reads the laser ID, the code engraved on the back of the card
    /// (`ME0-1234567-89`), without its dashes.
    pub fn read_laser_id(&mut self) -> Result<String, Error> {
        self.select(&apdu::AID_CARD, status_error("laser ID"))?;
        let raw = self.exchange("laser ID", &apdu::laser_id(), 0)?;
        Ok(tis620::decode(&raw))
    }

    fn text(&mut self, field: Field) -> Result<String, Error> {
        let apdu = apdu::read_binary(field.offset, field.len);
        Ok(tis620::decode(
            &self.exchange(field.what, &apdu, field.len)?,
        ))
    }

    fn date(&mut self, field: Field) -> Result<ThaiDate, Error> {
        let raw = self.text(field)?;
        ThaiDate::parse(&raw).ok_or(Error::Malformed {
            what: field.what,
            value: raw,
        })
    }

    fn select(&mut self, aid: &[u8; 8], on_refusal: Error) -> Result<(), Error> {
        let mut resets = 0;
        loop {
            match self.transport.transmit(&apdu::select(aid)) {
                Err(Error::CardReset) if resets < RESET_RETRIES => resets += 1,
                Err(error) => return Err(error),
                Ok(response) => {
                    return match status(&response) {
                        Some((0x90, 0x00)) | Some((0x61, _)) => {
                            self.selected = *aid;
                            Ok(())
                        }
                        _ => Err(on_refusal),
                    };
                }
            }
        }
    }

    /// Runs a command to its data, starting over from a freshly selected
    /// applet whenever another program resets the card underneath.
    fn exchange(&mut self, what: &'static str, command: &[u8], len: u8) -> Result<Vec<u8>, Error> {
        let mut resets = 0;
        loop {
            match self.exchange_once(what, command, len) {
                Err(Error::CardReset) if resets < RESET_RETRIES => {
                    resets += 1;
                    let aid = self.selected;
                    self.select(&aid, Error::CardRemoved)?;
                }
                result => return result,
            }
        }
    }

    /// Sends a command and follows the card's `61 xx` (fetch the answer) and
    /// `6C xx` (ask again with this length) replies until data arrives.
    /// `len` is the length to fetch; 0 means whatever the card offers.
    fn exchange_once(
        &mut self,
        what: &'static str,
        command: &[u8],
        len: u8,
    ) -> Result<Vec<u8>, Error> {
        let mut command = command.to_vec();
        for _ in 0..4 {
            let mut response = self.transport.transmit(&command)?;
            let (sw1, sw2) = status(&response).ok_or(Error::Status {
                what,
                sw1: 0,
                sw2: 0,
            })?;
            match (sw1, sw2) {
                (0x90, 0x00) => {
                    response.truncate(response.len() - 2);
                    return Ok(response);
                }
                (0x61, offered) => {
                    let len = if len == 0 { offered } else { len };
                    command = apdu::get_response(self.transport.atr(), len).to_vec();
                }
                (0x6C, wanted) => *command.last_mut().expect("commands are never empty") = wanted,
                _ => return Err(Error::Status { what, sw1, sw2 }),
            }
        }
        Err(Error::Status {
            what,
            sw1: 0x61,
            sw2: 0x00,
        })
    }
}

fn status(response: &[u8]) -> Option<(u8, u8)> {
    match response {
        [.., sw1, sw2] => Some((*sw1, *sw2)),
        _ => None,
    }
}

fn status_error(what: &'static str) -> Error {
    Error::Status {
        what,
        sw1: 0x6A,
        sw2: 0x82,
    }
}
