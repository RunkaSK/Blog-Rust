use crate::{appearance, document};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const MAGIC: &[u8] = b"BlogRustDraft1\n";

pub struct Draft {
    pub record: PathBuf,
    pub original: Option<PathBuf>,
    pub bytes: Vec<u8>,
}

fn dir() -> Option<PathBuf> {
    appearance::data_dir().map(|path| path.join("Borradores"))
}

pub fn new_record() -> Option<PathBuf> {
    static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    Some(dir()?.join(format!("{now}-{}-{sequence}.draft", std::process::id())))
}

pub fn save(record: &Path, original: Option<&Path>, bytes: &[u8]) -> io::Result<()> {
    let parent = record.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    let path: Vec<u16> = original
        .map(|value| value.as_os_str().encode_wide().collect())
        .unwrap_or_default();
    let length = u32::try_from(path.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut payload = Vec::with_capacity(MAGIC.len() + 4 + path.len() * 2 + bytes.len());
    payload.extend_from_slice(MAGIC);
    payload.extend_from_slice(&length.to_le_bytes());
    payload.extend(path.into_iter().flat_map(u16::to_le_bytes));
    payload.extend_from_slice(bytes);
    document::write(record, &payload)
}

fn header(record: &Path) -> Option<(fs::File, PathBuf)> {
    use std::io::Read;
    let mut file = fs::File::open(record).ok()?;
    let mut magic = [0; MAGIC.len()];
    file.read_exact(&mut magic).ok()?;
    if magic != MAGIC {
        return None;
    }
    let mut length = [0; 4];
    file.read_exact(&mut length).ok()?;
    let length = u32::from_le_bytes(length) as usize;
    if length > 32768 {
        return None;
    }
    let mut name = vec![0; length * 2];
    file.read_exact(&mut name).ok()?;
    let units: Vec<_> = name
        .chunks_exact(2)
        .map(|v| u16::from_le_bytes([v[0], v[1]]))
        .collect();
    let path = PathBuf::from(OsString::from_wide(&units));
    Some((file, path))
}
pub fn group(record: &Path) -> Option<PathBuf> {
    let path = header(record)?.1;
    if path.as_os_str().is_empty() {
        Some(PathBuf::from(record.file_stem()?.to_str()?.get(24..)?))
    } else {
        Some(path)
    }
}
pub fn preview(record: &Path) -> Option<String> {
    use std::io::Read;
    let (file, path) = header(record)?;
    let label = path.file_name().map_or_else(
        || "Sin título".to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut sample = Vec::new();
    file.take(256).read_to_end(&mut sample).ok()?;
    // The preview may end in the middle of a multibyte character.
    if sample.len() == 256 {
        if sample.starts_with(&[255, 254]) || sample.starts_with(&[254, 255]) {
            if document::decode(&sample).is_err() {
                sample.truncate(254);
            }
        } else if let Err(error) = std::str::from_utf8(&sample) {
            if error.error_len().is_none() {
                sample.truncate(error.valid_up_to());
            }
        }
    }
    let preview = document::decode(&sample)
        .ok()
        .map(|(s, _)| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    let short: String = preview.chars().take(42).collect();
    Some(format!("{label}    {short}"))
}

pub fn read(record: PathBuf) -> Option<Draft> {
    let payload = fs::read(&record).ok()?;
    let data = payload.strip_prefix(MAGIC)?;
    let length = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;
    let boundary = 4 + length.checked_mul(2)?;
    let path: Vec<u16> = data
        .get(4..boundary)?
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let original = if path.is_empty() {
        None
    } else {
        let path = PathBuf::from(OsString::from_wide(&path));
        if !path.is_absolute() {
            return None;
        }
        Some(path)
    };
    Some(Draft {
        record,
        original,
        bytes: data.get(boundary..)?.to_vec(),
    })
}

pub fn load() -> Vec<Draft> {
    let Some(entries) = dir().and_then(|dir| fs::read_dir(dir).ok()) else {
        return Vec::new();
    };
    let mut records: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "draft")
        })
        .collect();
    records.sort();
    records.into_iter().filter_map(read).collect()
}

pub fn remove(record: Option<&Path>) {
    if let Some(record) = record {
        let _ = fs::remove_file(record);
        crate::styles::remove(record);
    }
}
