//! Safe wrapper for the Windows code page conversion, which defines what a Big5
//! code means to other Windows programs.

mod sys {
    #[cfg_attr(windows, link(name = "kernel32"))]
    unsafe extern "system" {
        pub fn MultiByteToWideChar(
            code_page: u32,
            flags: u32,
            bytes: *const u8,
            byte_count: i32,
            wide: *mut u16,
            wide_capacity: i32,
        ) -> i32;
    }
}

const BIG5: u32 = 950;
const MB_ERR_INVALID_CHARS: u32 = 0x8;

/// Returns nothing unless the code stands for exactly one character other than
/// NUL. A code up to 0xFF is a single byte.
pub fn big5_character(code: u16) -> Option<char> {
    let bytes = code.to_be_bytes();
    let bytes = match bytes {
        [0, _] => &bytes[1..],
        _ => &bytes[..],
    };
    let byte_count = i32::try_from(bytes.len()).ok()?;
    // Room for a second unit tells a pair of characters apart from one.
    let mut wide = [0; 2];
    // SAFETY: Both buffers are valid for the given lengths.
    let length = unsafe {
        sys::MultiByteToWideChar(
            BIG5,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            byte_count,
            wide.as_mut_ptr(),
            2,
        )
    };
    if length != 1 {
        return None;
    }
    char::from_u32(u32::from(wide[0])).filter(|&character| character != '\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_exactly_one_character_other_than_nul() {
        assert_eq!(big5_character(0xA4A4), Some('中'));
        assert_eq!(big5_character(0xA4E5), Some('文'));
        assert_eq!(big5_character(0x0041), Some('A'));
        // Windows keeps this range for user-defined characters. HKSCS has 㗎 here.
        assert_eq!(big5_character(0x9DEE), Some('\u{ECD0}'));
        // NUL, two single-byte characters, and two codes without a character.
        for code in [0x0000, 0x4141, 0xA400, 0xFFFF] {
            assert_eq!(big5_character(code), None, "{code:04x}");
        }
    }
}
