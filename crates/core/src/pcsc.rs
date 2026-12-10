//! The PC/SC backend: pcsc-lite on Linux, WinSCard on Windows,
//! CryptoTokenKit on macOS.

use std::collections::HashMap;
use std::ffi::CString;
use std::time::Duration;

use ::pcsc::{
    Context, Disposition, PNP_NOTIFICATION, Protocols, ReaderState, Scope, ShareMode, State,
    Transaction,
};

use crate::{Error, Reader, Transport};

/// A card in a PC/SC reader, held in a transaction so that other programs
/// using the reader (GnuPG's scdaemon, browsers) cannot cut into a read.
pub struct PcscCard {
    // Declared before `card` so that it is dropped first.
    transaction: Option<Transaction<'static>>,
    card: Option<Box<::pcsc::Card>>,
    atr: Vec<u8>,
}

/// Leaves the card powered and unreset, so the next program to open it (or
/// this one, reading again) does not find it mid-restart.
impl Drop for PcscCard {
    fn drop(&mut self) {
        self.transaction = None;
        if let Some(card) = self.card.take() {
            let _ = card.disconnect(Disposition::LeaveCard);
        }
    }
}

impl PcscCard {
    fn new(mut card: ::pcsc::Card) -> Result<Self, Error> {
        let mut status = card.status2_owned();
        if let Err(::pcsc::Error::ResetCard) = status {
            card.reconnect(ShareMode::Shared, Protocols::ANY, Disposition::LeaveCard)?;
            status = card.status2_owned();
        }
        let atr = status?.atr().to_vec();
        Ok(Self {
            transaction: None,
            card: Some(Box::new(card)),
            atr,
        })
    }

    /// The open transaction, begun if there is none.
    fn transaction(&mut self) -> Result<&Transaction<'static>, ::pcsc::Error> {
        if self.transaction.is_none() {
            // SAFETY: the transaction borrows the card, which lives in a box
            // owned by `self` and so never moves. Nothing else touches the
            // card while a transaction is stored (`recover` drops it first),
            // and the field order drops the transaction before the card.
            let card: &mut ::pcsc::Card = self.card.as_mut().expect("present until drop");
            let card: &'static mut ::pcsc::Card = unsafe { &mut *(card as *mut _) };
            self.transaction = Some(card.transaction()?);
        }
        Ok(self.transaction.as_ref().expect("just begun"))
    }

    /// Takes the card back after another program reset it.
    fn recover(&mut self) -> Result<(), ::pcsc::Error> {
        self.transaction = None;
        let card = self.card.as_mut().expect("present until drop");
        card.reconnect(ShareMode::Shared, Protocols::ANY, Disposition::LeaveCard)
    }
}

impl Transport for PcscCard {
    fn atr(&self) -> &[u8] {
        &self.atr
    }

    fn transmit(&mut self, apdu: &[u8]) -> Result<Vec<u8>, Error> {
        let mut buffer = [0u8; ::pcsc::MAX_BUFFER_SIZE];
        let sent = self
            .transaction()
            .and_then(|card| Ok(card.transmit(apdu, &mut buffer)?.to_vec()));
        match sent {
            Err(::pcsc::Error::ResetCard) => {
                self.recover()?;
                Err(Error::CardReset)
            }
            other => Ok(other?),
        }
    }
}

/// Names of the connected readers.
pub fn readers() -> Result<Vec<String>, Error> {
    reader_names(&context()?)
}

/// Connects to whatever card is in the named reader.
pub fn connect(reader: &str) -> Result<PcscCard, Error> {
    connect_in(&context()?, reader)
}

/// Opens a Thai ID card: the one in the named reader, or with `None` the
/// first one found in any reader. Other kinds of card (bank cards, security
/// keys) are passed over.
pub fn open(reader: Option<&str>) -> Result<Reader<PcscCard>, Error> {
    let ctx = context()?;
    let names = match reader {
        Some(name) => vec![name.to_owned()],
        None => reader_names(&ctx)?,
    };
    let mut failure = if names.is_empty() {
        Error::NoReader
    } else {
        Error::NoCard
    };
    for name in &names {
        match connect_in(&ctx, name).and_then(Reader::new) {
            Ok(reader) => return Ok(reader),
            Err(Error::NoCard) => {}
            Err(e) => {
                if matches!(failure, Error::NoCard) || matches!(e, Error::NotThaiId) {
                    failure = e;
                }
            }
        }
    }
    Err(failure)
}

/// Something that happened at a reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    ReaderAttached(String),
    ReaderDetached(String),
    CardInserted(String),
    CardRemoved(String),
}

