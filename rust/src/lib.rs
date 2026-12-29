//! Rust components of Win-McBopomofo.
//!
//! All Rust code linked into one C++ executable lives in this crate, because
//! linking several Rust static libraries would duplicate the standard library.
//! The C ABI in `ffi` is the only interface. Unsafe code is confined to `ffi`, `icu`
//! and the memory map in `table`.

mod annotation;
mod associated_phrases;
mod braille;
mod candidate_usage;
mod dictionary;
mod ffi;
mod icu;
mod macros;
mod numbers;
mod table;
mod user_phrases;
