//! All Rust linked into one C++ executable lives in this crate, because several
//! Rust static libraries would duplicate the standard library.

mod annotation;
mod associated_phrases;
mod braille;
mod candidate_usage;
mod dictionary;
mod ffi;
mod icu;
mod keyboard_layout;
mod macros;
mod numbers;
mod phrase_table;
mod pinyin;
mod reading;
mod syllable;
mod user_phrases;
