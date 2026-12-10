//! Prints readers and cards as they come and go.
//!
//!     cargo run --example watch

use std::time::Duration;

use budprachachon::Error;
use budprachachon::pcsc::Watcher;

fn main() -> Result<(), Error> {
    let mut watcher = Watcher::new()?;
    loop {
        for event in watcher.wait(Duration::from_secs(1))? {
            println!("{event:?}");
        }
    }
}
