//! Shared core for TanSC: Stream Deck discovery, HID I/O, icon rendering and
//! configuration.
//!
//! ```no_run
//! use tansc_core::{new_hidapi, Device};
//!
//! # fn main() -> tansc_core::Result<()> {
//! let hid = new_hidapi()?;
//! for (kind, serial) in tansc_core::list_devices(&hid) {
//!     println!("{} ({serial})", kind.name());
//! }
//!
//! if let Some(device) = Device::open_first(&hid)? {
//!     device.set_brightness(70)?;
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Blocking on HID interrupts (no polling loop):
//!
//! ```no_run
//! use std::time::Duration;
//! use tansc_core::{new_hidapi, ButtonReader, Device};
//!
//! # fn main() -> tansc_core::Result<()> {
//! let hid = new_hidapi()?;
//! let device = Device::open_first(&hid)?.expect("no Stream Deck found");
//! let mut reader = ButtonReader::new(device);
//!
//! loop {
//!     for event in reader.next_events(None)? {
//!         println!("{event:?}");
//!     }
//! }
//! # }
//! ```
//!
//! `ButtonReader::next_events(Some(Duration))` reads with a timeout instead.

pub mod config;
pub mod error;
pub mod icon;
pub mod kind;
pub mod protocol;

pub use config::{config_path, Config, KeyAction, Profile};
pub use error::{Error, Result};
pub use hidapi::HidApi;
pub use image::DynamicImage;
pub use kind::{Encoding, ImageSpec, Kind, Rotation};
pub use protocol::{list_devices, ButtonReader, Device, KeyEvent};

/// Creates a HID API handle.
pub fn new_hidapi() -> Result<HidApi> {
    Ok(HidApi::new()?)
}
