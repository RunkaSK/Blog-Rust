use super::*;
use editor::{select_range, selection, Selection};
pub const NAMES: [&str; 8] = [
    "Encabezado",
    "Lista",
    "Negrita",
    "Cursiva",
    "Tachado",
    "Enlace",
    "Tabla",
    "Quitar formato",
];
#[repr(C)]
struct Measure {
    kind: u32,
    id: u32,
    item: u32,
    width: u32,
    height: u32,
    data: usize,
}
#[repr(C)]
struct MenuInfo {
    size: u32,
    mask: u32,
    style: u32,
    max: u32,
    brush: Handle,
    help: u32,
    data: usize,
}
#[repr(C)]
struct Entry {
    size: u32,
    mask: u32,
    kind: u32,
    state: u32,
    id: u32,
    sub: Handle,
    checked: Handle,
    unchecked: Handle,
    data: usize,
    text: *const u16,
    len: u32,
    image: Handle,
}
#[link(name = "user32")]
extern "system" {
    fn SetMenuInfo(menu: Handle, info: *const MenuInfo) -> i32;
    fn SetMenuItemInfoW(menu: Handle, pos: u32, by_position: i32, item: *const Entry) -> i32;
}
impl App {
    // Native menus remain synchronous. Item data holds one-based indices, never borrowed strings.
    pub unsafe fn setup_menu(&self, menu: Handle, items: &[(u16, &str)]) {
        let dark = self.appearance.get().dark;
        let info = MenuInfo {
            size: size_of::<MenuInfo>() as u32,
            mask: 0x12,
            style: 0x80000000,
            max: 0,
            brush: self.brushes.get()[0],
            help: 0,
            data: 0,
        };
        if dark {
            SetMenuInfo(menu, &info);
        }
        self.menu_labels
            .replace(items.iter().map(|(_, s)| s.replace("&&", "&")).collect());
        for (i, &(id, text)) in items.iter().enumerate() {
            if AppendMenuW(
                menu,
                if id == 0 {
                    if dark {
                        3
                    } else {
                        0x800
                    }
                } else {
                    0
                },
                id as usize,
                wide(text).as_ptr(),
            ) != 0
                && dark
            {
                let entry = Entry {
                    size: size_of::<Entry>() as u32,
                    mask: 0x120, // MIIM_FTYPE | MIIM_DATA
                    kind: 0x100,
                    state: 0,
                    id: 0,
                    sub: 0,
                    checked: 0,
                    unchecked: 0,
                    data: i + 1,
                    text: null(),
                    len: 0,
                    image: 0,
                };
                SetMenuItemInfoW(menu, i as u32, 1, &entry);
            }
        }
    }
    // WM_MEASUREITEM supplies a writable MEASUREITEMSTRUCT for this message only.
    pub unsafe fn measure_menu(&self, l: isize) -> isize {
        let m = &mut *(l as *mut Measure);
        if m.kind != 1 {
            return 0;
        }
        let labels = self.menu_labels.borrow();
        let Some(label) = labels.get(m.data.wrapping_sub(1)) else {
            return 0;
        };
        if label.is_empty() {
            m.width = 1;
            m.height = self.scale(7) as u32;
            return 1;
        }
        let dc = GetDC(self.window.get());
        let prev = SelectObject(dc, self.fonts.get()[1]);
        let mut width = self.scale(32);
        for part in label.split('\t') {
            let mut r = Rect::default();
            DrawTextW(dc, wide(part).as_ptr(), -1, &mut r, 0x420 | 0x800);
            width += r.right + self.scale(16);
        }
        SelectObject(dc, prev);
        ReleaseDC(self.window.get(), dc);
        m.width = width.clamp(self.scale(172), self.scale(510)) as u32;
        m.height = self.scale(28) as u32;
        1
    }
    pub unsafe fn paint_menu(&self, item: &DrawItem) {
        let labels = self.menu_labels.borrow();
        let Some(label) = labels.get(item.data.wrapping_sub(1)) else {
            return;
        };
        let pal = appearance::palette(self.appearance.get().dark);
        let r = item.rect;
        chrome::shape(
            item.dc,
            r,
            if item.state & 1 != 0 {
                pal.pressed
            } else {
                pal.surface
            },
            1,
        );
        if label.is_empty() {
            let y = (r.top + r.bottom) / 2;
            chrome::shape(
                item.dc,
                Rect {
                    left: r.left + self.scale(10),
                    right: r.right - self.scale(10),
                    top: y,
                    bottom: y + 1,
                },
                pal.border,
                1,
            );
            return;
        }
        let (title, key) = label.split_once('\t').unwrap_or((label, ""));
        let mut area = Rect {
            left: r.left + self.scale(13),
            right: r.right - self.scale(14),
            ..r
        };
        if !key.is_empty() {
            let f = SelectObject(item.dc, self.fonts.get()[2]);
            let mode = SetBkMode(item.dc, 1);
            let color = SetTextColor(item.dc, pal.muted);
            DrawTextW(item.dc, wide(key).as_ptr(), -1, &mut area, 0x826);
            SetTextColor(item.dc, color);
            SetBkMode(item.dc, mode);
            SelectObject(item.dc, f);
            area.right -= self.scale(key.chars().count() as i32 * 6 + 8);
        }
        chrome::label(item.dc, area, self.fonts.get()[1], pal.ink, title, false);
    }
    pub unsafe fn layout_tools(&self, width: i32, show: bool) -> i32 {
        let w = [49, 49, 32, 32, 32, 34, 48, 34];
        let full = self.scale(w.iter().sum());
        let narrow = width < self.scale(245) + full;
        let mut x = if narrow {
            (width - full) / 2
        } else {
            ((width - full) / 2).max(self.scale(200))
        };
        for (i, button) in self.tools.get().into_iter().enumerate() {
            if show {
                MoveWindow(
                    button,
                    x,
                    self.scale(if narrow { 65 } else { 36 }),
                    self.scale(w[i]),
                    self.scale(26),
                    1,
                );
                x += self.scale(w[i]);
            }
            ShowWindow(button, if show { SW_SHOW } else { SW_HIDE });
        }
        if show && narrow {
            30
        } else {
            0
        }
    }
    pub unsafe fn paint_tool(&self, item: &DrawItem) {
        let i = item.id as usize - 300;
        let p = appearance::palette(self.appearance.get().dark);
        let dc = item.dc;
        let mut r = item.rect;
        FillRect(dc, &r, self.brushes.get()[0]);
        let active =
            (2..=4).contains(&i) && current_effects(self.active_editor()) & EFFECTS[i - 2] != 0;
        if active
            || item.state & 1 != 0
            || self.hovered.get() == item.window
            || item.state & 16 != 0
        {
            chrome::shape(
                dc,
                r,
                if active || item.state & 1 != 0 {
                    p.pressed
                } else {
                    p.hover
                },
                self.scale(7),
            );
        }
        let f = self.fonts.get();
        if matches!(i, 0 | 1 | 6) {
            let split = r.right - self.scale(17);
            chrome::label(
                dc,
                Rect { left: split, ..r },
                f[3],
                p.muted,
                "\u{e70d}",
                true,
            );
            r.right = split;
        }
        let glyph = [
            "H1", "\u{e8fd}", "B", "I", "S", "\u{e71b}", "\u{e80a}", "\u{e75c}",
        ][i];
        // label restores the previous GDI font before the temporary one is released.
        let custom = if (2..=4).contains(&i) {
            CreateFontW(
                -self.scale(16),
                0,
                0,
                0,
                if i == 2 { 700 } else { 400 },
                (i == 3) as u32,
                0,
                (i == 4) as u32,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            )
        } else {
            0
        };
        chrome::label(
            dc,
            r,
            if custom != 0 {
                custom
            } else if i == 0 {
                f[1]
            } else {
                f[4]
            },
            p.ink,
            glyph,
            true,
        );
        if custom != 0 {
            DeleteObject(custom);
        }
    }

