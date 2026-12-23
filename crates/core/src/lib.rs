//! Read Thai national ID cards (บัตรประชาชน) from a smart card reader.
//!
//! The protocol lives in [`Reader`], which talks to a card through any
//! [`Transport`]. With the default `pcsc` feature, [`pcsc::open`] gives a
//! reader backed by the system's PC/SC service:
//!
//! The crate holds no clock, threads or files of its own, so it also builds
//! for `wasm32-unknown-unknown`: questions about today (age, expiry) take
//! the date from the caller, and the browser supplies its own [`Transport`].
//!
//! ```no_run
//! # #[cfg(feature = "pcsc")]
//! # fn main() -> Result<(), budprachachon::Error> {
//! let mut reader = budprachachon::pcsc::open(None)?;
//! let card = reader.read()?;
//! println!("{} {}", card.cid.formatted(), card.name_th);
//! let jpeg = reader.read_photo(|_, _| {})?;
//! # Ok(()) }
//! # #[cfg(not(feature = "pcsc"))] fn main() {}
//! ```
//!
//! [`Cid::meaning`] says what the digits of an ID number mean, card or no card.

mod apdu;
mod date;
mod error;
mod meaning;
mod model;
mod places;
mod reader;
mod tis620;

#[cfg(feature = "mock")]
pub mod mock;
#[cfg(all(feature = "pcsc", not(target_arch = "wasm32")))]
pub mod pcsc;

pub use date::ThaiDate;
pub use error::Error;
pub use meaning::{Meaning, NumberKind};
pub use model::{Address, AddressField, Cid, Gender, IdCard, Name, Nhso, format_laser_id};
pub use places::{District, Province};
pub use reader::{Reader, Transport, TransportError};
pub use tis620::decode as decode_tis620;
