use super::*;
use std::ptr::null;

const EM_GETTEXTEX: u32 = 0x045E;
const EM_GETTEXTLENGTHEX: u32 = 0x045F;
const UTF16: u32 = 1200;
pub const STATUS_TIMER: usize = 2;

#[repr(C)]
struct TextLength {
    flags: u32,
    codepage: u32,
}

#[repr(C)]
struct GetText {
    bytes: u32,
    flags: u32,
    codepage: u32,
    default_char: *const u8,
    used_default: *mut i32,
}

#[repr(C)]
struct CharacterFormat {
    size: u32,
    mask: u32,
    effects: u32,
    height: i32,
    offset: i32,
    color: u32,
    charset: u8,
    pitch: u8,
    face: [u16; 32],
}

#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Selection {
    pub start: i32,
    pub end: i32,
}

pub fn selection(editor: Handle) -> Selection {
    let mut range = Selection::default();
    unsafe {
        SendMessageW(
            editor,
            EM_EXGETSEL,
            0,
            &mut range as *mut Selection as isize,
        );
    }
    range
}

pub fn select_range(editor: Handle, range: Selection) {
    unsafe {
        SendMessageW(editor, EM_EXSETSEL, 0, &range as *const Selection as isize);
        SendMessageW(editor, EM_SCROLLCARET, 0, 0);
    }
}

// RichEdit indexes a paragraph break as one UTF-16 unit. Keep that representation
// while computing positions and convert line endings only at the file boundary.
pub fn units(editor: Handle) -> Result<Vec<u16>, &'static str> {
    let length = TextLength {
        flags: 2 | 8,
        codepage: UTF16,
    };
    let count = unsafe {
        SendMessageW(
            editor,
            EM_GETTEXTLENGTHEX,
            &length as *const TextLength as usize,
            0,
        )
    };
    if count < 0 || count > i32::MAX as isize - 1 {
        return Err("No se pudo medir el texto.");
    }
    let mut buffer = vec![0u16; count as usize + 1];
    let request = GetText {
        bytes: (buffer.len() * 2) as u32,
        flags: 0,
        codepage: UTF16,
        default_char: null(),
        used_default: null_mut(),
    };
    let read = unsafe {
        SendMessageW(
            editor,
            EM_GETTEXTEX,
            &request as *const GetText as usize,
            buffer.as_mut_ptr() as isize,
        )
    };
    if read != count {
        return Err("No se pudo leer todo el texto de la pestaña.");
    }
    buffer.truncate(read as usize);
    Ok(buffer)
}

#[derive(Default)]
pub struct Metrics {
    pub(super) data: Vec<u16>,
    length: usize,
    words: usize,
    breaks: Vec<usize>,
    trailing_surrogates: Vec<usize>,
}

impl Metrics {
    pub(super) fn lines(&self) -> usize {
        self.breaks.len() + 1
    }
    fn measure(units: &[u16]) -> Self {
        let mut result = Self {
            length: units.len(),
            ..Self::default()
        };
        let mut in_word = false;
        for ch in char::decode_utf16(units.iter().copied()).flatten() {
            if ch.is_whitespace() {
                in_word = false;
            } else if !in_word && ch.is_alphanumeric() {
                result.words += 1;
                in_word = true;
            }
        }
        for (i, &unit) in units.iter().enumerate() {
            match unit {
                10 | 13 => result.breaks.push(i),
                0xDC00..=0xDFFF => result.trailing_surrogates.push(i),
                _ => {}
            }
        }
        result
    }

