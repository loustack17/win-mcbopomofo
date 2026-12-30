//! A settings file in the INI format that the Windows profile functions read and
//! write. Editing it keeps every byte that the edit is not about.

use std::ops::Range;

use crate::LINE_END;

const UTF16_BOM: &[u8] = &[0xFF, 0xFE];
const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

#[derive(Debug)]
pub struct Document {
    bom: &'static [u8],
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
        let bom = [UTF16_BOM, UTF8_BOM]
            .into_iter()
            .find(|bom| content.starts_with(bom))
            .unwrap_or_default();
        let body = &content[bom.len()..];
        let is_utf16 = bom == UTF16_BOM;
        let (units, odd_byte) = if is_utf16 {
            let (pairs, rest) = body.as_chunks::<2>();
            let units = pairs.iter().copied().map(u16::from_le_bytes);
            (units.collect(), rest.first().copied())
        } else {
            (body.iter().copied().map(u16::from).collect(), None)
        };
        Self {
            bom,
            is_utf16,
            units,
            odd_byte,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = self.bom.to_vec();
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
        let close = units.iter().rposition(|&unit| is(unit, b']'))?;
        Some(self.trim(line.start + 1..line.start + close))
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

fn is(unit: u16, byte: u8) -> bool {
    unit == u16::from(byte)
}
