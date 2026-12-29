//! All Rust linked into one C++ executable lives in this crate, because several
//! Rust static libraries would duplicate the standard library.

mod annotation;
mod associated_phrases;
mod braille;
mod candidate_usage;
mod code_page;
mod completions;
mod composed_text;
mod composition;
mod dictionary;
mod ffi;
mod icu;
mod input_modes;
mod keyboard_layout;
mod macros;
mod numbers;
mod phrase_table;
mod pinyin;
mod reading;
mod reading_grid;
mod syllable;
#[cfg(test)]
mod test_language_model;
mod user_override;
mod user_phrases;
mod walk;