    // Preserve the counts and indexes outside the edited paragraphs. A line
    // break is always a word boundary and cannot split a surrogate pair.
    fn update(mut self, data: Vec<u16>) -> Self {
        let old = &self.data;
        let common = old.iter().zip(&data).take_while(|(a, b)| a == b).count();
        if common == old.len() && common == data.len() {
            return self;
        }
        let left = old[..common]
            .iter()
            .rposition(|&c| c == 13)
            .map_or(0, |p| p + 1);
        let same = old[common..]
            .iter()
            .rev()
            .zip(data[common..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let right = old.len() - same;
        let end = old[right..]
            .iter()
            .position(|&c| c == 13)
            .map_or(old.len(), |i| right + i + 1);
        let new_end = data.len() - (old.len() - end);
        let section = Self::measure(&data[left..new_end]);
        self.words = self.words - Self::measure(&old[left..end]).words + section.words;
        let adjust = |list: &mut Vec<usize>, values: Vec<usize>| {
            let lo = list.partition_point(|&p| p < left);
            let hi = list.partition_point(|&p| p < end);
            if new_end != end {
                for p in &mut list[hi..] {
                    *p = *p - end + new_end;
                }
            }
            list.splice(lo..hi, values.into_iter().map(|p| p + left));
        };
        adjust(&mut self.breaks, section.breaks);
        adjust(&mut self.trailing_surrogates, section.trailing_surrogates);
        self.length = data.len();
        self.data = data;
        self
    }

    fn chars_before(&self, offset: usize) -> usize {
        offset
            - self
                .trailing_surrogates
                .partition_point(|&pos| pos < offset)
    }

    pub(super) fn position(&self, offset: usize) -> (usize, usize, usize) {
        let offset = offset.min(self.length);
        let line = self.breaks.partition_point(|&pos| pos < offset);
        let start = if line == 0 {
            0
        } else {
            self.breaks[line - 1] + 1
        };
        (
            line + 1,
            self.chars_before(offset) - self.chars_before(start) + 1,
            self.chars_before(self.length),
        )
    }
}

impl App {
    pub fn prepare_editor(&self, editor: Handle) -> bool {
        unsafe {
            DragAcceptFiles(editor, 1);
            // Rich text in memory, plain text on disk.
            if SendMessageW(editor, EM_SETTEXTMODE, 2 | 8, 0) != 0 {
                return false;
            }
            if SetWindowSubclass(editor, Some(editor_proc), 1, self as *const App as usize) == 0 {
                return false;
            }
            SendMessageW(editor, EM_LIMITTEXT, 0x7FFF_FFFE, 0);
            SendMessageW(editor, WM_SETFONT, self.fonts.get()[0] as usize, 0);
            SendMessageW(editor, EM_SETEVENTMASK, 0, 1 | 0x0008_0000);
            SendMessageW(editor, EM_SETZOOM, self.zoom.get() as usize, 100);
        }
        self.color_editor(editor);
        self.wrap_editor(editor);
        true
    }

    pub fn color_editor(&self, editor: Handle) {
        let palette = appearance::palette(self.appearance.get().dark);
        let mut format: CharacterFormat = unsafe { std::mem::zeroed() };
        format.size = size_of::<CharacterFormat>() as u32;
        format.mask = 0x4000_0000; // CFM_COLOR
        format.color = palette.ink;
        unsafe {
            let replacing = self.replacing.replace(true);
            SendMessageW(editor, EM_SETBKGNDCOLOR, 0, palette.edit as isize);
            SendMessageW(
                editor,
                EM_SETCHARFORMAT,
                0,
                &format as *const CharacterFormat as isize,
            );
            if GetWindowTextLengthW(editor) > 0 {
                SendMessageW(
                    editor,
                    EM_SETCHARFORMAT,
                    4,
                    &format as *const CharacterFormat as isize,
                );
            }
            self.replacing.set(replacing);
            InvalidateRect(editor, null(), 1);
        }
    }

    pub fn wrap_editor(&self, editor: Handle) {
        self.wrap_as(editor, self.language_of(editor) > 0);
    }
    pub fn wrap_as(&self, editor: Handle, code: bool) {
        let wrap = if code {
            self.options.get().flags[7]
        } else {
            self.appearance.get().wrap
        };
        unsafe {
            SendMessageW(editor, EM_SETTARGETDEVICE, 0, if wrap { 0 } else { 1 });
            if wrap {
                ShowScrollBar(editor, 0, 0);
            }
        }
    }

    pub fn set_zoom(&self, zoom: i32) {
        let zoom = zoom.clamp(50, 400);
        if self.zoom.replace(zoom) == zoom {
            return;
        }
        for editor in self.editors() {
            unsafe {
                SendMessageW(editor, EM_SETZOOM, zoom as usize, 100);
            }
        }
        self.layout();
        self.queue_status(false);
    }

    pub fn queue_status(&self, changed: bool) {
        if changed {
            self.transient.set(true);
        }
        let debounce = changed
            && self
                .metrics
                .borrow()
                .as_ref()
                .is_some_and(|m| m.length >= 512 * 1024);
        if !self.status_queued.replace(true) || debounce {
            unsafe {
                SetTimer(
                    self.window.get(),
                    STATUS_TIMER,
                    if debounce {
                        240
                    } else if self.language() > 0 {
                        32
                    } else {
                        90
                    },
                    0,
                );
            }
        }
    }

    pub fn update_status(&self) {
        unsafe {
            KillTimer(self.window.get(), STATUS_TIMER);
        }
        self.status_queued.set(false);
        let editor = self.active_editor();
        if editor == 0 {
            return;
        }
        let changed = self.transient.get() || self.metrics.borrow().is_none();
        if changed {
            let Ok(units) = self
                .loaded
                .take()
                .filter(|(h, _)| *h == editor)
                .map_or_else(|| units(editor), |(_, u)| Ok(u))
            else {
                return;
            };
            let metrics = if let Some(previous) = self.metrics.take() {
                previous.update(units)
            } else {
                let mut m = Metrics::measure(&units);
                m.data = units;
                m
            };
            self.transient.set(false);
            self.metrics.replace(Some(metrics));
            self.update_name(self.active.get());
            self.invalidate_code();
            // RichEdit may defer line layout after a paste or a tab switch.
            if self.wrapped() {
                unsafe {
                    SendMessageW(editor, 0x00BA, 0, 0);
                }
            } // EM_GETLINECOUNT
            self.scroll.refresh();
        }
        self.update_hits(changed);
        if self.language() == 0 {
            self.refresh_tools();
        }
        let selected = selection(editor);
        let caret = selected.end.max(0) as usize;
        let (line, column, characters) = self.metrics.borrow().as_ref().unwrap().position(caret);
        let words = self.metrics.borrow().as_ref().unwrap().words;
        let saved = {
            let tabs = self.tabs.borrow();
            let tab = &tabs[self.active.get()];
            !tab.dirty && tab.document.path.is_some()
        };
        let state = if self.save_error.get() == editor {
            "Error al guardar"
        } else if saved {
            "✓ Guardado"
        } else {
            "● Sin guardar"
        };
        let zoom = self.zoom.get();
        let mut bounds = Rect::default();
        unsafe {
            GetClientRect(self.status.get(), &mut bounds);
        }
        let label = if self.recovery_failed() {
            "No se pudo guardar la sesión. Guarda tus cambios.".to_owned()
        } else if self.language() > 0 {
            let o = self.options.get();
            let indent = if o.spaces { "Espacios" } else { "Tab" };
            let lang = code::LANGUAGES[self.language()];
            let encoding = self.tabs.borrow()[self.active.get()]
                .document
                .format
                .label();
            format!(
                "Ln {line}, Col {column} │ {indent} {} │ {lang} ▾ │ {encoding} │ {zoom}% │ {state}",
                o.indent
            )
        } else if selected.end > selected.start {
            let metrics = self.metrics.borrow();
            let u = &metrics.as_ref().unwrap().data;
            let part = Metrics::measure(u.get(selected.start as usize..caret).unwrap_or_default());
            let n = part.chars_before(part.length);
            let w = part.words;
            let short = bounds.right < self.scale(580);
            let selected = if short {
                "sel."
            } else if n == 1 {
                "seleccionado"
            } else {
                "seleccionados"
            };
            let word = if short {
                "pal."
            } else if w == 1 {
                "palabra"
            } else {
                "palabras"
            };
            format!("Ln {line}, Col {column} │ {n} {selected} │ {w} {word} │ {zoom}% │ {state}")
        } else if bounds.right < self.scale(580) {
            format!("Ln {line}, Col {column}  │  {characters} car.  │  {words} pal.  │  {zoom}%  │  {state}")
        } else {
            let chars_label = if characters == 1 {
                "carácter"
            } else {
                "caracteres"
            };
            let words_label = if words == 1 { "palabra" } else { "palabras" };
            format!("Ln {line}, Col {column}    │    {characters} {chars_label}    │    {words} {words_label}    │    {zoom}%    │    {state}")
        };
        unsafe {
            SetWindowTextW(self.status.get(), wide(&label).as_ptr());
            InvalidateRect(self.status.get(), null(), 0);
        }
    }
}

unsafe extern "system" fn editor_proc(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    _: usize,
    data: usize,
) -> isize {
    if message == WM_DROPFILES {
        let app = &*(data as *const App);
        return SendMessageW(app.window.get(), message, wparam, lparam);
    }
    if message == WM_MOUSEWHEEL && wparam & 0x0008 != 0 {
        let app = &*(data as *const App);
        let delta = app.wheel_remainder.get() + (wparam >> 16) as i16 as i32;
        app.wheel_remainder.set(delta % 120);
        app.set_zoom(app.zoom.get() + delta / 120 * 10);
        return 0;
    }
    let app = &*(data as *const App);
    if message == 0x102 && app.code_char(window, wparam) {
        return 0;
    }
    // View settings can emit synchronous EN_CHANGE in rich-text mode.
    if matches!(message, WM_SETFONT | 0xcb | EM_SETTARGETDEVICE | EM_SETZOOM) {
        let old = app.replacing.replace(true);
        let result = DefSubclassProc(window, message, wparam, lparam);
        app.replacing.set(old);
        return result;
    }
    if message == WM_PASTE {
        return SendMessageW(window, 0x440, 13, 0);
    }
    const PAINT_DELAY: usize = 0x4129;
    if message == WM_TIMER && wparam == PAINT_DELAY {
        KillTimer(window, PAINT_DELAY);
        if app.scrolling.get() == window {
            app.scrolling.set(0);
            InvalidateRect(window, null(), 0);
        }
        return 0;
    }
    if matches!(
        message,
        WM_MOUSEWHEEL | WM_VSCROLL | 0x114 | EM_SETSCROLLPOS | EM_SCROLLCARET
    ) && app.language_of(window) > 0
        && app
            .metrics
            .try_borrow()
            .ok()
            .is_some_and(|m| m.as_ref().is_some_and(|m| m.length > 512 * 1024))
    {
        if SetTimer(window, PAINT_DELAY, 55, 0) != 0 {
            app.scrolling.set(window);
        }
    }
    let result = DefSubclassProc(window, message, wparam, lparam);
    if message == WM_PRINTCLIENT || (message == WM_PAINT && app.scrolling.get() != window) {
        app.paint_code(
            window,
            if message == WM_PAINT {
                0
            } else {
                wparam as Handle
            },
        );
    } else if matches!(
        message,
        WM_MOUSEWHEEL | WM_VSCROLL | 0x114 | EM_SETSCROLLPOS | EM_SCROLLCARET
    ) && app.language_of(window) > 0
    {
        InvalidateRect(window, null(), 0);
    }
    if matches!(
        message,
        WM_PAINT
            | WM_MOUSEWHEEL
            | WM_VSCROLL
            | EM_SCROLLCARET
            | EM_SETSCROLLPOS
            | WM_KEYDOWN
            | WM_SIZE
    ) {
        let app = &*(data as *const App);
        app.scroll.refresh();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_and_replacing_lines_matches_full_measurement() {
        let mut current = Metrics::default();
        for s in [
            "Hola 🦀\run dos\rtres",
            "Hola a todos 🦀\run dos\rtres",
            "Hola 🦀\run\r🦀\rtres",
            "Hola 🦀\run\r🦀\rtres\r",
            "Hola 😃",
            "",
            "x\r",
            "\r",
            "\r",
        ] {
            let data: Vec<_> = s.encode_utf16().collect();
            let full = Metrics::measure(&data);
            current = current.update(data);
            assert_eq!(current.words, full.words);
            for p in 0..=current.length {
                assert_eq!(current.position(p), full.position(p));
            }
        }
    }
    #[test]
    fn logical_columns_include_unicode_and_ignore_visual_wrapping() {
        let input: Vec<_> = "á🦀\r🦀z".encode_utf16().collect();
        let metrics = Metrics::measure(&input);
        assert_eq!(metrics.position(3), (1, 3, 5));
        assert_eq!(metrics.position(4), (2, 1, 5));
        assert_eq!(metrics.position(7), (2, 3, 5));
    }
}
