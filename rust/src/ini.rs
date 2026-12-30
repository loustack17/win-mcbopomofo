//! A settings file in the INI format that the Windows profile functions read and
//! write. Editing it keeps every byte that the edit is not about.

use std::ops::Range;

use crate::LINE_END;

/// The only mark the Windows functions know. They take that of UTF-8 as part of
/// the first line, which then names no section, and so does this.
const UTF16_BOM: &[u8] = &[0xFF, 0xFE];

#[derive(Debug)]
pub struct Document {
    is_utf16: bool,
    /// UTF-16 units, or the single bytes of an ANSI or UTF-8 file. All that the
    /// format and the settings are made of is ASCII, which is the same in both.
    units: Vec<u16>,
    /// What a UTF-16 file of odd length ends with.
    odd_byte: Option<u8>,
}

/// Where a key is, or where it would go.
enum Place {
    Value(Range<usize>),
    EndOfSection(usize),
    NoSection,
}

impl Document {
    pub fn parse(content: &[u8]) -> Self {
        let is_utf16 = content.starts_with(UTF16_BOM);
        let body = &content[mark(is_utf16).len()..];
        let (units, odd_byte) = if is_utf16 {
            let (pairs, rest) = body.as_chunks::<2>();
            let units = pairs.iter().copied().map(u16::from_le_bytes);
            (units.collect(), rest.first().copied())
        } else {
            (body.iter().copied().map(u16::from).collect(), None)
        };
        Self {
            is_utf16,
            units,
            odd_byte,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = mark(self.is_utf16).to_vec();
        for &unit in &self.units {
            let [low, high] = unit.to_le_bytes();
            bytes.push(low);
            if self.is_utf16 {
                bytes.push(high);
            }
        }
        bytes.extend(self.odd_byte);
        bytes
    }

    /// Section and key names ignore case, and the first match counts.
    pub fn value(&self, section: &str, key: &str) -> Option<String> {
        match self.find(section, key) {
            Place::Value(range) => Some(String::from_utf16_lossy(&self.units[range])),
            Place::EndOfSection(_) | Place::NoSection => None,
        }
    }

    /// Section, key and value are ASCII.
    pub fn set_value(&mut self, section: &str, key: &str, value: &str) {
        match self.find(section, key) {
            Place::Value(range) => {
                self.units.splice(range, value.encode_utf16());
            }
            Place::EndOfSection(position) => self.insert_line(position, &format!("{key}={value}")),
            Place::NoSection => {
                self.insert_line(self.units.len(), &format!("[{section}]"));
                self.insert_line(self.units.len(), &format!("{key}={value}"));
            }
        }
    }

    /// Only the first section of the name is searched.
    fn find(&self, section: &str, key: &str) -> Place {
        let mut end_of_section = None;
        let mut start = 0;
        while start < self.units.len() {
            let rest = &self.units[start..];
            let line_feed = rest.iter().position(|&unit| is(unit, b'\n'));
            let next = line_feed.map_or(self.units.len(), |length| start + length + 1);
            let line = self.trim(start..next);
            if let Some(name) = self.section_name(line.clone()) {
                if end_of_section.is_some() {
                    break;
                }
                end_of_section = self.is_name(name, section).then_some(next);
            } else if end_of_section.is_some() && !line.is_empty() {
                end_of_section = Some(next);
                if let Some(value) = self.value_of(line, key) {
                    return Place::Value(value);
                }
            }
            start = next;
        }
        end_of_section.map_or(Place::NoSection, Place::EndOfSection)
    }

    fn section_name(&self, line: Range<usize>) -> Option<Range<usize>> {
        let units = &self.units[line.clone()];
        if !units.first().is_some_and(|&unit| is(unit, b'[')) {
            return None;
        }
        // As the Windows functions do, up to the first bracket or the line end.
        let close = units.iter().position(|&unit| is(unit, b']'));
        Some(self.trim(line.start + 1..line.start + close.unwrap_or(units.len())))
    }

    /// The value of the line if it assigns the key, without its quotes.
    fn value_of(&self, line: Range<usize>, key: &str) -> Option<Range<usize>> {
        let units = &self.units[line.clone()];
        if units.first().is_some_and(|&unit| is(unit, b';')) {
            return None;
        }
        let equals = line.start + units.iter().position(|&unit| is(unit, b'='))?;
        if !self.is_name(self.trim(line.start..equals), key) {
            return None;
        }
        Some(self.unquote(self.trim(equals + 1..line.end)))
    }

    fn is_name(&self, range: Range<usize>, name: &str) -> bool {
        let units = &self.units[range];
        units.len() == name.len()
            && units.iter().zip(name.bytes()).all(|(&unit, byte)| {
                u8::try_from(unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(&byte))
            })
    }

    /// Drops the blanks and the line end around the text.
    fn trim(&self, range: Range<usize>) -> Range<usize> {
        let is_blank = |&unit: &u16| b" \t\r\n".iter().any(|&blank| is(unit, blank));
        let units = &self.units[range.clone()];
        let start = units.iter().position(|unit| !is_blank(unit));
        let start = range.start + start.unwrap_or(units.len());
        let last = units.iter().rposition(|unit| !is_blank(unit));
        let end = last.map_or(start, |last| range.start + last + 1);
        start..end
    }

    fn unquote(&self, range: Range<usize>) -> Range<usize> {
        match self.units[range.clone()] {
            [first, .., last] if first == last && (is(first, b'"') || is(first, b'\'')) => {
                range.start + 1..range.end - 1
            }
            _ => range,
        }
    }

    fn insert_line(&mut self, position: usize, line: &str) {
        let line_end = self.line_end();
        let follows_a_line = position == 0 || is(self.units[position - 1], b'\n');
        let separator = if follows_a_line { "" } else { line_end };
        let addition = format!("{separator}{line}{line_end}");
        self.units
            .splice(position..position, addition.encode_utf16());
    }

    /// That of the first line, to stay consistent with the file.
    fn line_end(&self) -> &'static str {
        match self.units.iter().position(|&unit| is(unit, b'\n')) {
            Some(end) if end > 0 && is(self.units[end - 1], b'\r') => "\r\n",
            Some(_) => "\n",
            None => LINE_END,
        }
    }
}

