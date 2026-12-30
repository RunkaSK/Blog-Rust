use super::*;

pub const CODE: u16 = 160;
pub const MINIMIZE: u16 = 161;
pub const MAXIMIZE: u16 = 162;
pub const CLOSE_WINDOW: u16 = 163;
pub const MODE: u16 = 164;
pub const FONT_MENU: u16 = 165;
pub const GO: u16 = 166;
pub const FIND_ALL: u16 = 167;
pub const DATE: u16 = 168;
pub const QUERY_ID: u16 = 140;
pub const PIN: u16 = 169;
pub const DUPLICATE: u16 = 170;
pub const PATH_COPY: u16 = 171;
pub const LOCATION: u16 = 172;
pub const REOPEN: u16 = 173;
pub const LANG: u16 = 174;
pub const COMMENT: u16 = 175;
pub const DUP_LINE: u16 = 176;
pub const UP_LINE: u16 = 177;
pub const DOWN_LINE: u16 = 178;
pub const CASE: u16 = 179;
pub const WHOLE: u16 = 180;
pub const ALL_TABS: u16 = 181;
pub const PLAIN_TEXT: u16 = 182;
pub const CODE_WRAP: u16 = 227;
pub const CODE_CONFIG: u16 = 211;
pub const PANEL: [(u16, &str); 12] = [
    (200, "Barra de estado"),
    (WRAP + 200, "Ajuste de línea"),
    (201, "Nombres automáticos"),
    (202, "Recordar pestañas"),
    (203, "Recordar ventana"),
    (204, "Recordar cursor"),
    (205, "Recuperación automática"),
    (206, "Intervalo"),
    (207, "Versiones por nota"),
    (208, "Gestionar historial"),
    (CODE_CONFIG, "Opciones de código"),
    (209, "Restablecer ajustes"),
];

#[derive(Clone, Copy)]
pub struct Options {
    pub status: bool,
    pub names: bool,
    pub tabs: bool,
    pub window: bool,
    pub cursor: bool,
    pub recovery: bool,
    pub interval: u32,
    pub versions: usize,
    pub flags: [bool; 9],
    pub indent: usize,
    pub spaces: bool,
    pub code_size: usize,
    pub code_family: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            status: true,
            names: true,
            tabs: true,
            window: true,
            cursor: true,
            recovery: true,
            interval: 2,
            versions: 20,
            flags: [true, true, true, true, true, true, true, false, true],
            indent: 4,
            spaces: true,
            code_size: 3,
            code_family: 0,
        }
    }
}
impl Options {
    pub fn load() -> Self {
        let mut o = Self::default();
        if let Some(txt) =
            appearance::data_dir().and_then(|p| fs::read_to_string(p.join("opciones.txt")).ok())
        {
            let mut fields = txt
                .split_whitespace()
                .filter_map(|v| v.parse::<usize>().ok());
            for flag in [
                &mut o.status,
                &mut o.names,
                &mut o.tabs,
                &mut o.window,
                &mut o.cursor,
                &mut o.recovery,
                &mut o.spaces,
            ]
            .into_iter()
            .chain(o.flags.iter_mut())
            {
                if let Some(value) = fields.next() {
                    *flag = value != 0;
                }
            }
            o.interval = fields.next().unwrap_or(2).clamp(1, 300) as u32;
            o.versions = fields.next().unwrap_or(20).clamp(1, 100);
            o.indent = fields.next().unwrap_or(4).clamp(1, 8);
            o.code_size = fields.next().unwrap_or(3).min(8);
            o.code_family = fields.next().unwrap_or(0).min(1);
        }
        o
    }
    fn save(self) {
        let mut data = [
            self.status,
            self.names,
            self.tabs,
            self.window,
            self.cursor,
            self.recovery,
            self.spaces,
        ]
        .into_iter()
        .chain(self.flags)
        .map(|v| if v { "1" } else { "0" })
        .collect::<Vec<_>>()
        .join(" ");
        data.push_str(&format!(
            " {} {} {} {} {}",
            self.interval, self.versions, self.indent, self.code_size, self.code_family
        ));
        if let Some(path) = appearance::data_dir() {
            let _ = fs::create_dir_all(&path)
                .and_then(|_| document::write(&path.join("opciones.txt"), data.as_bytes()));
        }
    }
}

