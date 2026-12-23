# budprachachon (บัตรประชาชน)

Reads Thai national ID cards from a smart card reader. A Rust library, and a touch app for Linux phones built on it.

It replaces [pythaiidcard](https://github.com/ninyawee/pythaiidcard), which is archived.

<img src="docs/screenshot.png" width="300" alt="The app showing a sample card">

## The library

```toml
[dependencies]
budprachachon = { git = "https://github.com/ninyawee/budprachachon" }
```

```rust
let mut reader = budprachachon::pcsc::open(None)?; // first Thai ID card in any reader
let card = reader.read()?;
println!("{} {}", card.cid.formatted(), card.name_th);
let jpeg = reader.read_photo(|done, total| eprintln!("{done}/{total}"))?;
```

It reads:

- everything printed on the card: citizen ID (check digit verified), Thai and English names, date of birth, gender, address, issue and expiry dates, issuer
- the photo, as JPEG
- the laser ID from the back of the card
- health coverage data (สปสช.)

Details that cards in the wild need:

- Dates stay in Buddhist Era as on the card. A birth date with unknown day or month, and a lifetime card's expiry (year 9999), are both handled.
- Other programs sharing the reader, such as GnuPG's `scdaemon`, reset the card mid-read. Reads run inside a PC/SC transaction and recover from resets.
- Cards that are not Thai ID cards (bank cards, security keys) are passed over.
- `pcsc::Watcher` reports readers and cards as they come and go.

The protocol sits behind a `Transport` trait, so it runs over anything that can send an APDU. The crate has no clock, threads or files of its own and builds for `wasm32-unknown-unknown`; the caller passes today's date to `age` and `is_expired`. The `mock` feature gives a simulated card for tests.

Features: `pcsc` (default), `mock`, `serde`.

```sh
cargo run --example read             # print the card in the reader
cargo run --example read photo.jpg   # and save the photo
cargo run --example watch            # print reader and card events
```

### What the 13 digits mean

```rust
let cid = budprachachon::Cid::parse("3-1009-00123-45-5").unwrap(); // an invented number
let meaning = cid.meaning();
meaning.kind;      // digit 1: how the number was given, in Thai and English
meaning.province;  // digits 2-3: กรุงเทพมหานคร, Bangkok
meaning.district;  // digits 2-5: พระโขนง, Phra Khanong
```

```sh
cargo run --example meaning 3-1009-00123-45-5   # no card or reader needed
```

What the number does not say:

- **Nationality.** Digit 1 says how the number was given. It does not prove that the holder is Thai, or is not. `may_be_non_thai()` says whether the rules give that kind of number to non-Thai people too.
- **Place of birth, or home.** Digits 2-5 are the registration office that gave the number. Numbers were first given in 1984 to people already in a house register, wherever they lived then, and some provinces have been split since.

`district` is `None` when the office is not a district's: municipalities have registration offices with codes of their own. A district code from before a province was split is found and marked `old`. Numbers starting with `00`, given to foreign workers and their children, are laid out in another way, so no office or place is given for them.

`Province` and `District` can be looked up by code or listed. `address.find_province()` and `address.find_district()` give the codes for the address on the card, only when the names match today's official ones exactly. The one exception is `อำเภอเมือง` alone, which is the province's capital district.

Sources:

- Digits: clause 152 of the Central Registration Office's regulation on civil registration, B.E. 2535 ([Royal Gazette](http://www.ratchakitcha.soc.go.th/DATA/PDF/2551/E/180/1.PDF), 26 November 2008). The 1984 start for kinds 1 and 2 is from the Department of Provincial Administration's [page on the 13 digits](https://web.archive.org/web/20121112160022/http://stat.bora.dopa.go.th/fop/pid13.htm). Kind 0 is from the 2019 regulation on [records of people without civil registration status](https://web.archive.org/web/2020id_/http://www.ratchakitcha.soc.go.th/DATA/PDF/2562/E/158/T_0017.PDF). The layout of numbers starting with `00` is from clause 6 of the 2018 regulation on [registers and cards of foreign workers](https://www.bora.dopa.go.th/wp-content/uploads/2022/01/rules61.pdf).
- Places: the Department of Provincial Administration (กรมการปกครอง), [places](https://stat.bora.dopa.go.th/dload/ccaatt.xlsx) and [registration offices](https://stat.bora.dopa.go.th/dload/rcode.xlsx), 1 September 2023: 77 provinces, 928 districts and 26 old district codes. The department states no licence; only codes and official names were taken.

## The app

One column, for a phone held in one hand with a USB reader attached or a desktop beside a form. Insert a card and it is drawn at the top, to check against the plastic. Below it, every fact copies three ways:

- tap the value for all of it
- drag across it with a mouse for any stretch of characters
- tap a chip for the one part a form field wants: title, first name, last name; house number, หมู่, ซอย, ถนน, ตำบล, อำเภอ, จังหวัด without their label words; dates as `15/01/2538`, `15/01/1995` and `1995-01-15`; the ID number without dashes

Under the ID number, "เลขแต่ละหลักบอกอะไร" unfolds what each group of digits says. It copies the same way.

The bar at the bottom shows what is on the clipboard now, copies the whole card as text, and saves the photo to your pictures folder. Every card read stays in a strip of names at the top, so you can hand a card back, read the next person, and go back to the first. The history lives in memory only: closing the app forgets it, and "ลบใบนี้" forgets one card sooner.

```sh
cargo run -p budprachachon-gpui            # with a real reader
cargo run -p budprachachon-gpui -- --demo  # with a simulated card
```

It needs the PC/SC service and the reader driver. On Arch and Omarchy:

```sh
sudo pacman -S pcsclite ccid
sudo systemctl enable --now pcscd.socket
```

### As a pacman package

```sh
cd packaging
makepkg -si                       # for this machine
CARCH=aarch64 BUDPRACHACHON_SYSROOT=~/.cache/phone-sysroot makepkg   # for the phone, then copy it over and pacman -U
```

### Building for an aarch64 phone

From an x86_64 desktop, against a copy of the phone's libraries:

```sh
rsync -a phone:/usr/lib phone:/usr/include ~/.cache/phone-sysroot/usr/
ln -s usr/lib ~/.cache/phone-sysroot/lib
rustup target add aarch64-unknown-linux-gnu
tools/build-aarch64.sh ~/.cache/phone-sysroot --release
scp target/aarch64-unknown-linux-gnu/release/budprachachon phone:.local/bin/
scp dist/org.ninyawee.budprachachon.desktop phone:.local/share/applications/
```

## Layout

```
crates/core      the library (package budprachachon): protocol, model, PC/SC
crates/desktop   the GPUI app (binary budprachachon)
```

## What has been checked

- Library: 45 tests against the simulated card, and a real card in an Alcor AK9563 reader on Linux (all four kinds of data, 20 full reads in a row with four `scdaemon` processes competing for the reader).
- App: 9 tests that tap, drag, unfold and clear through the real view; a real card on an x86_64 Omarchy desktop at phone size (first version of the screen). The unfolded digits were looked at 360 wide with the simulated card only. On a Pixel 5 running Omarchy it starts and opens its window; its screen there has not been looked at yet.
- Not tried: macOS, Windows, readers other than the one above.

## Known limits

- Dragging to pick part of a value needs a mouse; a finger drag scrolls the page, so on a phone the chips are the way to take a part.
- GPUI wraps Thai text only at spaces, so a long Thai word with no space can run past the edge on a narrow screen. It also logs `No segmentation model for complex script: Thai` to stderr; that is harmless.
- There is no web front end and no `crates/wasm` yet. The core is kept building for WebAssembly so that one can be added; a browser needs its own `Transport` (WebUSB), since PC/SC does not exist there.

## Credits

The card's command set was worked out by the Thai open-source community, by way of [pythaiidcard](https://github.com/ninyawee/pythaiidcard), [bouroo's reader gist](https://gist.github.com/bouroo/8b34daf5b7deed57ea54819ff7aeef6e) and [lab-python3-th-idcard](https://github.com/pstudiodev1/lab-python3-th-idcard).

The idea of reading meaning out of the number came from [national-id-meaning](https://github.com/heypoom/national-id-meaning); no text or data is from there.

## License

ISC