    pub fn format_text(&self, id: u16) {
        if self.language() != 0 || self.show_settings.get() {
            return;
        }
        let anchor = self.tools.get()[id as usize - 300];
        let cmd = match id {
            300 => self.choose(
                anchor,
                &[
                    (1, "Título 1"),
                    (2, "Título 2"),
                    (3, "Título 3"),
                    (4, "Párrafo"),
                ],
            ),
            301 => self.choose(
                anchor,
                &[(5, "Viñetas"), (6, "Numeración"), (7, "Sin lista")],
            ),
            306 => self.choose(
                anchor,
                &[(8, "Tabla de 2 columnas"), (9, "Tabla de 3 columnas")],
            ),
            _ => id,
        };
        if cmd == 0 {
            return;
        }
        let hwnd = self.active_editor();
        self.focus_editor();
        let sel = selection(hwnd);
        let body = appearance::SIZES[self.appearance.get().size] * 20;
        match cmd {
            302..=304 => {
                let bit = EFFECTS[usize::from(cmd - 302)];
                set_font(hwnd, bit, !current_effects(hwnd) & bit, 0);
            }
            1..=4 | 307 => {
                let Ok(text) = editor::units(hwnd) else {
                    return;
                };
                let range = if cmd != 307 || sel.start == sel.end {
                    paragraphs(&text, sel)
                } else {
                    sel
                };
                if range != sel {
                    select_range(hwnd, range);
                }
                let height = match cmd {
                    1 => body * 2,
                    2 => body * 3 / 2,
                    3 => body * 5 / 4,
                    _ => body,
                };
                let mask = CFM_SIZE | if cmd == 307 { 0x0f } else { 1 };
                set_font(hwnd, mask, u32::from(cmd <= 3), height);
                if cmd == 307 {
                    list(hwnd, 0);
                }
                if range != sel {
                    select_range(hwnd, sel);
                }
            }
            5..=7 => list(
                hwnd,
                match cmd {
                    5 => 1,
                    6 => 2,
                    _ => 0,
                },
            ),
            305 | 8 | 9 => {
                let Some(text) = read_range(hwnd, sel) else {
                    return;
                };
                if cmd == 305 {
                    if is_url(&text) {
                        // AutoURLDetect recognizes explicit URLs without changing their text.
                        set_font(hwnd, 4, 4, 0);
                    } else {
                        let prefix = if text.is_empty() { "" } else { " " };
                        let url = format!("{prefix}https://example.com");
                        let start = sel.end + prefix.len() as i32 + 8;
                        select_range(
                            hwnd,
                            Selection {
                                start: sel.end,
                                end: sel.end,
                            },
                        );
                        replace(hwnd, &url);
                        select_range(
                            hwnd,
                            Selection {
                                start,
                                end: start + 11,
                            },
                        );
                    }
                } else {
                    let (value, first) = table(&text, (cmd - 6) as usize);
                    replace(hwnd, &value);
                    let end = selection(hwnd).end;
                    select_range(
                        hwnd,
                        Selection {
                            start: sel.start,
                            end,
                        },
                    );
                    let mut para = Para::new(0x10); // PFM_TABSTOPS
                    para.tab_count = (cmd - 7) as i16;
                    para.tabs[0] = 2160;
                    para.tabs[1] = 4320;
                    para.apply(hwnd);
                    select_range(
                        hwnd,
                        Selection {
                            start: sel.start,
                            end: sel.start + first,
                        },
                    );
                }
            }
            _ => return,
        }
        self.mark_styled(hwnd);
        self.refresh_tools();
    }