pub unsafe fn client_area(hwnd: Handle, w: usize, l: isize) -> isize {
    if IsZoomed(hwnd) != 0 {
        let rect = l as *mut Rect;
        let proposed = *rect;
        DefWindowProcW(hwnd, 0x83, w, l);
        (*rect).top = proposed.top + (*rect).left - proposed.left;
    }
    0
}
impl App {
    pub unsafe fn hit_test(&self, l: isize) -> isize {
        let hwnd = self.window.get();
        let mut p = Point {
            x: l as i16 as i32,
            y: (l >> 16) as i16 as i32,
        };
        let sx = p.x;
        ScreenToClient(hwnd, &mut p);
        let mut bounds = Rect::default();
        GetClientRect(hwnd, &mut bounds);
        let s = |n| self.scale(n);
        if IsZoomed(hwnd) == 0 {
            let left = p.x < s(5);
            let right = p.x >= bounds.right - s(5);
            if p.y < s(4) {
                return if left {
                    13
                } else if right {
                    14
                } else {
                    12
                };
            }
            if p.y >= bounds.bottom - s(5) {
                return if left {
                    16
                } else if right {
                    17
                } else {
                    15
                };
            }
            if left {
                return 10;
            }
            if right {
                return 11;
            }
        }
        if p.y < s(34) {
            if p.x < s(40) {
                return 1; // HTCLIENT
            }
            let mut plus = Rect::default();
            GetWindowRect(self.buttons.get()[5], &mut plus);
            if sx >= plus.right && p.x < bounds.right - s(138) {
                return 2;
            }
        }
        1
    }
    pub fn choose(&self, anchor: Handle, items: &[(u16, &str)]) -> u16 {
        let mut r = Rect::default();
        unsafe {
            GetWindowRect(anchor, &mut r);
        }
        self.popup(r.left, r.bottom, items)
    }
    pub fn choices(&self, anchor: Handle, labels: Vec<String>) -> Option<usize> {
        let items: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(i, v)| ((i + 1) as u16, v.as_str()))
            .collect();
        (self.choose(anchor, &items) as usize).checked_sub(1)
    }
    pub unsafe fn layout_panel(&self, visible: bool, width: i32, bottom: i32, theme: Handle) {
        let o = self.options.get();
        let a = self.appearance.get();
        let controls = self.panel.get();
        let start = self.scale(69);
        let h = ((bottom - start) / 7)
            .min(self.scale(43))
            .max(self.scale(21));
        let col = ((width - self.scale(22)) / 2).min(self.scale(320));
        let x = (width - col * 2) / 2;
        let flags = [
            o.status, a.wrap, o.names, o.tabs, o.window, o.cursor, o.recovery,
        ];
        for (i, &hwnd) in controls.iter().enumerate() {
            if visible {
                let name = PANEL[i].1;
                let text = match i {
                    0..=6 => format!("{}   {name}", if flags[i] { "✓" } else { "○" }),
                    7 => format!("{name}   {} s  ▾", o.interval),
                    8 => format!("{name}   {}  ▾", o.versions),
                    11 => name.to_owned(),
                    _ => format!("{name}  ›"),
                };
                SetWindowTextW(hwnd, wide(&text).as_ptr());
                MoveWindow(
                    hwnd,
                    x + (i / 6) as i32 * col,
                    start + (1 + (i % 6) as i32) * h,
                    col - 4,
                    h - 2,
                    1,
                );
                InvalidateRect(hwnd, null(), 1);
            }
            ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
        if visible {
            MoveWindow(
                theme,
                x + (col - self.scale(182)) / 2,
                start,
                self.scale(182),
                h,
                1,
            );
        }
        ShowWindow(theme, if visible { SW_SHOW } else { SW_HIDE });
    }
    pub fn option_action(&self, id: u16) {
        let mut o = self.options.get();
        let panel = self.panel.get();
        let anchor = if self.show_settings.get() {
            panel[10]
        } else {
            self.buttons.get()[3]
        };
        match id {
            200 => o.status = !o.status,
            201 => o.names = !o.names,
            202 => o.tabs = !o.tabs,
            203 => o.window = !o.window,
            204 => o.cursor = !o.cursor,
            205 => o.recovery = !o.recovery,
            206 => {
                if let Some(i) = self.choices(
                    panel[7],
                    vec![
                        "2 s".into(),
                        "5 s".into(),
                        "15 s".into(),
                        "30 s".into(),
                        "60 s".into(),
                    ],
                ) {
                    o.interval = [2, 5, 15, 30, 60][i];
                }
            }
            207 => {
                if let Some(i) = self.choices(
                    panel[8],
                    vec!["5".into(), "10".into(), "20".into(), "50".into()],
                ) {
                    o.versions = [5, 10, 20, 50][i];
                }
            }
            208 => {
                self.show_history();
                return;
            }
            209 => {
                if self.message(
                    "¿Restablecer los ajustes de Blog-Rust?",
                    MB_YESNOCANCEL | MB_ICONWARNING,
                ) != IDYES
                {
                    return;
                }
                o = Options::default();
                self.appearance.set(Default::default());
                self.appearance.get().save();
                unsafe {
                    SendMessageW(self.format_controls.get()[1], 0x14e, 0, 0);
                    SendMessageW(self.format_controls.get()[3], 0x14e, 4, 0);
                }
                self.change_font();
                self.apply_theme();
                self.set_zoom(100);
            }
            211 => {
                let selected = self.code_menu();
                if selected != 0 {
                    self.option_action(selected);
                }
                return;
            }
            220..=228 => {
                let f = &mut o.flags[(id - 220) as usize];
                *f = !*f;
            }
            229 => {
                if let Some(i) = self.choices(anchor, vec!["2".into(), "4".into(), "8".into()]) {
                    o.indent = [2, 4, 8][i];
                }
            }
            230 => o.spaces = true,
            231 => o.spaces = false,
            232 => {
                if let Some(i) = self.choices(anchor, vec!["Consolas".into(), "Courier New".into()])
                {
                    o.code_family = i;
                }
            }
            233 => {
                if let Some(i) = self.choices(
                    anchor,
                    appearance::SIZES.iter().map(|v| v.to_string()).collect(),
                ) {
                    o.code_size = i;
                }
            }
            319 => {
                let mut prefs = self.appearance.get();
                prefs.wrap = !prefs.wrap;
                self.appearance.set(prefs);
                prefs.save();
            }
            _ => return,
        }
        self.options.set(o);
        o.save();
        unsafe {
            SetTimer(self.window.get(), RECOVERY_TIMER, o.interval * 1000, 0);
        }
        self.refresh_code_font();
        for hwnd in self.editors() {
            self.configure(hwnd);
        }
        self.layout();
        self.refresh_names();
    }
    pub fn extra_action(&self, id: u16) {
        match id {
            MINIMIZE | MAXIMIZE => unsafe {
                let w = self.window.get();
                PostMessageW(
                    w,
                    0x112,
                    if id == MINIMIZE {
                        0xf020
                    } else if IsZoomed(w) != 0 {
                        0xf120
                    } else {
                        0xf030
                    },
                    0,
                );
            },
            CLOSE_WINDOW => unsafe {
                PostMessageW(self.window.get(), WM_CLOSE, 0, 0);
            },
            MODE | LANG | PLAIN_TEXT => self.pick_mode(id),
            GO | FIND_ALL => self.special_search(id),
            CASE | WHOLE | ALL_TABS => self.toggle_search(id),
            DATE | DUP_LINE | COMMENT | UP_LINE | DOWN_LINE => self.line_action(id),
            REOPEN => self.reopen(),
            _ => self.option_action(id),
        }
    }
    pub fn extra_key(&self, key: usize, ctrl: bool, alt: bool, shift: bool) -> bool {
        if key == 27 && self.show_settings.get() {
            self.action(SETTINGS);
            return true;
        }
        let code = self.language() > 0 && unsafe { GetFocus() } == self.active_editor();
        let id = match (key, ctrl, alt, shift) {
            (0x74, false, false, false) => DATE,
            (0x54, true, false, true) => REOPEN,
            (0x46, true, false, true) => FIND_ALL,
            (0x47, true, false, false) => GO,
            (0x44, true, false, false) if code => DUP_LINE,
            (0x37, true, false, true) | (0xbf | 0x6f, true, false, _) if code => COMMENT,
            (0x26, false, true, false) if code => UP_LINE,
            (0x28, false, true, false) if code => DOWN_LINE,
            _ => return false,
        };
        self.action(id);
        true
    }
}

