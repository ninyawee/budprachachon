use std::fmt;

use crate::reader::TransportError;

/// Anything that can go wrong while reading a card.
#[derive(Debug)]
pub enum Error {
    /// The PC/SC service is not running or not installed.
    NoService,
    /// No smart card reader is connected.
    NoReader,
    /// The reader has no card in it.
    NoCard,
    /// The card is not a Thai national ID card.
    NotThaiId,
    /// The card was pulled out while it was being read.
    CardRemoved,
    /// Another program reset the card. [`Reader`](crate::Reader) recovers
    /// from this by itself; it surfaces only if the resets do not stop.
    CardReset,
    /// The card answered a command with an error status word.
    Status {
        what: &'static str,
        sw1: u8,
        sw2: u8,
    },
    /// A field came back in a form that cannot be right.
    Malformed { what: &'static str, value: String },
    /// The reader or the PC/SC service failed.
    Transport(TransportError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoService => f.write_str("the smart card service (pcscd) is not running"),
            Error::NoReader => f.write_str("no smart card reader found"),
            Error::NoCard => f.write_str("no card in the reader"),
            Error::NotThaiId => f.write_str("this is not a Thai national ID card"),
            Error::CardRemoved => f.write_str("the card was removed while reading"),
            Error::CardReset => f.write_str("another program keeps resetting the card"),
            Error::Status { what, sw1, sw2 } => {
                write!(
                    f,
                    "the card refused to give {what} (status {sw1:02X} {sw2:02X})"
                )
            }
            Error::Malformed { what, value } => write!(f, "unreadable {what}: {value:?}"),
            Error::Transport(e) => write!(f, "reader error: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Transport(e) => Some(e.as_ref()),
            _ => None,
        }
    }
}
