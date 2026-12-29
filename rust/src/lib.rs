//! Rust components of Win-McBopomofo.
//!
//! All Rust code linked into one C++ executable lives in this crate, because
//! linking several Rust static libraries would duplicate the standard library.
//! The C ABI in `ffi` is the only interface. Only `ffi` and `icu` contain unsafe
//! code.

mod braille;
mod candidate_usage;
mod ffi;
mod icu;
mod macros;
mod numbers;
