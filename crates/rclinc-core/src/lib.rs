//! Pure synchronisation logic of rclinc.
//!
//! This crate performs no I/O and knows neither the network, the clipboard,
//! the file system nor the time of day. Everything it needs is passed in, and
//! everything it wants done is returned.
#![forbid(unsafe_code)]

mod clock;
mod device;
mod hex;
mod history;
mod item;

pub use clock::{ClockExhausted, LamportClock, LamportTs, MAX_COUNTER};
pub use device::{DeviceId, DeviceKey, DeviceName, MAX_NAME_BYTES, NameError, ParseDeviceIdError};
pub use history::{HISTORY_LEN, History, merge_items};
pub use item::{
    ClipText, ContentHash, Item, ItemError, MAX_TEXT_BYTES, Refusal, Sensitivity, check_local_text,
};