    pub fn refresh_tools(&self) {
        for &button in &self.tools.get()[2..5] {
            if button != 0 {
                unsafe {
                    InvalidateRect(button, null(), 0);
                }
            }
        }
    }

    // RichEdit notifications use four-byte packing even on 64-bit Windows.
    pub unsafe fn handle_link(&self, lparam: isize) -> isize {
        #[repr(C, packed(4))]
        struct Link {
            header: Notification,
            message: u32,
            wparam: usize,
            lparam: isize,
            range: Selection,
        }
        let link = &*(lparam as *const Link);
        if link.message != WM_LBUTTONUP || GetKeyState(VK_CONTROL) >= 0 || self.language() != 0 {
            return 0;
        }
        let range = link.range;
        if range.end.saturating_sub(range.start) > 8192 {
            return 0;
        }
        if let Some(url) = read_range(self.active_editor(), range).filter(|s| is_url(s)) {
            if ShellExecuteW(
                self.window.get(),
                wide("open").as_ptr(),
                wide(&url).as_ptr(),
                null(),
                null(),
                1,
            ) <= 32
            {
                self.error("No se pudo abrir el enlace.");
            }
            return 1;
        }
        0
    }
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        window: Handle,
        action: *const u16,
        file: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
    ) -> Handle;
}

const EFFECTS: [u32; 3] = [1, 2, 8]; // CFM_BOLD, CFM_ITALIC, CFM_STRIKEOUT
const CFM_SIZE: u32 = 0x8000_0000;
const SCF_SELECTION: usize = 1;

#[repr(C)]
#[derive(Default)]
struct FontFormat {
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

fn current_effects(hwnd: Handle) -> u32 {
    let mut font = FontFormat {
        size: size_of::<FontFormat>() as u32,
        ..Default::default()
    };
    unsafe {
        SendMessageW(hwnd, 0x043a, SCF_SELECTION, &mut font as *mut _ as isize);
    }
    font.mask & font.effects
}

fn set_font(hwnd: Handle, mask: u32, effects: u32, height: i32) {
    let font = FontFormat {
        size: size_of::<FontFormat>() as u32,
        mask,
        effects,
        height,
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            hwnd,
            EM_SETCHARFORMAT,
            SCF_SELECTION,
            &font as *const _ as isize,
        );
    }
}

