use super::*;
use editor::{select_range, selection, Selection};

pub const LANGUAGES: [&str; 15] = [
    "Texto normal",
    "Rust",
    "Python",
    "JavaScript",
    "HTML",
    "CSS",
    "JSON",
    "SQL",
    "C",
    "C++",
    "PowerShell",
    "XML",
    "TOML",
    "Markdown",
    "Código",
];
pub fn extension(lang: usize) -> &'static str {
    [
        "txt", "rs", "py", "js", "html", "css", "json", "sql", "c", "cpp", "ps1", "xml", "toml",
        "md", "txt",
    ][lang]
}
pub fn detect(doc: &Document, auto: bool) -> usize {
    if doc.mode > 0 {
        return (doc.mode - 1).min(14);
    }
    if !auto {
        return 0;
    }
    let ext = doc
        .path
        .as_deref()
        .and_then(Path::extension)
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "htm" => 4,
        "h" | "hpp" => 9,
        _ => (1..14).find(|&i| extension(i) == ext).unwrap_or(0),
    }
}

fn comment(lang: usize) -> (&'static str, &'static str) {
    match lang {
        2 | 10 | 12 => ("#", ""),
        7 => ("--", ""),
        4 | 11 | 13 => ("<!--", "-->"),
        5 => ("/*", "*/"),
        _ => ("//", ""),
    }
}
fn insert(hwnd: Handle, text: &str) {
    unsafe {
        SendMessageW(hwnd, EM_REPLACESEL, 1, wide(text).as_ptr() as isize);
    }
}
fn caret(hwnd: Handle, pos: usize) {
    let end = pos as i32;
    select_range(hwnd, Selection { start: end, end });
}
fn fragment(hwnd: Handle, start: usize, end: usize) -> Option<Vec<u16>> {
    if start == end {
        return Some(Vec::new());
    }
    #[repr(C)]
    struct TextRange {
        range: Selection,
        text: *mut u16,
    }
    let mut data = vec![0; end.checked_sub(start)? + 1];
    let mut request = TextRange {
        range: Selection {
            start: start.try_into().ok()?,
            end: end.try_into().ok()?,
        },
        text: data.as_mut_ptr(),
    };
    // EM_GETTEXTRANGE is synchronous. The UTF-16 buffer includes space for the terminator.
    let n = unsafe { SendMessageW(hwnd, 0x44b, 0, &mut request as *mut TextRange as isize) };
    if n < 0 || n as usize >= data.len() {
        return None;
    }
    data.truncate(n as usize);
    Some(data)
}
fn paragraph_prefix(hwnd: Handle, pos: usize) -> Option<String> {
    let mut end = pos;
    let mut prefix = Vec::new();
    while end > 0 {
        let start = end.saturating_sub(prefix.len().max(512));
        let block = fragment(hwnd, start, end)?;
        if block.len() != end - start {
            return None;
        }
        let first = line_start(&block, block.len());
        prefix.extend(block[first..].iter().rev().copied());
        if first > 0 {
            break;
        }
        end = start;
    }
    prefix.reverse();
    Some(String::from_utf16_lossy(&prefix))
}
fn line_start(units: &[u16], pos: usize) -> usize {
    units[..pos]
        .iter()
        .rposition(|&v| v == 13)
        .map_or(0, |i| i + 1)
}
fn line_end(units: &[u16], pos: usize) -> usize {
    units[pos..]
        .iter()
        .position(|&v| v == 13)
        .map_or(units.len(), |i| pos + i)
}
impl App {
    pub fn language_of(&self, hwnd: Handle) -> usize {
        self.tabs
            .try_borrow()
            .ok()
            .and_then(|tabs| {
                tabs.iter()
                    .find(|t| t.editor == hwnd)
                    .map(|tab| detect(&tab.document, self.options.get().flags[8]))
            })
            .unwrap_or(0)
    }
    pub fn language(&self) -> usize {
        self.language_of(self.active_editor())
    }
    pub fn wrapped(&self) -> bool {
        if self.language() > 0 {
            self.options.get().flags[7]
        } else {
            self.appearance.get().wrap
        }
    }
    pub fn refresh_code_font(&self) {
        let o = self.options.get();
        let font = self.font(
            if o.code_family == 0 {
                "Consolas"
            } else {
                "Courier New"
            },
            appearance::SIZES[o.code_size] * 4 / 3,
        );
        if font != 0 {
            let previous = self.code_font.replace(font);
            for hwnd in self.editors() {
                if self.language_of(hwnd) > 0 {
                    unsafe {
                        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
                    }
                }
            }
            if previous != 0 {
                unsafe {
                    DeleteObject(previous);
                }
            }
        }
    }
    pub fn configure(&self, hwnd: Handle) {
        self.configure_as(hwnd, self.language_of(hwnd) > 0);
    }
    pub fn configure_as(&self, hwnd: Handle, code: bool) {
        let o = self.options.get();
        let font = if code {
            self.code_font.get()
        } else {
            self.fonts.get()[0]
        };
        unsafe {
            SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
            let tabs = [if code { (o.indent * 8) as i32 } else { 32 }];
            SendMessageW(hwnd, 0xcb, 1, tabs.as_ptr() as isize);
        }
        self.wrap_as(hwnd, code);
        self.color_editor(hwnd);
    }
    pub fn code_margin(&self, hwnd: Handle) -> i32 {
        if self.language_of(hwnd) == 0 || !self.options.get().flags[0] {
            return 0;
        }
        // Avoid forcing RichEdit to finish measuring every wrapped row for the gutter.
        let lines = self
            .metrics
            .borrow()
            .as_ref()
            .map(|m| m.lines())
            .or_else(|| {
                self.loaded
                    .borrow()
                    .as_ref()
                    .filter(|(h, _)| *h == hwnd)
                    .map(|(_, u)| 1 + u.iter().filter(|&&v| v == 13).count())
            })
            .unwrap_or_else(|| unsafe { SendMessageW(hwnd, 0xba, 0, 0).max(1) as usize });
        self.scale(18 + 8 * (lines.ilog10() as i32 + 1).max(3))
    }
    pub fn invalidate_code(&self) {
        if !self.transient.get() && (self.language() > 0 || self.search.visible.get()) {
            unsafe {
                InvalidateRect(self.active_editor(), null(), 0);
            }
        }
    }
    pub fn pick_mode(&self, id: u16) {
        let button = if id == MODE {
            self.buttons.get()[2]
        } else {
            self.buttons.get()[3]
        };
        let index = self.active.get();
        let mut mode = self.tabs.borrow()[index].document.mode;
        if id == PLAIN_TEXT {
            mode = 1;
        } else if id == MODE {
            let Some(choice) = self.choices(
                button,
                ["Automático", "Texto normal", "Código…"]
                    .iter()
                    .enumerate()
                    .map(|(i, label)| {
                        format!("{}{}", if i == mode.min(2) { "✓ " } else { "" }, label)
                    })
                    .collect(),
            ) else {
                return;
            };
            mode = choice;
        }
        if id == LANG || mode > 1 {
            let first = usize::from(id == MODE);
            let Some(i) = self.choices(
                button,
                LANGUAGES[first..]
                    .iter()
                    .map(|name| name.to_string())
                    .collect(),
            ) else {
                return;
            };
            mode = first + i + 1;
        }
        self.tabs.borrow_mut()[index].document.mode = mode;
        self.configure(self.active_editor());
        self.layout();
        self.invalidate_code();
    }
    pub fn code_menu(&self) -> u16 {
        let settings = self.show_settings.get();
        let anchor = if settings {
            self.panel.get()[10]
        } else {
            self.buttons.get()[3]
        };
        let flags = self.options.get().flags;
        let names = [
            "Números de línea",
            "Resaltar línea activa",
            "Coloreado de sintaxis",
            "Sangría automática",
            "Guías de indentación",
            "Cierre automático",
            "Resaltar parejas",
            "Ajuste de línea",
            "Detectar lenguaje",
        ];
        let labels: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, v)| format!("{}  {v}", if flags[i] { "✓" } else { "  " }))
            .collect();
        let mut items: Vec<(u16, &str)> = Vec::new();
        if !settings {
            items.extend([(PLAIN_TEXT, LANGUAGES[0]), (LANG, "Lenguaje…"), (0, "")]);
        }
        for (i, v) in labels.iter().enumerate() {
            items.push((220 + i as u16, v));
        }
        let o = self.options.get();
        let tab = format!("Tabulación     {}  ›", o.indent);
        items.extend([
            (0, ""),
            (229, tab.as_str()),
            (
                230,
                if o.spaces {
                    "✓ Usar espacios"
                } else {
                    "Usar espacios"
                },
            ),
            (
                231,
                if o.spaces {
                    "Usar tabulaciones"
                } else {
                    "✓ Usar tabulaciones"
                },
            ),
            (232, "Fuente de código…"),
            (233, "Tamaño de código…"),
        ]);
        if !settings {
            items.extend([
                (0, ""),
                (COMMENT, "Comentar / descomentar\tCtrl+/"),
                (DUP_LINE, "Duplicar línea\tCtrl+D"),
                (UP_LINE, "Mover arriba\tAlt+↑"),
                (DOWN_LINE, "Mover abajo\tAlt+↓"),
                (GO, "Ir a línea\tCtrl+G"),
            ]);
        }
        self.choose(anchor, &items)
    }
    pub fn line_action(&self, id: u16) {
        let hwnd = self.active_editor();
        if id == DATE {
            let mut t = [0u16; 8];
            unsafe {
                GetLocalTime(&mut t);
            }
            insert(
                hwnd,
                &format!("{:02}/{:02}/{} {:02}:{:02}", t[3], t[1], t[0], t[4], t[5]),
            );
            return;
        }
        let Ok(u) = editor::units(hwnd) else {
            return;
        };
        let sel = selection(hwnd);
        let mut start = line_start(&u, (sel.start as usize).min(u.len()));
        let mut end = line_end(
            &u,
            (sel.end as usize - usize::from(sel.end > sel.start)).min(u.len()),
        );
        let block = String::from_utf16_lossy(&u[start..end]);
        let mut dest = start;
        let replacement = match id {
            DUP_LINE => {
                dest = end + 1;
                format!("{block}\r{block}")
            }
            UP_LINE if start > 0 => {
                let prev = line_start(&u, start - 1);
                let above = String::from_utf16_lossy(&u[prev..start - 1]);
                start = prev;
                dest = prev;
                format!("{block}\r{above}")
            }
            DOWN_LINE if end < u.len() => {
                let next = line_end(&u, end + 1);
                let below = String::from_utf16_lossy(&u[end + 1..next]);
                dest += next - end;
                end = next;
                format!("{below}\r{block}")
            }
            COMMENT => {
                let (prefix, suffix) = comment(self.language());
                let undo = block
                    .split('\r')
                    .all(|s| s.trim().starts_with(prefix) && s.trim().ends_with(suffix));
                block
                    .split('\r')
                    .map(|s| {
                        let body = s.trim_start();
                        let space = &s[..s.len() - body.len()];
                        if undo {
                            let part = body
                                .strip_prefix(prefix)
                                .unwrap_or(body)
                                .trim_end()
                                .strip_suffix(suffix)
                                .unwrap_or(body);
                            format!("{space}{}", part.strip_prefix(' ').unwrap_or(part))
                        } else {
                            format!("{space}{prefix} {body}{suffix}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\r")
            }
            _ => return,
        };
        select_range(
            hwnd,
            Selection {
                start: start as i32,
                end: end as i32,
            },
        );
        insert(hwnd, &replacement);
        if id != COMMENT {
            caret(hwnd, dest);
        } else if sel.start != sel.end {
            select_range(
                hwnd,
                Selection {
                    start: start as i32,
                    end: (start + replacement.encode_utf16().count()) as i32,
                },
            );
        }
    }
    pub fn code_char(&self, hwnd: Handle, key: usize) -> bool {
        let lang = self.language_of(hwnd);
        if lang == 0 || unsafe { GetKeyState(VK_CONTROL) } < 0 {
            return false;
        }
        let Some(ch) = char::from_u32(key as u32) else {
            return false;
        };
        let opts = self.options.get();
        if ch == '\t' && opts.spaces {
            insert(hwnd, &" ".repeat(opts.indent));
            return true;
        }
        if !(ch == '\r' && opts.flags[3] || opts.flags[5] && "()[]{}\"'".contains(ch)) {
            return false;
        }
        let sel = selection(hwnd);
        let a = sel.start.max(0) as usize;
        let b = sel.end.max(sel.start).max(0) as usize;
        let next = || fragment(hwnd, b, b + 1).and_then(|v| v.first().copied());
        if ch == '\r' {
            let Some(left) = paragraph_prefix(hwnd, a) else {
                return false;
            };
            let indent: String = left
                .chars()
                .take_while(|c| matches!(c, ' ' | '\t'))
                .collect();
            let extra = if left.trim_end().ends_with(['{', '[', '('])
                || lang == 2 && left.trim_end().ends_with(':')
            {
                if opts.spaces {
                    " ".repeat(opts.indent)
                } else {
                    "\t".into()
                }
            } else {
                String::new()
            };
            let mut line = format!("\r{indent}{extra}");
            let pos = a + line.encode_utf16().count();
            if !extra.is_empty() && matches!(next(), Some(125 | 93 | 41)) {
                line.push('\r');
                line.push_str(&indent);
            }
            insert(hwnd, &line);
            caret(hwnd, pos);
            return true;
        }
        if a == b && ")]}\"'".contains(ch) && next() == Some(ch as u16) {
            caret(hwnd, a + 1);
            return true;
        }
        if matches!(ch, '\'' | '"') {
            let Some(previous) = fragment(hwnd, a.saturating_sub(2), a) else {
                return false;
            };
            let left = String::from_utf16_lossy(&previous);
            if left.ends_with('\\')
                || left.ends_with(char::is_alphanumeric)
                || ch == '\'' && matches!(lang, 1 | 6 | 12 | 13)
            {
                return false;
            }
        }
        let close = match ch {
            '(' => ')',
            '[' => ']',
            '{' => '}',
            '\'' | '"' => ch,
            _ => return false,
        };
        let Some(selected) = fragment(hwnd, a, b) else {
            return false;
        };
        if selected.len() != b - a {
            return false;
        }
        insert(
            hwnd,
            &format!("{ch}{}{close}", String::from_utf16_lossy(&selected)),
        );
        select_range(
            hwnd,
            Selection {
                start: a as i32 + 1,
                end: b as i32 + 1,
            },
        );
        true
    }
}

fn matching(u: &[u16], pos: usize) -> Option<(usize, usize)> {
    let open = [40, 91, 123];
    let close = [41, 93, 125];
    for i in [pos, pos.saturating_sub(1)] {
        let Some(&c) = u.get(i) else { continue };
        let forward = open.contains(&c);
        let Some(j) = (if forward { open } else { close })
            .iter()
            .position(|v| *v == c)
        else {
            continue;
        };
        let opposite = if forward { close[j] } else { open[j] };
        let mut level = 1;
        for n in 1..=32768 {
            let p = if forward { i + n } else { i.wrapping_sub(n) };
            let Some(&v) = u.get(p) else { break };
            if v == c {
                level += 1;
            } else if v == opposite {
                level -= 1;
                if level == 0 {
                    return Some((i, p));
                }
            }
        }
    }
    None
}
fn syntax(line: &[u16], lang: usize, colors: &mut [u8]) {
    let mut pos = 0;
    let (open, close) = comment(lang);
    let starts = |units: &[u16], token: &str| {
        units.len() >= token.len()
            && units[..token.len()]
                .iter()
                .copied()
                .eq(token.encode_utf16())
    };
    let ascii = |p: usize| line.get(p).copied().unwrap_or(0).min(127) as u8;
    while pos < line.len() {
        let start = pos;
        let c = ascii(pos);
        pos += 1;
        let kind = if lang != 6 && starts(&line[start..], open) {
            pos = if close.is_empty() {
                line.len()
            } else {
                line[pos..]
                    .windows(close.len())
                    .position(|w| starts(w, close))
                    .map_or(line.len(), |n| pos + n + close.len())
            };
            3
        } else if matches!(c, 34 | 39 | 96) {
            while pos < line.len() {
                let ch = ascii(pos);
                pos += 1;
                if ch == c {
                    break;
                }
                if ch == 92 && pos < line.len() {
                    pos += 1;
                }
            }
            2
        } else if c.is_ascii_digit() {
            while ascii(pos).is_ascii_digit() || ascii(pos) == 46 {
                pos += 1;
            }
            4
        } else if c.is_ascii_alphabetic() || c == 95 || c == 36 {
            while ascii(pos).is_ascii_alphanumeric() || ascii(pos) == 95 {
                pos += 1;
            }
            // Identifiers scanned above are ASCII. No keyword exceeds nine bytes.
            let mut buf = [0; 9];
            let word = if pos - start <= buf.len() {
                let bytes = &mut buf[..pos - start];
                for (byte, &unit) in bytes.iter_mut().zip(&line[start..pos]) {
                    *byte = (unit as u8).to_ascii_lowercase();
                }
                std::str::from_utf8(bytes).unwrap_or_default()
            } else {
                ""
            };
            if matches!(
                word,
                "if" | "else"
                    | "elif"
                    | "match"
                    | "let"
                    | "fn"
                    | "mut"
                    | "pub"
                    | "struct"
                    | "impl"
                    | "trait"
                    | "use"
                    | "mod"
                    | "enum"
                    | "type"
                    | "as"
                    | "return"
                    | "break"
                    | "continue"
                    | "in"
                    | "for"
                    | "do"
                    | "while"
                    | "loop"
                    | "def"
                    | "class"
                    | "from"
                    | "import"
                    | "export"
                    | "const"
                    | "var"
                    | "function"
                    | "true"
                    | "false"
                    | "null"
                    | "none"
                    | "int"
                    | "float"
                    | "str"
                    | "string"
                    | "bool"
                    | "char"
                    | "void"
                    | "static"
                    | "async"
                    | "await"
                    | "try"
                    | "catch"
                    | "except"
                    | "new"
                    | "self"
                    | "this"
                    | "select"
                    | "where"
                    | "order"
                    | "by"
                    | "insert"
                    | "into"
                    | "update"
                    | "values"
                    | "join"
                    | "delete"
                    | "table"
                    | "create"
                    | "and"
                    | "or"
                    | "not"
                    | "switch"
                    | "case"
                    | "default"
                    | "include"
                    | "namespace"
                    | "using"
                    | "echo"
                    | "param"
                    | "foreach"
                    | "end"
                    | "with"
                    | "is"
                    | "pass"
                    | "lambda"
                    | "yield"
                    | "raise"
                    | "finally"
                    | "super"
                    | "unsafe"
                    | "move"
                    | "ref"
                    | "dyn"
                    | "usize"
                    | "i32"
                    | "u32"
                    | "u8"
                    | "long"
                    | "double"
                    | "unsigned"
                    | "private"
                    | "public"
                    | "protected"
            ) {
                1
            } else if matches!(ascii(pos), 40 | 33)
                || c == 36
                || matches!(lang, 4 | 11) && start > 0 && matches!(ascii(start - 1), 60 | 47)
                || matches!(lang, 5 | 12) && matches!(ascii(pos), 58 | 61)
            {
                5
            } else {
                0
            }
        } else if b"(){}[]<>".contains(&c) {
            6
        } else {
            0
        };
        colors[start..pos].fill(kind);
    }
}
unsafe fn point(hwnd: Handle, index: usize) -> Point {
    let mut p = Point { x: 0, y: 0 };
    SendMessageW(hwnd, 0x426, &mut p as *mut Point as usize, index as isize);
    p
}
impl App {
    pub unsafe fn paint_code(&self, hwnd: Handle, provided: Handle) {
        let lang = self.language_of(hwnd);
        if lang == 0 && !self.search.visible.get() || self.transient.get() {
            return;
        }
        let Ok(tabs) = self.tabs.try_borrow() else {
            return;
        };
        if tabs.get(self.active.get()).is_none_or(|t| t.editor != hwnd) {
            return;
        }
        drop(tabs);
        let Ok(cache) = self.metrics.try_borrow() else {
            return;
        };
        let Some(m) = cache.as_ref() else {
            return;
        };
        let u = &m.data;
        let sel = selection(hwnd);
        let pos = sel.end.max(0) as usize;
        let hits = self.search.hits.borrow();
        // Search stores consecutive, ordered, non-overlapping hits for each editor.
        let mut visible_hits = hits.iter().filter(|(w, _)| *w == hwnd).peekable();
        let mut r = Rect::default();
        GetClientRect(hwnd, &mut r);
        let dc = if provided != 0 { provided } else { GetDC(hwnd) };
        if dc == 0 {
            return;
        }
        let hide = provided == 0 && HideCaret(hwnd) != 0;
        let state = SaveDC(dc);
        let o = self.options.get();
        let a = self.appearance.get();
        let pal = appearance::palette(a.dark);
        let colors = if a.dark {
            [
                pal.ink, 0xf4a4d6, 0x87c3ed, 0x83b785, 0xb5dd99, 0xf4d887, 0x67d7ed,
            ]
        } else {
            [
                pal.ink, 0xa32c78, 0x1744a4, 0x237435, 0x785415, 0x994200, 0x046e90,
            ]
        };
        let margin = self.code_margin(hwnd);
        let zoom = self.zoom.get();
        let family = if lang == 0 {
            appearance::FAMILIES[a.family]
        } else if o.code_family == 0 {
            "Consolas"
        } else {
            "Courier New"
        };
        let px = if lang == 0 {
            appearance::SIZES[a.size]
        } else {
            appearance::SIZES[o.code_size]
        } * 4
            / 3;
        let scaled = if zoom != 100 {
            self.font(family, (px * zoom + 50) / 100)
        } else {
            0
        };
        let font = if scaled != 0 {
            scaled
        } else if lang == 0 {
            self.fonts.get()[0]
        } else {
            self.code_font.get()
        };
        SelectObject(dc, font);
        SetBkMode(dc, 2);
        let pair = if lang != 0 && o.flags[6] {
            matching(u, pos)
        } else {
            None
        };
        let first = SendMessageW(hwnd, 0xce, 0, 0).max(0) as usize;
        let count = if lang != 0 && !o.flags[7] {
            m.lines()
        } else {
            SendMessageW(hwnd, 0xba, 0, 0).max(1) as usize
        };
        let mut height = self.scale((px + 3) * zoom / 100).max(1);
        if margin > 0 {
            chrome::shape(dc, Rect { right: margin, ..r }, pal.edit, 1);
            chrome::shape(
                dc,
                Rect {
                    left: margin - 1,
                    right: margin,
                    ..r
                },
                pal.surface,
                1,
            );
        }
        let active = m.position(pos).0;
        let mut last_y = None;
        let mut following = None;
        let mut ink = Vec::new();
        for line in first..count.min(first + 600) {
            let (start, mut p) = if let Some(cached) = following.take() {
                cached
            } else {
                let idx = SendMessageW(hwnd, 0xbb, line, 0) as usize;
                if idx > u.len() {
                    break;
                }
                (idx, point(hwnd, idx))
            };
            if let Some(prev) = last_y {
                if p.y <= prev {
                    p.y = prev + height;
                }
            }
            last_y = Some(p.y);
            if p.y >= r.bottom {
                break;
            }
            let next = if line + 1 < count {
                SendMessageW(hwnd, 0xbb, line + 1, 0) as usize
            } else {
                u.len()
            };
            if next > u.len() || next < start {
                break;
            }
            if line + 1 < count {
                let next_point = point(hwnd, next);
                let dy = next_point.y - p.y;
                following = Some((next, next_point));
                if dy > 0 {
                    height = dy;
                }
            }
            let (number, col, _) = m.position(start);
            let active_line = number == active && lang > 0 && o.flags[1];
            let bg = if active_line { pal.surface } else { pal.edit };
            if margin > 0 && col == 1 {
                let rect = Rect {
                    left: 0,
                    top: p.y,
                    right: margin - 1,
                    bottom: p.y + height,
                };
                if active_line {
                    chrome::shape(dc, rect, bg, 1);
                }
                chrome::label(
                    dc,
                    rect,
                    self.fonts.get()[2],
                    if number == active { pal.ink } else { pal.muted },
                    &number.to_string(),
                    true,
                );
            }
            let mut end = next;
            while end > start && matches!(u[end - 1], 10 | 13) {
                end -= 1;
            }
            if active_line {
                let x = if start == end {
                    margin + 2
                } else {
                    let edge = point(hwnd, end);
                    if edge.y > p.y {
                        r.right
                    } else {
                        edge.x.max(margin + 2)
                    }
                };
                if x < r.right {
                    chrome::shape(
                        dc,
                        Rect {
                            left: x,
                            top: p.y,
                            right: r.right,
                            bottom: p.y + height,
                        },
                        bg,
                        1,
                    );
                }
            }
            if end == start
                || end - start > 32000
                || (sel.start as usize <= start && sel.end as usize >= end)
            {
                continue;
            }
            let text = &u[start..end];
            ink.resize(text.len(), 0);
            if lang > 0 && o.flags[2] {
                syntax(text, lang, &mut ink);
            } else {
                ink.fill(0);
            }
            while let Some((_, hit)) = visible_hits.peek() {
                if hit.start >= end as i32 {
                    break;
                }
                if hit.end > start as i32 {
                    ink[(hit.start as usize).saturating_sub(start)
                        ..(hit.end as usize).min(end) - start]
                        .fill(7);
                }
                if hit.end > end as i32 {
                    break;
                }
                visible_hits.next();
            }
            if let Some((l, h)) = pair {
                for j in [l, h] {
                    if (start..end).contains(&j) {
                        ink[j - start] = 8;
                    }
                }
            }
            let clip = SaveDC(dc);
            IntersectClipRect(dc, margin + 1, p.y, r.right, p.y + height);
            let mut i = 0;
            while i < text.len() {
                if (sel.start as usize..sel.end as usize).contains(&(i + start)) {
                    i = sel.end as usize - start;
                    continue;
                }
                let k = ink[i];
                let j = i;
                i += 1;
                if text[j] == 9 {
                    continue;
                }
                while i < text.len()
                    && ink[i] == k
                    && text[i] != 9
                    && start + i != sel.start as usize
                {
                    i += 1;
                }
                if k == 0 && !active_line {
                    continue;
                }
                let x = if j == 0 {
                    p.x
                } else {
                    point(hwnd, start + j).x
                };
                if x >= r.right {
                    break;
                }
                SetBkColor(
                    dc,
                    match k {
                        7 => {
                            if a.dark {
                                0x235777
                            } else {
                                0x96eaff
                            }
                        }
                        8 => {
                            if a.dark {
                                0x705030
                            } else {
                                0xf8dbac
                            }
                        }
                        _ => bg,
                    },
                );
                SetTextColor(dc, *colors.get(k as usize).unwrap_or(&pal.ink));
                TextOutW(dc, x, p.y, text[j..].as_ptr(), (i - j) as i32);
            }
            if lang > 0 && o.flags[4] && col == 1 {
                let mut spaces = 0;
                for (i, &ch) in text.iter().take(256).enumerate() {
                    if ch != 32 && ch != 9 {
                        break;
                    }
                    if spaces % o.indent == 0
                        && !(sel.start as usize..sel.end as usize).contains(&(start + i))
                    {
                        let x = point(hwnd, start + i).x;
                        chrome::shape(
                            dc,
                            Rect {
                                left: x,
                                right: x + 1,
                                top: p.y,
                                bottom: p.y + height,
                            },
                            pal.border,
                            1,
                        );
                    }
                    spaces += if ch == 9 { o.indent } else { 1 };
                }
            }
            RestoreDC(dc, clip);
        }
        RestoreDC(dc, state);
        if scaled != 0 {
            DeleteObject(scaled);
        }
        if hide {
            ShowCaret(hwnd);
        }
        if provided == 0 {
            ReleaseDC(hwnd, dc);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexer_and_pairs() {
        let u: Vec<_> = "fn main() { let s = \"//\"; // demo"
            .encode_utf16()
            .collect();
        let mut c = vec![0; u.len()];
        syntax(&u, 1, &mut c);
        assert_eq!(c[0], 1);
        assert_eq!(c[21], 2);
        assert_eq!(c.last(), Some(&3));
        assert_eq!(matching(&u, 7), Some((7, 8)));
    }
    #[test]
    fn syntax_reuses_color_buffer() {
        let line: Vec<_> = "NAMESPACE namespaceX /* α */x".encode_utf16().collect();
        let mut ink = vec![7; line.len()];
        syntax(&line, 5, &mut ink);
        assert_eq!(ink[..9], [1; 9]);
        assert_eq!(ink[9..21], [0; 12]);
        assert_eq!(ink[21..28], [3; 7]);
        assert_eq!(ink[28], 0);
    }
    #[test]
    fn detect_languages() {
        for lang in 1..14 {
            let doc = Document {
                path: Some(format!("x.{}", extension(lang)).into()),
                ..Default::default()
            };
            assert_eq!(detect(&doc, true), lang);
            assert_eq!(detect(&doc, false), 0);
            assert_eq!(detect(&Document { mode: 1, ..doc }, true), 0);
        }
    }
}
