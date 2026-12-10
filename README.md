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

## The app

One column for a phone held in one hand with a USB reader attached. Insert a card and its contents appear; tap a row to copy it. Pull the card and the screen clears.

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

- Library: 28 tests against the simulated card, and a real card in an Alcor AK9563 reader on Linux (all four kinds of data, 20 full reads in a row with four `scdaemon` processes competing for the reader).
- App: a real card on an x86_64 Omarchy desktop at phone size. On a Pixel 5 running Omarchy it starts and opens its window; its screen there has not been looked at yet.
- Not tried: macOS, Windows, readers other than the one above.

## Known limits

- GPUI wraps Thai text only at spaces, so a long Thai word with no space can run past the edge on a narrow screen. It also logs `No segmentation model for complex script: Thai` to stderr; that is harmless.
- There is no web front end and no `crates/wasm` yet. The core is kept building for WebAssembly so that one can be added; a browser needs its own `Transport` (WebUSB), since PC/SC does not exist there.

## Credits

The card's command set was worked out by the Thai open-source community, by way of [pythaiidcard](https://github.com/ninyawee/pythaiidcard), [bouroo's reader gist](https://gist.github.com/bouroo/8b34daf5b7deed57ea54819ff7aeef6e) and [lab-python3-th-idcard](https://github.com/pstudiodev1/lab-python3-th-idcard).

## License

ISC
