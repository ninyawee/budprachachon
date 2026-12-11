//! The card-reading thread. It owns the reader and reports what it sees;
//! the window never blocks on hardware.

use std::collections::BTreeSet;
use std::thread;
use std::time::Duration;

use async_channel::Sender;
use budprachachon::mock::MockCard;
use budprachachon::pcsc::{Event, Watcher, open};
use budprachachon::{Error, IdCard, Reader, Transport};

pub enum Msg {
    /// The smart card service is not answering.
    ServiceDown,
    /// The service is up, with this many readers plugged in.
    Readers(usize),
    /// A Thai ID card was found and is being read.
    Reading,
    Card(Box<IdCard>),
    /// The code engraved on the back of the card, if the card gave one.
    LaserId(Option<String>),
    PhotoProgress(usize, usize),
    Photo(Vec<u8>),
    PhotoFailed,
    /// Reading failed, for this reason.
    Failed(String),
    /// The card is out of the reader.
    Removed,
}

pub fn spawn(tx: Sender<Msg>, demo: bool) {
    thread::Builder::new()
        .name("card-reader".into())
        .spawn(move || if demo { run_demo(&tx) } else { run(&tx) })
        .expect("cannot start the card reader thread");
}

fn run(tx: &Sender<Msg>) {
    loop {
        let Ok(mut watcher) = Watcher::new() else {
            send(tx, Msg::ServiceDown);
            thread::sleep(Duration::from_secs(2));
            continue;
        };
        let mut readers = BTreeSet::new();
        let mut holding_card: Option<String> = None;
        send(tx, Msg::Readers(0));
        while let Ok(events) = watcher.wait(Duration::from_secs(1)) {
            for event in events {
                match event {
                    Event::ReaderAttached(name) => {
                        readers.insert(name);
                        send(tx, Msg::Readers(readers.len()));
                    }
                    Event::ReaderDetached(name) => {
                        readers.remove(&name);
                        send(tx, Msg::Readers(readers.len()));
                    }
                    Event::CardInserted(name) => match open(Some(&name)) {
                        Ok(reader) => {
                            holding_card = Some(name);
                            read(reader, tx);
                        }
                        // Bank cards and security keys are not ours to report on.
                        Err(Error::NotThaiId | Error::NoCard | Error::CardRemoved) => {}
                        Err(error) => {
                            holding_card = Some(name);
                            send(tx, Msg::Failed(explain(&error)));
                        }
                    },
                    Event::CardRemoved(name) => {
                        if holding_card.as_deref() == Some(&name) {
                            holding_card = None;
                            send(tx, Msg::Removed);
                        }
                    }
                }
            }
        }
        send(tx, Msg::Removed);
    }
}

/// Plays two people handing their cards over in turn, at the pace of a
/// real reader.
fn run_demo(tx: &Sender<Msg>) {
    send(tx, Msg::Readers(1));
    let second = MockCard::sample()
        .with_cid("3100900123455")
        .with_name_th("นางสาว#มาลี##รักไทย")
        .with_name_en("Miss#Malee##Rakthai")
        .with_gender("2")
        .with_birth_date("25330820");
    for (i, card) in [MockCard::sample(), second].into_iter().enumerate() {
        if i > 0 {
            thread::sleep(Duration::from_millis(2500));
            send(tx, Msg::Removed);
        }
        thread::sleep(Duration::from_millis(1500));
        match Reader::new(Paced(card)) {
            Ok(reader) => read(reader, tx),
            Err(error) => send(tx, Msg::Failed(explain(&error))),
        }
    }
}

/// A simulated card slowed to the pace of a real reader.
struct Paced(MockCard);

impl Transport for Paced {
    fn atr(&self) -> &[u8] {
        self.0.atr()
    }
    fn transmit(&mut self, apdu: &[u8]) -> Result<Vec<u8>, Error> {
        thread::sleep(Duration::from_millis(90));
        self.0.transmit(apdu)
    }
}

fn read<T: Transport>(mut reader: Reader<T>, tx: &Sender<Msg>) {
    send(tx, Msg::Reading);
    match reader.read() {
        Ok(card) => send(tx, Msg::Card(Box::new(card))),
        Err(Error::CardRemoved) => return send(tx, Msg::Removed),
        Err(error) => return send(tx, Msg::Failed(explain(&error))),
    }
    match reader.read_laser_id() {
        Ok(id) => send(tx, Msg::LaserId(Some(id))),
        Err(Error::CardRemoved) => return send(tx, Msg::Removed),
        Err(_) => send(tx, Msg::LaserId(None)),
    }
    match reader.read_photo(|done, total| send(tx, Msg::PhotoProgress(done, total))) {
        Ok(jpeg) => send(tx, Msg::Photo(jpeg)),
        Err(Error::CardRemoved) => send(tx, Msg::Removed),
        Err(_) => send(tx, Msg::PhotoFailed),
    }
}

fn explain(error: &Error) -> String {
    match error {
        Error::Status { sw1, sw2, .. } => format!("บัตรไม่ตอบข้อมูล ({sw1:02X} {sw2:02X})"),
        Error::Malformed { .. } => "ข้อมูลในบัตรอ่านไม่ออก".into(),
        other => other.to_string(),
    }
}

fn send(tx: &Sender<Msg>, msg: Msg) {
    // The window closing ends the process, so a closed channel needs no care.
    let _ = tx.send_blocking(msg);
}
