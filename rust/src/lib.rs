//! Rust components of Win-McBopomofo.
//!
//! All Rust code linked into one C++ executable lives in this crate, because
//! linking several Rust static libraries would duplicate the standard library.
//! Modules are plain safe Rust; only `ffi` and `icu` contain unsafe code.

pub mod braille;
pub mod candidate_usage;
mod ffi;
mod icu;
pub mod macros;
pub mod numbers;