// PARAFORMAT2, measurements in twips.
#[repr(C)]
#[derive(Default)]
struct Para {
    size: u32,
    mask: u32,
    numbering: u16,
    effects: u16,
    indent: i32,
    right: i32,
    offset: i32,
    alignment: u16,
    tab_count: i16,
    tabs: [i32; 32],
    spacing: [i32; 3],
    style: i16,
    line_rule: u8,
    outline: u8,
    shading: [u16; 2],
    number_start: u16,
    number_style: u16,
    number_tab: u16,
    border: [u16; 3],
}
impl Para {
    fn new(mask: u32) -> Self {
        Self {
            size: size_of::<Self>() as u32,
            mask,
            ..Default::default()
        }
    }
    fn apply(&self, hwnd: Handle) {
        unsafe {
            SendMessageW(hwnd, 0x0447, 0, self as *const _ as isize);
        }
    }
}

fn list(hwnd: Handle, numbering: u16) {
    let mut para = Para::new(0xe025); // numbering, start, style, tab and hanging indent
    para.numbering = numbering;
    if numbering != 0 {
        para.offset = 360;
        para.number_tab = 360;
        para.number_start = 1;
        if numbering == 2 {
            para.number_style = 0x200; // PFNS_PERIOD
        }
    }
    para.apply(hwnd);
}

fn replace(hwnd: Handle, text: &str) {
    unsafe {
        SendMessageW(hwnd, EM_REPLACESEL, 1, wide(text).as_ptr() as isize);
    }
}

fn read_range(hwnd: Handle, range: Selection) -> Option<String> {
    #[repr(C)]
    struct TextRange {
        range: Selection,
        text: *mut u16,
    }
    if range.start < 0 || range.end < range.start {
        return None;
    }
    if range.start == range.end {
        return Some(String::new());
    }
    let len = (range.end - range.start) as usize;
    let mut text = vec![0u16; len + 1];
    let request = TextRange {
        range,
        text: text.as_mut_ptr(),
    };
    let read = unsafe { SendMessageW(hwnd, 0x044b, 0, &request as *const _ as isize) };
    if read as usize != len {
        return None;
    }
    String::from_utf16(&text[..len]).ok()
}

fn is_url(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        && !rest.is_empty()
        && !rest.starts_with(['/', '?', '#'])
        && !value.contains(['"', '\\'])
        && !value.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn paragraphs(text: &[u16], sel: Selection) -> Selection {
    let a = (sel.start as usize).min(text.len());
    let b = (sel.end as usize).min(text.len());
    let start = text[..a]
        .iter()
        .rposition(|&v| v == 13)
        .map_or(0, |i| i + 1);
    let end = if b > a && text[b - 1] == 13 {
        b - 1
    } else {
        text[b..]
            .iter()
            .position(|&v| v == 13)
            .map_or(text.len(), |i| b + i)
    };
    Selection {
        start: start as i32,
        end: end as i32,
    }
}

fn table(selected: &str, columns: usize) -> (String, i32) {
    let first = if selected.is_empty() {
        "Columna 1".to_string()
    } else {
        selected.replace(['\t', '\r', '\n'], " ")
    };
    let len = first.encode_utf16().count() as i32;
    let mut result = first;
    for i in 2..=columns {
        result.push_str(&format!("\tColumna {i}"));
    }
    for _ in 0..2 {
        result.push('\r');
        result.push_str(&"\t".repeat(columns - 1));
    }
    (result, len)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_format_layout() {
        assert_eq!(size_of::<FontFormat>(), 92);
        assert_eq!(size_of::<Para>(), 188);
    }
    #[test]
    fn paragraph_boundary_and_unicode() {
        let text: Vec<_> = "🦀\runo\rdos".encode_utf16().collect();
        let r = paragraphs(&text, Selection { start: 4, end: 7 });
        assert_eq!((r.start, r.end), (3, 6));
        let (value, size) = table("🦀", 3);
        assert_eq!(size, 2);
        assert!(value.split('\r').all(|row| row.split('\t').count() == 3));
    }
    #[test]
    fn web_links_only() {
        assert!(is_url("https://example.org"));
        assert!(!is_url("file:///C:/Windows"));
        assert!(!is_url("http://example.org\0.exe"));
    }
}
