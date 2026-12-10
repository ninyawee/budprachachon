//! Reads the Thai ID card in the first reader that has one.
//!
//!     cargo run --example read            # print the fields
//!     cargo run --example read photo.jpg  # and save the photo

use std::time::{SystemTime, UNIX_EPOCH};

use budprachachon::{Error, ThaiDate};

fn main() -> Result<(), Error> {
    let mut reader = budprachachon::pcsc::open(None)?;
    let card = reader.read()?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let today = ThaiDate::from_unix_seconds(now as i64);
    println!("เลขประจำตัว   {}", card.cid.formatted());
    println!("ชื่อ           {}", card.name_th);
    println!("Name          {}", card.name_en);
    println!(
        "เกิด           {} (อายุ {} ปี)",
        card.birth_date,
        card.age(today)
    );
    println!("เพศ           {}", card.gender.thai());
    println!("ที่อยู่          {}", card.address);
    println!("ออกบัตร        {} โดย {}", card.issue_date, card.issuer);
    println!(
        "หมดอายุ       {}{}",
        card.expiry_date,
        if card.is_expired(today) {
            " (หมดอายุแล้ว)"
        } else {
            ""
        }
    );
    if let Some(path) = std::env::args().nth(1) {
        let jpeg = reader.read_photo(|done, total| eprint!("\rรูป {done}/{total}"))?;
        eprintln!();
        std::fs::write(&path, jpeg).map_err(|e| Error::Transport(Box::new(e)))?;
        println!("รูป           {path}");
    }
    Ok(())
}
