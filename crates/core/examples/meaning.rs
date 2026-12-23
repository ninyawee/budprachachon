//! Says what the 13 digits of a citizen ID mean. No card or reader needed.
//!
//!     cargo run --example meaning 3-1009-00123-45-5

use budprachachon::Cid;

fn main() -> Result<(), &'static str> {
    let number = std::env::args()
        .nth(1)
        .ok_or("usage: meaning <13 digits>")?;
    let cid = Cid::parse(&number).ok_or("not a citizen ID: needs 13 digits that check out")?;
    let meaning = cid.meaning();

    println!("{}", cid.formatted());
    match meaning.kind {
        Some(kind) => {
            println!("1      {}", kind.thai());
            println!("       {}", kind.english());
            if kind.may_be_non_thai() {
                println!("       Given to non-Thai people too");
            }
        }
        None => println!("1      No known meaning"),
    }
    if let (Some(office), Some(serial)) = (&meaning.office, &meaning.serial) {
        println!("2-5    Number given by registration office {office}");
        match meaning.province {
            Some(p) => println!("       Province: {} ({})", p.name_th, p.name_en),
            None => println!("       Province: unknown code"),
        }
        match meaning.district {
            Some(d) => println!(
                "       District: {} ({}){}",
                d.name_th,
                d.name_en,
                if d.old { ", old code" } else { "" }
            ),
            None => println!("       District: none, this is not a district's code"),
        }
        println!("6-12   Running number {serial}");
    } else {
        println!("2-12   Laid out in another way in numbers starting with 00");
    }
    println!("13     Check digit {}", meaning.check_digit);
    println!();
    println!("This does not prove nationality, place of birth or address.");
    Ok(())
}
