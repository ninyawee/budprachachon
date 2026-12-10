//! The card's command set. Offsets and lengths come from the layout every
//! Thai ID card shares; none of it is published by the issuer.

pub(crate) const AID_IDENTITY: [u8; 8] = [0xA0, 0x00, 0x00, 0x00, 0x54, 0x48, 0x00, 0x01];
pub(crate) const AID_NHSO: [u8; 8] = [0xA0, 0x00, 0x00, 0x00, 0x54, 0x48, 0x00, 0x83];
pub(crate) const AID_CARD: [u8; 8] = [0xA0, 0x00, 0x00, 0x00, 0x84, 0x06, 0x00, 0x02];

/// One stretch of an applet's memory.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Field {
    pub what: &'static str,
    pub offset: u16,
    pub len: u8,
}

const fn field(what: &'static str, offset: u16, len: u8) -> Field {
    Field { what, offset, len }
}

pub(crate) const CID: Field = field("citizen ID", 0x0004, 13);
pub(crate) const NAME_TH: Field = field("Thai name", 0x0011, 100);
pub(crate) const NAME_EN: Field = field("English name", 0x0075, 100);
pub(crate) const BIRTH_DATE: Field = field("date of birth", 0x00D9, 8);
pub(crate) const GENDER: Field = field("gender", 0x00E1, 1);
pub(crate) const ISSUER: Field = field("issuer", 0x00F6, 100);
pub(crate) const ISSUE_DATE: Field = field("issue date", 0x0167, 8);
pub(crate) const EXPIRY_DATE: Field = field("expiry date", 0x016F, 8);
pub(crate) const ADDRESS: Field = field("address", 0x1579, 100);

pub(crate) const PHOTO_OFFSET: u16 = 0x017B;
pub(crate) const PHOTO_CHUNK: u8 = 0xFF;
pub(crate) const PHOTO_CHUNKS: usize = 20;

pub(crate) const NHSO_MAIN_INSCL: Field = field("main insurance class", 0x0004, 60);
pub(crate) const NHSO_SUB_INSCL: Field = field("sub insurance class", 0x0040, 100);
pub(crate) const NHSO_MAIN_HOSPITAL: Field = field("main hospital", 0x00A4, 80);
pub(crate) const NHSO_SUB_HOSPITAL: Field = field("sub hospital", 0x00F4, 80);
pub(crate) const NHSO_PAID_TYPE: Field = field("paid type", 0x0144, 1);
pub(crate) const NHSO_ISSUE_DATE: Field = field("NHSO issue date", 0x0145, 8);
pub(crate) const NHSO_EXPIRY_DATE: Field = field("NHSO expiry date", 0x014D, 8);
pub(crate) const NHSO_UPDATE_DATE: Field = field("NHSO update date", 0x0155, 8);
pub(crate) const NHSO_HOSPITAL_CHANGES: Field = field("hospital changes", 0x015D, 1);

/// Length asked for when reading the laser ID from the card applet.
pub(crate) const LASER_ID_LEN: u8 = 0x17;

pub(crate) fn select(aid: &[u8; 8]) -> Vec<u8> {
    let mut apdu = vec![0x00, 0xA4, 0x04, 0x00, 0x08];
    apdu.extend_from_slice(aid);
    apdu
}

pub(crate) fn read_binary(offset: u16, len: u8) -> [u8; 7] {
    let [hi, lo] = offset.to_be_bytes();
    [0x80, 0xB0, hi, lo, 0x02, 0x00, len]
}

pub(crate) fn laser_id() -> [u8; 5] {
    [0x80, 0x00, 0x00, 0x00, LASER_ID_LEN]
}

/// GET RESPONSE. Cards whose ATR starts `3B 67` want P2 = 1.
pub(crate) fn get_response(atr: &[u8], len: u8) -> [u8; 5] {
    let p2 = u8::from(atr.starts_with(&[0x3B, 0x67]));
    [0x00, 0xC0, 0x00, p2, len]
}
