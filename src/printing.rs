use crate::wide;
use crate::win32::*;
use std::ptr::null;

#[repr(C)]
struct PrintDialog {
    size: u32,
    owner: Handle,
    mode: Handle,
    names: Handle,
    dc: Handle,
    flags: u32,
    from: u16,
    to: u16,
    min: u16,
    max: u16,
    copies: u16,
    instance: Handle,
    data: isize,
    print_hook: usize,
    setup_hook: usize,
    print_template: *const u16,
    setup_template: *const u16,
    print_handle: Handle,
    setup_handle: Handle,
}

#[repr(C)]
struct DocInfo {
    size: i32,
    name: *const u16,
    output: *const u16,
    datatype: *const u16,
    flags: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn PrintDlgW(dialog: *mut PrintDialog) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalFree(memory: Handle) -> Handle;
}
#[link(name = "gdi32")]
extern "system" {
    fn DeleteDC(dc: Handle) -> i32;
    fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
    fn StartDocW(dc: Handle, info: *const DocInfo) -> i32;
    fn StartPage(dc: Handle) -> i32;
    fn EndPage(dc: Handle) -> i32;
    fn EndDoc(dc: Handle) -> i32;
    fn AbortDoc(dc: Handle) -> i32;
}

impl Drop for PrintDialog {
    fn drop(&mut self) {
        unsafe {
            if self.mode != 0 {
                GlobalFree(self.mode);
            }
            if self.names != 0 {
                GlobalFree(self.names);
            }
            if self.dc != 0 {
                DeleteDC(self.dc);
            }
        }
    }
}

pub fn print(
    owner: Handle,
    name: &str,
    text: &str,
    family: &str,
    size: i32,
) -> Result<(), &'static str> {
    let mut dialog: PrintDialog = unsafe { std::mem::zeroed() };
    dialog.size = size_of::<PrintDialog>() as u32;
    dialog.owner = owner;
    dialog.flags = 0x0100 | 0x0004 | 0x0008 | 0x0004_0000;
    dialog.copies = 1;
    unsafe {
        if PrintDlgW(&mut dialog) == 0 {
            return if CommDlgExtendedError() == 0 {
                Ok(())
            } else {
                Err("No se pudo abrir el cuadro de impresión.")
            };
        }
        let dc = dialog.dc;
        if dc == 0 {
            return Err("No se pudo conectar con la impresora.");
        }
        let name = wide(name);
        let family = wide(family);
        let dpi_x = GetDeviceCaps(dc, 88);
        let dpi_y = GetDeviceCaps(dc, 90);
        let width = GetDeviceCaps(dc, 8);
        let height = GetDeviceCaps(dc, 10);
        let margin_x = (dpi_x / 3).min(width / 8);
        let margin_y = (dpi_y / 3).min(height / 8);
        let rect = Rect {
            left: margin_x,
            top: margin_y,
            right: width - margin_x,
            bottom: height - margin_y,
        };
        let font = CreateFontW(
            -(dpi_y * size / 72),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            0,
            0,
            family.as_ptr(),
        );
        if font == 0 {
            return Err("No se pudo preparar la fuente para imprimir.");
        }
        let previous = SelectObject(dc, font);
        let info = DocInfo {
            size: size_of::<DocInfo>() as i32,
            name: name.as_ptr(),
            output: null(),
            datatype: null(),
            flags: 0,
        };
        let success = if StartDocW(dc, &info) <= 0 {
            false
        } else if print_pages(dc, text, rect) {
            EndDoc(dc) > 0
        } else {
            AbortDoc(dc);
            false
        };
        SelectObject(dc, previous);
        DeleteObject(font);
        if success {
            Ok(())
        } else {
            Err("No se pudo completar la impresión.")
        }
    }
}

const TEXT_FLAGS: u32 = 0x0010 | 0x0040 | 0x0800 | 0x2000;

unsafe fn print_pages(dc: Handle, text: &str, rect: Rect) -> bool {
    let units: Vec<_> = text.encode_utf16().collect();
    let mut start = 0;
    loop {
        if StartPage(dc) <= 0 {
            return false;
        }
        SetTextColor(dc, 0);
        SetBkMode(dc, 1);
        let mut page = rect;
        let end = start + fitting_text(dc, &units[start..], rect);
        if end > start {
            DrawTextW(
                dc,
                units[start..end].as_ptr(),
                (end - start) as i32,
                &mut page,
                TEXT_FLAGS,
            );
        } else if start < units.len() {
            return false;
        }
        if EndPage(dc) <= 0 {
            return false;
        }
        if end == units.len() {
            return true;
        }
        start = end;
    }
}

unsafe fn fitting_text(dc: Handle, text: &[u16], rect: Rect) -> usize {
    let (mut low, mut high) = (0, text.len() + 1);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        let mut measure = rect;
        let needed = DrawTextW(
            dc,
            text.as_ptr(),
            middle as i32,
            &mut measure,
            TEXT_FLAGS | 0x0400,
        );
        if needed > rect.bottom - rect.top {
            high = middle;
        } else {
            low = middle;
        }
    }
    if low < text.len() && low > 0 {
        // Prefer a natural page break and never split a CRLF pair or surrogate pair.
        let search_start = low.saturating_sub(80);
        if let Some(position) = text[search_start..low]
            .iter()
            .rposition(|unit| matches!(*unit, 0x0a | 0x20 | 0x09))
        {
            return search_start + position + 1;
        }
        if (0xDC00..=0xDFFF).contains(&text[low]) || (text[low - 1] == 0x0d && text[low] == 0x0a) {
            low -= 1;
        }
    }
    low
}
