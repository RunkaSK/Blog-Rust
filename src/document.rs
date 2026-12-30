use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LineEnding {
    #[default]
    CrLf,
    Lf,
    Cr,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Format {
    encoding: Encoding,
    line_ending: LineEnding,
}

const WINDOWS_1252: [char; 32] = [
    '€', '\u{0081}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{008D}', 'Ž',
    '\u{008F}', '\u{0090}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{009D}',
    'ž', 'Ÿ',
];

pub fn decode(bytes: &[u8]) -> Result<(String, Format), &'static str> {
    let (text, encoding) = if let Some(content) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        let text = std::str::from_utf8(content)
            .map_err(|_| "El archivo UTF-8 contiene datos inválidos.")?;
        (text.to_owned(), Encoding::Utf8Bom)
    } else if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let little_endian = bytes[0] == 0xFF;
        let pairs = bytes[2..].chunks_exact(2);
        if !pairs.remainder().is_empty() {
            return Err("El archivo UTF-16 está incompleto.");
        }
        let units: Vec<u16> = pairs
            .map(|pair| {
                if little_endian {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            })
            .collect();
        let text = String::from_utf16(&units)
            .map_err(|_| "El archivo UTF-16 contiene datos inválidos.")?;
        (
            text,
            if little_endian {
                Encoding::Utf16Le
            } else {
                Encoding::Utf16Be
            },
        )
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        (text.to_owned(), Encoding::Utf8)
    } else {
        let text = bytes
            .iter()
            .map(|&byte| match byte {
                0x80..=0x9F => WINDOWS_1252[(byte - 0x80) as usize],
                _ => char::from(byte),
            })
            .collect();
        (text, Encoding::Windows1252)
    };

    if text.contains('\0') {
        return Err("El archivo contiene datos que no se pueden mostrar como texto.");
    }

    let line_ending = match text.find(['\r', '\n']) {
        Some(index) if text[index..].starts_with("\r\n") => LineEnding::CrLf,
        Some(index) if text.as_bytes()[index] == b'\n' => LineEnding::Lf,
        Some(_) => LineEnding::Cr,
        None => LineEnding::CrLf,
    };
    let display = text;
    Ok((
        display,
        Format {
            encoding,
            line_ending,
        },
    ))
}

impl Format {
    pub fn encode(mut self, display: &str) -> (Vec<u8>, Self) {
        let text = to_lf(display);
        let text = match self.line_ending {
            LineEnding::CrLf => text.replace('\n', "\r\n"),
            LineEnding::Lf => text,
            LineEnding::Cr => text.replace('\n', "\r"),
        };

        let bytes = match self.encoding {
            Encoding::Utf8 => text.into_bytes(),
            Encoding::Utf8Bom => [b"\xEF\xBB\xBF".as_slice(), text.as_bytes()].concat(),
            Encoding::Utf16Le => {
                let mut bytes = vec![0xFF, 0xFE];
                bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
                bytes
            }
            Encoding::Utf16Be => {
                let mut bytes = vec![0xFE, 0xFF];
                bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
                bytes
            }
            Encoding::Windows1252 => match text.chars().map(encode_windows_1252).collect() {
                Some(bytes) => bytes,
                None => {
                    self.encoding = Encoding::Utf8;
                    text.into_bytes()
                }
            },
        };
        (bytes, self)
    }
}

fn to_lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn encode_windows_1252(character: char) -> Option<u8> {
    match character as u32 {
        0..=0x7F | 0xA0..=0xFF => Some(character as u8),
        _ => WINDOWS_1252
            .iter()
            .position(|&value| value == character)
            .map(|index| index as u8 + 0x80),
    }
}

pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    let destination = match fs::canonicalize(path) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => path.to_owned(),
        Err(error) => return Err(error),
    };
    let parent = destination.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let (temporary, mut file) = loop {
        let number = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".bloc-claro-{}-{number}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };

    let result = file.write_all(contents).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&temporary, &destination));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_encoding_and_line_endings_after_an_edit() {
        let cases: &[(&[u8], &[u8])] = &[
            (b"uno\ndos", b"uno\ndos\ntres"),
            (b"\xEF\xBB\xBFuno\r\ndos", b"\xEF\xBB\xBFuno\r\ndos\r\ntres"),
            (b"\xFF\xFEa\0\r\0b\0", b"\xFF\xFEa\0\r\0b\0\r\0t\0r\0e\0s\0"),
            (b"\xFE\xFF\0a\0\n\0b", b"\xFE\xFF\0a\0\n\0b\0\n\0t\0r\0e\0s"),
            (
                b"caf\xE9\r\n\x93s\xED\x94",
                b"caf\xE9\r\n\x93s\xED\x94\r\ntres",
            ),
        ];
        for &(source, expected) in cases {
            let (mut display, format) = decode(source).unwrap();
            display.push_str("\r\ntres");
            assert_eq!(format.encode(&display).0, expected);
        }
    }

    #[test]
    fn switches_to_utf8_when_a_new_character_requires_it() {
        let (display, format) = decode(b"caf\xE9").unwrap();
        let (bytes, format) = format.encode(&(display + " 🦀"));
        assert_eq!(bytes, "café 🦀".as_bytes());
        assert_eq!(format.encoding, Encoding::Utf8);
    }

    #[test]
    fn rejects_nul_and_malformed_unicode() {
        assert!(decode(b"a\0b").is_err());
        assert!(decode(b"\xFF\xFEa").is_err());
        assert!(decode(b"\xEF\xBB\xBF\xFF").is_err());
    }
}

impl Format {
    pub fn label(self) -> &'static str {
        match self.encoding {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Windows1252 => "1252",
        }
    }
}