pub unsafe extern "system" fn status_proc(
    window: Handle,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    data: usize,
) -> isize {
    let app = &*(data as *const App);
    if msg == WM_LBUTTONDOWN && app.language() > 0 {
        let mut r = Rect::default();
        GetClientRect(window, &mut r);
        let x = l as i16 as i32 * 100 / r.right.max(1);
        if (40..58).contains(&x) {
            app.action(LANG);
        }
        return 0;
    }
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if matches!(msg, WM_PAINT | WM_PRINTCLIENT) {
        let mut paint = Paint::default();
        let dc = if msg == WM_PAINT {
            BeginPaint(window, &mut paint)
        } else {
            w as Handle
        };
        let mut r = Rect::default();
        GetClientRect(window, &mut r);
        FillRect(dc, &r, app.brushes.get()[0]);
        let mut buf = [0; 512];
        let n = GetWindowTextW(window, buf.as_mut_ptr(), 512);
        let text = String::from_utf16_lossy(&buf[..n as usize]);
        let parts: Vec<_> = text.split('│').map(str::trim).collect();
        let colors = appearance::palette(app.appearance.get().dark);
        let widths: &[i32] = match parts.len() {
            5 => &[21, 23, 20, 12, 24],
            6 => &[21, 19, 18, 12, 10, 20],
            _ => &[100],
        };
        let mut x = 0;
        for (i, value) in parts.iter().enumerate() {
            let next = if i + 1 == parts.len() {
                r.right
            } else {
                x + r.right * widths.get(i).copied().unwrap_or(0) / 100
            };
            if i > 0 {
                chrome::shape(
                    dc,
                    Rect {
                        left: x,
                        right: x + 1,
                        top: app.scale(6),
                        bottom: r.bottom - app.scale(6),
                    },
                    colors.border,
                    1,
                );
            }
            chrome::label(
                dc,
                Rect {
                    left: x + 2,
                    right: next - 2,
                    ..r
                },
                app.fonts.get()[2],
                colors.muted,
                value,
                true,
            );
            x = next;
        }
        if msg == WM_PAINT {
            EndPaint(window, &paint);
        }
        return 0;
    }
    DefSubclassProc(window, msg, w, l)
}