/// Watches readers and cards come and go.
///
/// ```no_run
/// # use std::time::Duration;
/// # use budprachachon::pcsc::{Event, Watcher, open};
/// let mut watcher = Watcher::new()?;
/// loop {
///     for event in watcher.wait(Duration::from_secs(1))? {
///         if let Event::CardInserted(reader) = event {
///             if let Ok(mut card) = open(Some(&reader)) {
///                 println!("{}", card.read()?.name_th);
///             }
///         }
///     }
/// }
/// # Ok::<(), budprachachon::Error>(())
/// ```
pub struct Watcher {
    ctx: Context,
    /// The plug-and-play pseudo reader first, then one state per reader.
    states: Vec<ReaderState>,
    card_present: HashMap<String, bool>,
}

impl Watcher {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            ctx: context()?,
            states: vec![ReaderState::new(PNP_NOTIFICATION(), State::UNAWARE)],
            card_present: HashMap::new(),
        })
    }

    /// Blocks until something changes or `timeout` passes, and returns what
    /// changed. The first call reports every reader and card already there.
    /// An error of [`Error::NoService`] means the service went away; make a
    /// new watcher to carry on.
    pub fn wait(&mut self, timeout: Duration) -> Result<Vec<Event>, Error> {
        let mut events = Vec::new();
        self.sync_readers(&mut events)?;
        // Newly added readers report their state at once; do not sit on
        // events already gathered.
        let timeout = if events.is_empty() {
            timeout
        } else {
            Duration::ZERO
        };
        match self.ctx.get_status_change(timeout, &mut self.states) {
            Ok(()) | Err(::pcsc::Error::Timeout) => {}
            Err(e) => return Err(e.into()),
        }
        for state in &mut self.states[1..] {
            let now = state.event_state();
            state.sync_current_state();
            if now.intersects(State::UNKNOWN | State::IGNORE | State::UNAVAILABLE) {
                continue;
            }
            let name = state.name().to_string_lossy().into_owned();
            let present = now.contains(State::PRESENT) && !now.contains(State::MUTE);
            if self.card_present.insert(name.clone(), present) != Some(present) {
                events.push(if present {
                    Event::CardInserted(name)
                } else {
                    Event::CardRemoved(name)
                });
            }
        }
        self.states[0].sync_current_state();
        Ok(events)
    }

    fn sync_readers(&mut self, events: &mut Vec<Event>) -> Result<(), Error> {
        let names = reader_names(&self.ctx)?;
        let mut index = 1;
        while index < self.states.len() {
            let name = self.states[index].name().to_string_lossy().into_owned();
            if names.contains(&name) {
                index += 1;
                continue;
            }
            self.states.remove(index);
            if self.card_present.remove(&name) == Some(true) {
                events.push(Event::CardRemoved(name.clone()));
            }
            events.push(Event::ReaderDetached(name));
        }
        for name in names {
            if !self.card_present.contains_key(&name)
                && let Ok(c_name) = CString::new(name.clone())
            {
                self.states.push(ReaderState::new(c_name, State::UNAWARE));
                self.card_present.insert(name.clone(), false);
                events.push(Event::ReaderAttached(name));
            }
        }
        Ok(())
    }
}

fn context() -> Result<Context, Error> {
    Ok(Context::establish(Scope::User)?)
}

fn reader_names(ctx: &Context) -> Result<Vec<String>, Error> {
    match ctx.list_readers_owned() {
        Ok(names) => Ok(names
            .iter()
            .map(|n| n.to_string_lossy().into_owned())
            .collect()),
        Err(::pcsc::Error::NoReadersAvailable) => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

fn connect_in(ctx: &Context, reader: &str) -> Result<PcscCard, Error> {
    let name = CString::new(reader).map_err(|_| Error::NoReader)?;
    // A card that another program has just reset takes a moment to answer.
    let mut tries = 0;
    loop {
        match ctx.connect(&name, ShareMode::Shared, Protocols::ANY) {
            Ok(card) => return PcscCard::new(card),
            Err(::pcsc::Error::UnresponsiveCard | ::pcsc::Error::UnpoweredCard) if tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

impl From<::pcsc::Error> for Error {
    fn from(e: ::pcsc::Error) -> Self {
        use ::pcsc::Error as P;
        match e {
            P::NoService | P::ServiceStopped => Error::NoService,
            P::NoReadersAvailable | P::UnknownReader | P::ReaderUnavailable => Error::NoReader,
            P::NoSmartcard => Error::NoCard,
            P::RemovedCard => Error::CardRemoved,
            P::ResetCard => Error::CardReset,
            other => Error::Transport(Box::new(other)),
        }
    }
}