fn mark(is_utf16: bool) -> &'static [u8] {
    if is_utf16 { UTF16_BOM } else { &[] }
}

fn is(unit: u16, byte: u8) -> bool {
    unit == u16::from(byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        UTF16_BOM.iter().copied().chain(units).collect()
    }

    fn value_in(content: &[u8]) -> Option<String> {
        Document::parse(content).value("General", "Key")
    }

    fn edited(content: &[u8], value: &str) -> Vec<u8> {
        let mut document = Document::parse(content);
        document.set_value("General", "Key", value);
        document.to_bytes()
    }

    #[test]
    fn a_value_is_found_as_the_windows_functions_find_it() {
        let cases: [(&str, Option<&str>); 38] = [
            ("", None),
            ("[General]", None),
            ("[General]\nKey=a", Some("a")),
            ("[General]\r\nKey=a\r\n", Some("a")),
            ("[general]\nkEY=a\n", Some("a")),
            ("[General]\nKey=a\nKey=b\n", Some("a")),
            ("[General]\n[General]\nKey=b\n", None),
            ("[General]\nx=1\n[UI]\n[General]\nKey=b\n", None),
            ("[UI]\nKey=a\n[General]\nKey=b\n", Some("b")),
            ("Key=a\n[General]\n", None),
            ("  [ \tGeneral ]  \n \tKey \t=  a b \t\n", Some("a b")),
            ("[General] trailing\nKey=a\n", Some("a")),
            ("[General] ; see [x]\nKey=a\n", Some("a")),
            ("[General]]\nKey=a\n", Some("a")),
            ("[General\nKey=a\n", Some("a")),
            ("General]\nKey=a\n", None),
            ("; [General]\nKey=a\n", None),
            ("[General]\n\nKey=a\n", Some("a")),
            ("[General]\n;Key=b\nKey=a\n", Some("a")),
            ("[General]\n#Key=b\n", None),
            ("[General]\nKeys=b\nKe=b\n", None),
            ("[General]\nKey\n", None),
            ("[General]\nKey=\n", Some("")),
            ("[General]\nKey=  \r\n", Some("")),
            ("[General]\nKey=\"a\"\n", Some("a")),
            ("[General]\nKey='a'\n", Some("a")),
            ("[General]\nKey=\" a \"\n", Some(" a ")),
            ("[General]\nKey=\"\"\n", Some("")),
            ("[General]\nKey=\"a\n", Some("\"a")),
            ("[General]\nKey=a'\n", Some("a'")),
            ("[General]\nKey=\"a'\n", Some("\"a'")),
            ("[General]\nKey=\"\n", Some("\"")),
            ("[General]\nKey=a ; b\n", Some("a ; b")),
            ("[General]\nKey=;a\n", Some(";a")),
            ("[General]\nKey=a=b\n", Some("a=b")),
            ("[General]\nKey=軟\n", Some("\u{e8}\u{bb}\u{9f}")),
            ("[General]\nOther=1\nKey=a", Some("a")),
            ("[]\nKey=a\n", None),
        ];
        for (content, expected) in cases {
            assert_eq!(
                value_in(content.as_bytes()).as_deref(),
                expected,
                "{content:?}"
            );
        }
    }

    #[test]
    fn marks_and_bytes_of_other_encodings_are_read_as_windows_does() {
        let mut odd = utf16("[General]\nKey=a\n");
        odd.push(b'x');
        let cases: [(&[u8], Option<&str>); 8] = [
            (&utf16("[General]\r\nKey=a\r\n"), Some("a")),
            (&utf16("[General]\nKey=軟"), Some("軟")),
            (&odd, Some("a")),
            (UTF16_BOM, None),
            (b"; \xb3\x5c\x81\n[General]\nOther=\xff\nKey=a\n", Some("a")),
            (b"\xef\xbb\xbf[General]\nKey=a\n", None),
            (b"\xef\xbb\xbf; settings\n[General]\nKey=a\n", Some("a")),
            (
                b"\xef\xbb\xbf[General]\nKey=a\n[General]\nKey=b\n",
                Some("b"),
            ),
        ];
        for (content, expected) in cases {
            assert_eq!(value_in(content).as_deref(), expected, "{content:?}");
        }
    }

    #[test]
    fn setting_a_value_keeps_every_other_byte() {
        let added = format!("[General]{LINE_END}Key=1{LINE_END}");
        let cases: [(&[u8], &[u8]); 15] = [
            (b"", added.as_bytes()),
            (
                b"; \xb3\n[General]\n key = 0 \t\nB=2",
                b"; \xb3\n[General]\n key = 1 \t\nB=2",
            ),
            (b"[General]\r\nKey=\"0\"\r\n", b"[General]\r\nKey=\"1\"\r\n"),
            (b"[General]\nKey=\n", b"[General]\nKey=1\n"),
            (b"[General]\nKey=  \r\n", b"[General]\nKey=1  \r\n"),
            (b"[General]\nKey=long value", b"[General]\nKey=1"),
            (
                b"[General]\r\nA=1\r\n\r\n[UI]\r\n",
                b"[General]\r\nA=1\r\nKey=1\r\n\r\n[UI]\r\n",
            ),
            (
                b"[General]\nA=1\n; end\n",
                b"[General]\nA=1\n; end\nKey=1\n",
            ),
            (
                b"[General]",
                &[
                    b"[General]" as &[u8],
                    LINE_END.as_bytes(),
                    b"Key=1",
                    LINE_END.as_bytes(),
                ]
                .concat(),
            ),
            (b"[General]\r\nA=1", b"[General]\r\nA=1\r\nKey=1\r\n"),
            (b"[UI]\nA=1\n", b"[UI]\nA=1\n[General]\nKey=1\n"),
            (b"[UI]\r\nA=1", b"[UI]\r\nA=1\r\n[General]\r\nKey=1\r\n"),
            (
                b"\xef\xbb\xbf[General]\nKey=0\n",
                b"\xef\xbb\xbf[General]\nKey=0\n[General]\nKey=1\n",
            ),
            (
                &utf16("[General]\r\nKey=0\r\nB=軟\r\n"),
                &utf16("[General]\r\nKey=1\r\nB=軟\r\n"),
            ),
            (
                &[utf16("[General]\nKey=0\n"), vec![b'x']].concat(),
                &[utf16("[General]\nKey=1\n"), vec![b'x']].concat(),
            ),
        ];
        for (content, expected) in cases {
            assert_eq!(edited(content, "1"), expected, "{content:?}");
        }
    }

    #[test]
    fn a_file_is_written_back_byte_for_byte() {
        let cases: [&[u8]; 5] = [
            b"",
            b"\xef\xbb\xbfa\r\nb",
            b"\x00\xff\x81\n\r",
            UTF16_BOM,
            b"\xff\xfea\x00b",
        ];
        for content in cases {
            assert_eq!(Document::parse(content).to_bytes(), content);
        }
    }
}
