//! The part of GTFOEsc's logic that is proved with fidus and Verus.
//!
//! fidus generates `logic.rs` from `contracts/logic.rs`, so it is never edited by hand. The contract
//! says what each function guarantees.

#[allow(unused, clippy::all)]
#[rustfmt::skip]
mod logic;

pub use logic::{
    Context, Entry, Executable, command_for, fill, filter, find, fits, is_fresh, is_visible,
    resolve, sanitize,
};
