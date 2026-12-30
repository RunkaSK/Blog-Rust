use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

// EDITSTREAM has 4-byte packing even on Win64. The callback and its cookie
// remain valid throughout synchronous EM_STREAMIN / EM_STREAMOUT.
#[repr(C, packed(4))]
struct Stream {
    cookie: usize,
    error: u32,
    callback: unsafe extern "system" fn(usize, *mut u8, i32, *mut i32) -> u32,
}
unsafe extern "system" fn receive(cookie: usize, buf: *mut u8, n: i32, used: *mut i32) -> u32 {
    let output = &mut *(cookie as *mut Vec<u8>);
    if n < 0 || output.try_reserve(n as usize).is_err() {
        return 1;
    }
    if n > 0 {
        output.extend_from_slice(std::slice::from_raw_parts(buf, n as usize));
    }
    *used = n;
    0
}
unsafe extern "system" fn supply(cookie: usize, buf: *mut u8, n: i32, used: *mut i32) -> u32 {
    let input = &mut *(cookie as *mut &[u8]);
    let size = input.len().min(n.max(0) as usize);
    if size > 0 {
        std::ptr::copy_nonoverlapping(input.as_ptr(), buf, size);
    }
    *input = &input[size..];
    *used = size as i32;
    0
}
fn path(source: &Path) -> Option<PathBuf> {
    let mut h = DefaultHasher::new();
    source.hash(&mut h);
    Some(
        appearance::data_dir()?
            .join("Estilos")
            .join(format!("{:016x}.rtf", h.finish())),
    )
}
pub fn save(editor: Handle, source: &Path) -> bool {
    let Some(p) = path(source) else {
        return false;
    };
    let mut data = Vec::<u8>::new();
    let mut stream = Stream {
        cookie: &mut data as *mut _ as usize,
        error: 0,
        callback: receive,
    };
    unsafe {
        SendMessageW(editor, 0x44a, 3, &mut stream as *mut _ as isize);
    }
    stream.error == 0
        && data.starts_with(b"{\\rtf")
        && fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| document::write(&p, &data))
            .is_ok()
}
pub fn read(source: &Path) -> Option<Vec<u8>> {
    fs::read(path(source)?)
        .ok()
        .filter(|v| v.starts_with(b"{\\rtf"))
}
pub fn restore(editor: Handle, mut data: &[u8]) -> bool {
    let mut stream = Stream {
        cookie: &mut data as *mut _ as usize,
        error: 0,
        callback: supply,
    };
    unsafe {
        SendMessageW(editor, 0x449, 2, &mut stream as *mut _ as isize);
    }
    stream.error == 0
}
pub fn remove(source: &Path) {
    if let Some(p) = path(source) {
        let _ = fs::remove_file(p);
    }
}
impl App {
    pub fn mark_styled(&self, hwnd: Handle) {
        if let Some(t) = self.tabs.borrow_mut().iter_mut().find(|t| t.editor == hwnd) {
            t.document.styled = true;
        }
        self.editor_changed(hwnd);
    }
}

pub fn plain(editor: Handle, mut data: &[u8]) -> bool {
    let mut stream = Stream {
        cookie: &mut data as *mut _ as usize,
        error: 0,
        callback: supply,
    };
    unsafe {
        SendMessageW(
            editor,
            0x449,
            (65001 << 16) | 0x21,
            &mut stream as *mut _ as isize,
        );
    }
    stream.error == 0 && data.is_empty()
}
