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
mod composition_owner;
mod dictionary;
mod disk;
mod features;
mod ffi;
mod icu;
mod ini;
mod input_modes;
mod key;
mod keyboard_layout;
mod language_data;
mod log;
mod macros;
mod messages;
mod numbers;
mod phrase_file;
mod phrase_table;
mod pinyin;
mod punctuation;
mod reading;
mod reading_grid;
mod session;
mod settings;
mod settings_file;
mod state;
mod syllable;
#[cfg(test)]
mod test_language_model;
#[cfg(test)]
mod test_support;
mod user_files;
mod user_override;
mod user_phrases;
mod walk;

/// As Windows text mode writes it.
const LINE_END: &str = if cfg!(windows) { "\r\n" } else { "\n" };
