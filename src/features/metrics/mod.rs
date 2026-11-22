//! Resource metrics: a background thread publishes `Event::Metrics` (Art. 2.3).

mod sysinfo;

use std::thread;
use std::time::Duration;

use crate::core::bus::EventBus;
use crate::core::events::Event;

pub use self::sysinfo::SysinfoProvider;

/// Sample every `interval` and publish to the bus. Runs for the life of the process.
#[allow(dead_code)] // wired in plan step 3
pub fn spawn(bus: EventBus, interval: Duration) -> std::io::Result<()> {
    thread::Builder::new().name("metrics".into()).spawn(move || {
        let mut provider = SysinfoProvider::new();
        loop {
            thread::sleep(interval);
            bus.publish(Event::Metrics(provider.sample()));
        }
    })?;
    Ok(())
}
