/// Decodes TIS-620, the single-byte Thai encoding the card stores text in.
///
/// Bytes outside ASCII and the Thai block are dropped; padding (spaces and
/// NULs) around the text is trimmed.
pub fn decode(bytes: &[u8]) -> String {
    let text: String = bytes
        .iter()
        .filter_map(|&b| match b {
            0x20..=0x7E => Some(b as char),
            0xA1..=0xDA | 0xDF..=0xFB => char::from_u32(0x0E01 + (b - 0xA1) as u32),
            _ => None,
        })
        .collect();
    text.trim().to_owned()
}

#[cfg(any(test, feature = "mock"))]
pub(crate) fn encode(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c as u32 {
            cp @ 0x20..=0x7E => cp as u8,
            cp @ 0x0E01..=0x0E5B => (cp - 0x0E01) as u8 + 0xA1,
            _ => b'?',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_thai_and_trims_padding() {
        let mut raw = encode("นาย#สมชาย##ใจดี");
        raw.extend([0x20; 10]);
        raw.extend([0x00; 4]);
        assert_eq!(decode(&raw), "นาย#สมชาย##ใจดี");
    }

    #[test]
    fn known_bytes() {
        // ก = A1, ฮ = CE, ๙ = F9
        assert_eq!(decode(&[0xA1, 0xCE, 0xF9]), "กฮ๙");
    }
}
