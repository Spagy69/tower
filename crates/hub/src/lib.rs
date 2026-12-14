//! The headless service of TOWER's host side (`tower-hub`): what TOWER Playground runs behind its
//! window, and later the CLI headless (D26). It supervises the local gateway (a Radio Dongle on
//! this computer, with the embedded MQTT broker) or reaches a remote one, reads the radio network
//! through the MQTT API as a client, keeps the settings and holds the data folder's lock.
//!
//! The design is docs/architecture.md, *The service*; the work, `gui/TASKS.md` (GT1). A library:
//! it never prints, its notices are `tracing` events.

pub mod lock;
pub mod settings;
pub mod simulate;

pub use lock::{Holder, InstanceLock};
pub use settings::Settings;
pub use tower_host::paths::Paths;
