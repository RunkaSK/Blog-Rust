#![windows_subsystem = "windows"]

mod appearance;
mod chrome;
mod code;
mod features;
mod styles;
mod theme;
mod toolbar;
mod ui;
use ui::*;
mod document;
mod editor;
mod instance;
mod library;
mod printing;
mod recovery;
mod scroll;
mod search;
mod session;
mod tabs;
mod win32;
use tabs::tab_proc;

use std::cell::{Cell, RefCell};
use std::ffi::{c_void, OsString};
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use win32::*;

const APP_NAME: &str = "Blog-Rust";
const WINDOW_CLASS: &str = "BlogRustTabbedEditor";
const EDITOR: u16 = 100;
const NEW: u16 = 101;
const OPEN: u16 = 102;
const SAVE: u16 = 103;
const SAVE_AS: u16 = 104;
const CLOSE_TAB: u16 = 105;
const TABS: u16 = 106;
const FILE: u16 = 107;
const FORMAT: u16 = 108;
const SETTINGS: u16 = 109;
const THEME: u16 = 110;
const FONT_PICKER: u16 = 111;
const SIZE_PICKER: u16 = 112;
const PRINT: u16 = 113;
const EXIT: u16 = 114;
const SAVE_ALL: u16 = 115;
const EDIT_MENU: u16 = 116;
const UNDO: u16 = 117;
const REDO: u16 = 118;
const WRAP: u16 = 119;
const FIND: u16 = 122;
const REPLACE: u16 = 123;
const NEXT_MATCH: u16 = 124;
const PREV_MATCH: u16 = 125;
const REPLACE_ONE: u16 = 126;
const REPLACE_ALL: u16 = 127;
const HIDE_SEARCH: u16 = 128;
const CLOSE_OTHERS: u16 = 129;
const CLOSE_RIGHT: u16 = 130;
const CUT: u16 = 131;
const COPY: u16 = 132;
const PASTE: u16 = 133;
const SELECT_ALL: u16 = 134;
const STATUS: u16 = 135;
const ZOOM_IN: u16 = 136;
const ZOOM_OUT: u16 = 137;
const ZOOM_RESET: u16 = 138;
const ADD_TAB: u16 = 150;
const RECENTS: u16 = 151;
const HISTORY: u16 = 152;
const BUTTONS: [(u16, &str); 11] = [
    (FILE, "Archivo"),
    (EDIT_MENU, "Editar"),
    (FORMAT, "Formato"),
    (CODE, "Código"),
    (SETTINGS, "Ajustes"),
    (ADD_TAB, "+"),
    (THEME, "Tema"),
    (WRAP, "Ajuste de línea"),
    (MINIMIZE, "Minimizar"),
    (MAXIMIZE, "Maximizar"),
    (CLOSE_WINDOW, "Cerrar"),
];
const TAB_WIDTH: i32 = 152;
const RECOVERY_TIMER: usize = 1;

#[derive(Default)]
struct Document {
    path: Option<PathBuf>,
    identity: Option<PathBuf>,
    format: document::Format,
    saved_bytes: Option<Vec<u8>>,
    mode: usize,
    pinned: bool,
    title: String,
    styled: bool,
    archived: Option<std::time::Instant>,
}

struct Tab {
    editor: Handle,
    document: Document,
    dirty: bool,
    draft: Option<PathBuf>,
    recovery_pending: bool,
}

impl Tab {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        self.document
            .path
            .as_ref()
            .and_then(|path| path.file_name())
            .map_or_else(
                || {
                    if self.document.title.is_empty() {
                        "Sin título".into()
                    } else {
                        self.document.title.as_str().into()
                    }
                },
                |name| name.to_string_lossy(),
            )
    }

    fn label(&self) -> String {
        let name = self.name();
        let marker = if self.dirty { "* " } else { "" };
        format!(
            "{}{marker}{name}",
            if self.document.pinned { "• " } else { "" }
        )
    }
}

#[derive(Default)]
struct App {
    window: Cell<Handle>,
    options: Cell<Options>,
    tools: Cell<[Handle; 8]>,
    menu_labels: RefCell<Vec<String>>,
    panel: Cell<[Handle; PANEL.len()]>,
    closed: RefCell<Vec<features::Closed>>,
    code_font: Cell<Handle>,
    transient: Cell<bool>,
    save_error: Cell<Handle>,
    tab_strip: Cell<Handle>,
    tab_tip: RefCell<Vec<u16>>,
    dragging: Cell<Option<(usize, i32)>>,
    search: search::Search,
    session: session::Session,
    library: library::Library,
    status: Cell<Handle>,
    scroll: scroll::Bar,
    status_queued: Cell<bool>,
    scrolling: Cell<Handle>,
    loaded: RefCell<Option<(Handle, Vec<u16>)>>,
    metrics: RefCell<Option<editor::Metrics>>,
    zoom: Cell<i32>,
    wheel_remainder: Cell<i32>,
    active: Cell<usize>,
    buttons: Cell<[Handle; BUTTONS.len()]>,
    fonts: Cell<[Handle; 5]>,
    hovered: Cell<Handle>,
    hot_tab: Cell<Option<(usize, bool)>>,
    format_controls: Cell<[Handle; 4]>,
    show_format: Cell<bool>,
    show_settings: Cell<bool>,
    appearance: Cell<appearance::Appearance>,
    brushes: Cell<[Handle; 3]>,
    replacing: Cell<bool>,
    tabs: RefCell<Vec<Tab>>,
    busy: Cell<bool>,
    pending: RefCell<Vec<PathBuf>>,
    activation: Cell<bool>,
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.code_font.get());
        }
        for font in *self.fonts.get_mut() {
            if font != 0 {
                unsafe { DeleteObject(font) };
            }
        }
        for brush in *self.brushes.get_mut() {
            if brush != 0 {
                unsafe { DeleteObject(brush) };
            }
        }
    }
}

fn main() {
    let app = App::default();
    app.appearance.set(appearance::Appearance::load());
    app.zoom.set(100);
    app.options.set(Options::load());
    let class_name = wide(WINDOW_CLASS);
    let caption = wide(APP_NAME);
    let paths: Vec<_> = std::env::args_os()
        .skip(1)
        .filter(|path| !path.is_empty())
        .map(|path| std::path::absolute(PathBuf::from(path)))
        .collect::<Result<_, _>>()
        .unwrap_or_else(|error| {
            app.error(&format!(
                "No se pudo resolver la ruta del archivo.\n\n{error}"
            ));
            std::process::exit(1);
        });
    let Some(startup) = instance::StartupLock::acquire() else {
        app.error("No se pudo iniciar Blog-Rust.");
        return;
    };

    // The window stores a shared pointer to app. The message loop keeps app alive.
    unsafe {
        let existing = FindWindowW(class_name.as_ptr(), null());
        if existing != 0 {
            if instance::forward(existing, &paths) {
                return;
            }
            if FindWindowW(class_name.as_ptr(), null()) != 0 {
                app.error(
                    "La ventana de Blog-Rust no respondió. Intenta abrir el archivo de nuevo.",
                );
                return;
            }
        }
        SetProcessDPIAware();
        let rich_edit = LoadLibraryExW(wide("msftedit.dll").as_ptr(), 0, 0x0800);
        if rich_edit == 0 {
            app.error("No se pudo iniciar el componente de edición de Windows.");
            return;
        }
        let controls = CommonControls {
            size: size_of::<CommonControls>() as u32,
            classes: ICC_TAB_CLASSES,
        };
        if InitCommonControlsEx(&controls) == 0 {
            app.error("No se pudo iniciar el control de pestañas.");
            return;
        }
        let instance = GetModuleHandleW(null());
        let class = WindowClass {
            style: 0,
            procedure: Some(window_proc),
            class_extra: 0,
            window_extra: 0,
            instance,
            icon: LoadIconW(instance, APP_ICON as *const u16),
            cursor: LoadCursorW(0, IDC_ARROW as *const u16),
            background: COLOR_BTNFACE + 1,
            menu_name: null(),
            class_name: class_name.as_ptr(),
        };
        if RegisterClassW(&class) == 0 {
            app.error("No se pudo registrar la ventana del editor.");
            return;
        }

        let window = CreateWindowExW(
            0,
            class_name.as_ptr(),
            caption.as_ptr(),
            WS_OVERLAPPEDWINDOW | 0x02000000, // WS_CLIPCHILDREN
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            820,
            600,
            0,
            0,
            instance,
            (&app as *const App).cast(),
        );
        if window == 0 {
            app.error("No se pudo iniciar el editor.");
            return;
        }
        drop(startup);

        DragAcceptFiles(window, 1);
        app.restore_window();
        app.focus_editor();
        SetTimer(window, RECOVERY_TIMER, app.options.get().interval * 1000, 0);
        app.run(|| {
            app.start_session();
            app.open_files(paths);
        });

        app.checkpoint();
        let mut message = Message::default();
        while GetMessageW(&mut message, 0, 0, 0) > 0 {
            if !matches!(message.message, WM_KEYDOWN | 0x104) || !app.shortcut(message.wparam) {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        FreeLibrary(rich_edit);
    }
}

unsafe extern "system" fn window_proc(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message == WM_NCCREATE {
        // lpCreateParams is the first field of the CREATESTRUCTW sent by Windows.
        let app = *(lparam as *const *const App);
        SetWindowLongPtrW(window, GWLP_USERDATA, app as isize);
        (*app).window.set(window);
    }

    let pointer = GetWindowLongPtrW(window, GWLP_USERDATA) as *const App;
    let Some(app) = pointer.as_ref() else {
        return DefWindowProcW(window, message, wparam, lparam);
    };

    match message {
        0x83 => ui::client_area(window, wparam, lparam),
        0x84 => app.hit_test(lparam),
        0x86 => DefWindowProcW(window, message, wparam, -1),
        WM_CREATE => {
            if app.create_controls() {
                0
            } else {
                -1
            }
        }
        WM_SIZE => {
            app.layout();
            InvalidateRect(window, null(), 1);
            0
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam as *mut MinMaxInfo);
            info.minimum_track_size.x = app.scale(480);
            info.minimum_track_size.y = app.scale(300);
            0
        }
        WM_SETFOCUS => {
            app.focus_editor();
            0
        }
        WM_ERASEBKGND if app.brushes.get()[0] != 0 => {
            app.paint_background(wparam as Handle);
            1
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | 0x0135 | WM_CTLCOLORSTATIC
            if app.brushes.get()[1] != 0 =>
        {
            let palette = appearance::palette(app.appearance.get().dark);
            let background = if matches!(message, WM_CTLCOLORSTATIC | 0x0135) {
                palette.surface
            } else {
                palette.edit
            };
            SetTextColor(
                wparam as Handle,
                if lparam == app.status.get() {
                    palette.muted
                } else {
                    palette.ink
                },
            );
            SetBkColor(wparam as Handle, background);
            app.brushes.get()[if matches!(message, WM_CTLCOLORSTATIC | 0x0135) {
                0
            } else {
                1
            }]
        }
        0x2c if wparam == 0 && lparam != 0 => app.measure_menu(lparam),
        WM_DRAWITEM => {
            if let Some(item) = (lparam as *const DrawItem).as_ref() {
                if item.control_type == 1 {
                    app.paint_menu(item);
                } else if (300..308).contains(&item.id) {
                    app.paint_tool(item);
                } else {
                    app.draw_control(item);
                }
            }
            1
        }
        WM_COMMAND => {
            let id = wparam as u16;
            let notification = (wparam >> 16) as u16;
            if id == QUERY_ID && notification == EN_CHANGE {
                app.query_changed();
            } else if id == EDITOR && notification == 0x602 {
                app.invalidate_code();
            } else if id == EDITOR && notification == EN_CHANGE && !app.replacing.get() {
                app.editor_changed(lparam);
            } else if (id == FONT_PICKER || id == SIZE_PICKER) && notification == 1 {
                app.change_font();
            } else if notification == 0 && id != EDITOR && !app.busy.get() {
                app.action(if id == ADD_TAB { NEW } else { id });
            }
            0
        }
        WM_NOTIFY => {
            if let Some(notification) = (lparam as *const Notification).as_ref() {
                if notification.code == -530
                    && notification.source == SendMessageW(app.tab_strip.get(), 0x132d, 0, 0)
                {
                    if let Some(tab) = app.tabs.borrow().get(notification.id) {
                        let value = tab
                            .document
                            .path
                            .as_ref()
                            .map_or_else(|| tab.name().into_owned(), |p| p.display().to_string());
                        app.tab_tip.replace(wide(&value));
                        *((lparam as *mut Notification).add(1) as *mut *const u16) =
                            app.tab_tip.borrow().as_ptr();
                    }
                    return 0;
                }
                if notification.code == 0x070B && notification.source == app.active_editor() {
                    return app.handle_link(lparam);
                }
                if notification.code == EN_SELCHANGE && notification.source == app.active_editor() {
                    if !app.replacing.get() && app.language() == 0 {
                        app.refresh_tools();
                    }
                    app.queue_status(false);
                    app.invalidate_code();
                }
                if notification.source == app.tab_strip.get() && notification.code == TCN_SELCHANGE
                {
                    let selected = SendMessageW(notification.source, TCM_GETCURSEL, 0, 0);
                    if selected >= 0 && !app.busy.get() {
                        app.select(selected as usize);
                    }
                }
            }
            0
        }
        WM_DROPFILES => {
            let files = library::dropped_paths(wparam as Handle);
            if !files.is_empty() {
                app.pending.borrow_mut().extend(files);
                app.activation.set(true);
                if !app.busy.get() {
                    PostMessageW(window, instance::OPEN_PENDING, 0, 0);
                }
            }
            0
        }
        WM_COPYDATA => {
            if let Some(paths) = instance::receive(lparam) {
                app.pending.borrow_mut().extend(paths);
                app.activation.set(true);
                if !app.busy.get() {
                    PostMessageW(window, instance::OPEN_PENDING, 0, 0);
                }
                1
            } else {
                0
            }
        }
        instance::OPEN_PENDING => {
            app.run(|| {
                if app.activation.replace(false) {
                    let paths = app.pending.take();
                    if IsIconic(window) != 0 {
                        ShowWindow(window, SW_RESTORE);
                    }
                    SetForegroundWindow(window);
                    app.open_files(paths);
                    app.focus_editor();
                }
            });
            0
        }
        WM_TIMER if wparam == RECOVERY_TIMER => {
            if app.options.get().recovery {
                app.checkpoint();
            } else {
                let _ = app.save_state();
            }
            0
        }
        WM_TIMER if wparam == editor::STATUS_TIMER => {
            app.update_status();
            0
        }
        WM_QUERYENDSESSION => {
            app.checkpoint();
            1
        }
        WM_CLOSE => {
            app.run(|| app.close_window());
            0
        }
        WM_DESTROY => {
            app.window.set(0);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}

impl App {
    fn create_controls(&self) -> bool {
        let tab_strip = self.create_control(
            "SysTabControl32",
            "",
            TABS,
            WS_VISIBLE | TCS_FIXEDWIDTH | TCS_FOCUSNEVER | 0x4000, // TCS_TOOLTIPS
        );
        self.tab_strip.set(tab_strip);
        let buttons = BUTTONS.map(|(id, label)| self.create_control("BUTTON", label, id, 0x000B));
        self.buttons.set(buttons);
        let tools = std::array::from_fn(|i| {
            self.create_control("BUTTON", toolbar::NAMES[i], 300 + i as u16, 11)
        });
        if tools.contains(&0) {
            return false;
        }
        self.tools.set(tools);
        let panel = PANEL.map(|(id, label)| self.create_control("BUTTON", label, id, 0x000B));
        if panel.contains(&0) {
            return false;
        }
        self.panel.set(panel);
        let combo_style = 0x0003 | WS_VSCROLL;
        let format_controls = [
            self.create_control("STATIC", "Fuente", 120, 0),
            self.create_control("COMBOBOX", "", FONT_PICKER, combo_style),
            self.create_control("STATIC", "Tamaño", 121, 0),
            self.create_control("COMBOBOX", "", SIZE_PICKER, combo_style),
        ];
        self.format_controls.set(format_controls);
        if !self.create_scrollbar() {
            return false;
        }
        self.status.set(self.create_control(
            "STATIC",
            "",
            STATUS,
            WS_VISIBLE | 0x0200 | 0x0100 | 0x4000,
        ));
        if tab_strip == 0 || buttons.contains(&0) || format_controls.contains(&0) {
            return false;
        }

        let appearance = self.appearance.get();
        let editor_font = self.font(
            appearance::FAMILIES[appearance.family],
            appearance::SIZES[appearance.size] * 4 / 3,
        );
        let button_font = self.font("Segoe UI", 13);
        let fonts = [
            editor_font,
            button_font,
            self.font("Segoe UI", 12),
            self.font("Segoe MDL2 Assets", 11),
            self.font("Segoe MDL2 Assets", 15),
        ];
        if fonts.contains(&0) {
            for font in fonts {
                if font != 0 {
                    unsafe { DeleteObject(font) };
                }
            }
            return false;
        }
        self.fonts.set(fonts);
        self.refresh_code_font();
        unsafe {
            SetWindowSubclass(
                self.status.get(),
                Some(ui::status_proc),
                1,
                self as *const App as usize,
            );
        }
        if self.status.get() == 0 || !self.create_search() {
            return false;
        }
        self.apply_theme();
        unsafe {
            if SetWindowSubclass(tab_strip, Some(tab_proc), 1, self as *const App as usize) == 0 {
                return false;
            }
            SendMessageW(tab_strip, WM_SETFONT, button_font as usize, 1);
            for control in [format_controls[1], format_controls[3]] {
                SetWindowSubclass(
                    control,
                    Some(chrome::picker_proc),
                    1,
                    self as *const App as usize,
                );
            }
            let tab_size = (self.scale(TAB_WIDTH) | (self.scale(28) << 16)) as isize;
            SendMessageW(tab_strip, TCM_SETITEMSIZE, 0, tab_size);
            for control in buttons.into_iter().chain(format_controls).chain(panel) {
                SendMessageW(control, WM_SETFONT, button_font as usize, 1);
            }
            for family in appearance::FAMILIES {
                SendMessageW(
                    format_controls[1],
                    0x0143,
                    0,
                    wide(family).as_ptr() as isize,
                );
            }
            for size in appearance::SIZES {
                SendMessageW(
                    format_controls[3],
                    0x0143,
                    0,
                    wide(&size.to_string()).as_ptr() as isize,
                );
            }
            SendMessageW(format_controls[1], 0x014e, appearance.family, 0);
            SendMessageW(format_controls[3], 0x014e, appearance.size, 0);
            for button in buttons
                .into_iter()
                .filter(|b| *b != buttons[6] && *b != buttons[7])
            {
                ShowWindow(button, SW_SHOW);
            }
            SendMessageW(self.status.get(), WM_SETFONT, fonts[2] as usize, 1);
        }
        self.add_tab("", Document::default())
    }

    fn apply_theme(&self) {
        let dark = self.appearance.get().dark;
        let palette = appearance::palette(dark);
        let brushes = [palette.surface, palette.edit, palette.title]
            .map(|color| unsafe { CreateSolidBrush(color) });
        let old = self.brushes.replace(brushes);
        unsafe {
            for brush in old {
                if brush != 0 {
                    DeleteObject(brush);
                }
            }
            appearance::set_title_theme(self.window.get(), dark);
            theme::apply_children(self.window.get(), dark);
            let theme = if dark {
                "☀ Claro   ─●  ☾ Oscuro"
            } else {
                "☀ Claro   ●─  ☾ Oscuro"
            };
            SetWindowTextW(self.buttons.get()[6], wide(theme).as_ptr());
            InvalidateRect(self.window.get(), null(), 1);
            InvalidateRect(self.tab_strip.get(), null(), 1);
            self.style_scroll_buttons();
            for control in self
                .buttons
                .get()
                .into_iter()
                .chain(self.format_controls.get())
                .chain(self.tools.get())
                .chain(self.panel.get())
            {
                InvalidateRect(control, null(), 1);
            }
            InvalidateRect(self.status.get(), null(), 1);
            self.scroll.refresh();
            for editor in self.editors() {
                self.color_editor(editor);
            }
        }
    }

    fn editors(&self) -> Vec<Handle> {
        self.tabs.borrow().iter().map(|tab| tab.editor).collect()
    }

    fn change_font(&self) {
        let controls = self.format_controls.get();
        let (family, size) = unsafe {
            (
                SendMessageW(controls[1], 0x0147, 0, 0),
                SendMessageW(controls[3], 0x0147, 0, 0),
            )
        };
        let (Some(name), Some(points)) = (
            appearance::FAMILIES.get(family as usize),
            appearance::SIZES.get(size as usize),
        ) else {
            return;
        };
        let font = self.font(name, points * 4 / 3);
        if font == 0 {
            return;
        }
        let mut fonts = self.fonts.get();
        let previous = std::mem::replace(&mut fonts[0], font);
        self.fonts.set(fonts);
        unsafe {
            for editor in self.editors() {
                if self.language_of(editor) == 0 {
                    SendMessageW(editor, WM_SETFONT, font as usize, 1);
                    self.color_editor(editor);
                }
            }
            DeleteObject(previous);
        }
        let preferences = appearance::Appearance {
            family: family as usize,
            size: size as usize,
            ..self.appearance.get()
        };
        self.appearance.set(preferences);
        preferences.save();
        self.layout();
        self.focus_editor();
    }

    fn popup(&self, x: i32, y: i32, items: &[(u16, &str)]) -> u16 {
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return 0;
            }
            self.setup_menu(menu, items);
            let action =
                TrackPopupMenu(menu, 0x0100 | 0x0080, x, y, 0, self.window.get(), null()) as u16;
            DestroyMenu(menu);
            self.menu_labels.borrow_mut().clear();
            action
        }
    }

    fn menu(&self, command: u16) -> u16 {
        let actions: &[(u16, &str)] = match command {
            FILE => &[
                (NEW, "Nueva pestaña\tCtrl+T"),
                (OPEN, "Abrir…\tCtrl+O"),
                (RECENTS, "Archivos recientes…"),
                (0, ""),
                (SAVE, "Guardar\tCtrl+S"),
                (SAVE_AS, "Guardar como…\tCtrl+Mayús+S"),
                (0, ""),
                (SAVE_ALL, "Guardar todo\tCtrl+Alt+S"),
                (HISTORY, "Historial de borradores…"),
                (PRINT, "Imprimir…\tCtrl+P"),
                (0, ""),
                (CLOSE_TAB, "Cerrar pestaña\tCtrl+W"),
                (EXIT, "Salir\tAlt+F4"),
            ],
            EDIT_MENU => &[
                (UNDO, "Deshacer\tCtrl+Z"),
                (REDO, "Rehacer\tCtrl+Y"),
                (0, ""),
                (CUT, "Cortar\tCtrl+X"),
                (COPY, "Copiar\tCtrl+C"),
                (PASTE, "Pegar\tCtrl+V"),
                (SELECT_ALL, "Seleccionar todo\tCtrl+A"),
                (0, ""),
                (FIND, "Buscar…\tCtrl+F"),
                (REPLACE, "Reemplazar…\tCtrl+H"),
                (NEXT_MATCH, "Buscar siguiente\tF3"),
                (PREV_MATCH, "Buscar anterior\tMayús+F3"),
                (0, ""),
                (FIND_ALL, "Buscar en pestañas\tCtrl+Mayús+F"),
                (GO, "Ir a línea…\tCtrl+G"),
                (DATE, "Insertar fecha y hora\tF5"),
            ],
            FORMAT => &[
                (MODE, "Modo de edición     ›"),
                (FONT_MENU, "Fuente y tamaño…"),
                (
                    WRAP,
                    if self.wrapped() {
                        "✓ Ajuste de línea"
                    } else {
                        "Ajuste de línea"
                    },
                ),
                (0, ""),
                (ZOOM_IN, "Acercar\tCtrl++"),
                (ZOOM_OUT, "Alejar\tCtrl+-"),
                (ZOOM_RESET, "Restablecer zoom\tCtrl+0"),
            ],
            CODE => return self.code_menu(),
            _ => return command,
        };
        let mut rect = Rect::default();
        unsafe {
            GetWindowRect(
                self.buttons.get()[match command {
                    EDIT_MENU => 1,
                    FORMAT => 2,
                    _ => 0,
                }],
                &mut rect,
            );
        }
        self.popup(rect.left, rect.bottom, actions)
    }

    fn create_control(&self, class: &str, title: &str, id: u16, style: u32) -> Handle {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                WS_CHILD | style,
                0,
                0,
                0,
                0,
                self.window.get(),
                id as Handle,
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd != 0 && self.brushes.get()[0] != 0 {
                theme::apply(hwnd, self.appearance.get().dark);
            }
            if class == "BUTTON" && hwnd != 0 {
                SetWindowSubclass(
                    hwnd,
                    Some(chrome::button_proc),
                    1,
                    self as *const App as usize,
                );
            }
            hwnd
        }
    }

    fn font(&self, family: &str, size: i32) -> Handle {
        unsafe {
            CreateFontW(
                -self.scale(size),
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
                5,
                0,
                wide(family).as_ptr(),
            )
        }
    }

    fn scale(&self, pixels: i32) -> i32 {
        let dpi = unsafe { GetDpiForWindow(self.window.get()) };
        pixels * dpi.max(96) as i32 / 96
    }

    fn layout(&self) {
        let editor = self.active_editor();
        if editor == 0 {
            return;
        }
        let mut rect = Rect::default();
        unsafe {
            GetClientRect(self.window.get(), &mut rect);
        }
        if rect.right == 0 || rect.bottom == 0 {
            return;
        }
        let buttons = self.buttons.get();
        let format = self.format_controls.get();
        let count = self.tabs.borrow().len().max(1) as i32;
        let available = (rect.right - self.scale(259)).max(0);
        let usable = available - self.scale(6);
        let width = if usable / count < self.scale(82) {
            // Keep two tabs in view even in a narrow window with scroll arrows.
            let space = available - self.scale(52);
            space / (space / self.scale(96)).max(2)
        } else {
            (usable / count).min(self.scale(TAB_WIDTH))
        };
        let tabs_width = (width.saturating_mul(count) + self.scale(6)).min(available);
        let show_format = self.show_format.get() && self.language() == 0;
        let settings = self.show_settings.get();
        let move_to = |hwnd, x, y, w, h| unsafe {
            MoveWindow(
                hwnd,
                self.scale(x),
                self.scale(y),
                self.scale(w),
                self.scale(h),
                1,
            );
        };
        unsafe {
            let size = (width | (self.scale(28) << 16)) as isize;
            SendMessageW(self.tab_strip.get(), TCM_SETITEMSIZE, 0, size);
            MoveWindow(
                self.tab_strip.get(),
                self.scale(40),
                self.scale(4),
                tabs_width,
                self.scale(30),
                1,
            );
            let [file, edit, format_menu, code, gear, add_tab, theme, wrap, _, _, _] = buttons;
            MoveWindow(
                add_tab,
                tabs_width + self.scale(43),
                self.scale(4),
                self.scale(30),
                self.scale(28),
                1,
            );
            for i in 0..3 {
                let left = rect.right - self.scale(46 * (3 - i));
                let right = rect.right - self.scale(46 * (2 - i));
                MoveWindow(
                    buttons[8 + i as usize],
                    left,
                    0,
                    right - left,
                    self.scale(34),
                    1,
                );
            }
            move_to(file, 3, 36, 64, 26);
            move_to(edit, 68, 36, 54, 26);
            move_to(format_menu, 123, 36, 68, 26);
            move_to(code, 192, 36, 65, 26);
            ShowWindow(
                code,
                if self.language() > 0 {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
            MoveWindow(
                gear,
                rect.right - self.scale(36),
                self.scale(35),
                self.scale(32),
                self.scale(28),
                1,
            );
            self.style_scroll_buttons();
            let offset = self.layout_tools(rect.right, !settings && self.language() == 0);
            if show_format {
                move_to(format[0], 10, 81 + offset, 48, 22);
                move_to(format[1], 59, 76 + offset, 114, 165);
                move_to(format[2], 181, 81 + offset, 58, 22);
                move_to(format[3], 240, 76 + offset, 56, 205);
                let wrap_label = if self.wrapped() {
                    "✓ Ajuste de línea"
                } else {
                    "Ajuste de línea"
                };
                SetWindowTextW(wrap, wide(wrap_label).as_ptr());
                move_to(wrap, 304, 75 + offset, 130, 26);
            }
            for control in format.into_iter().chain([wrap]) {
                ShowWindow(control, if show_format { SW_SHOW } else { SW_HIDE });
            }
            let top = self.layout_search(
                self.scale(offset + if show_format { 108 } else { 64 }),
                rect.right,
            );
            let show_status = self.options.get().status || self.recovery_failed();
            let footer = if show_status { self.scale(28) } else { 0 };
            let editor_bottom = rect.bottom - footer;
            self.layout_panel(settings, rect.right, editor_bottom, theme);
            MoveWindow(self.status.get(), 0, editor_bottom, rect.right, footer, 1);
            ShowWindow(
                self.status.get(),
                if show_status && !settings {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
            let editor_top = top;
            let editor_height = (editor_bottom - editor_top).max(0);
            MoveWindow(editor, 0, editor_top, rect.right, editor_height, 1);
            // RichEdit can recreate the horizontal rail during a resize after leaving code mode.
            if self.wrapped() {
                ShowScrollBar(editor, 0, 0);
            }
            self.layout_scrollbar(rect.right, editor_top, editor_height);
            ShowWindow(editor, if settings { SW_HIDE } else { SW_SHOW });
            self.scroll.visible(!settings);
            GetClientRect(editor, &mut rect);
            if editor_height > self.scale(28) {
                let inset = Rect {
                    left: self.code_margin(editor) + self.scale(10),
                    top: self.scale(10),
                    right: (rect.right - self.scale(10)).max(0),
                    bottom: rect.bottom - self.scale(10),
                };
                SendMessageW(editor, EM_SETRECTNP, 0, &inset as *const Rect as isize);
            }
        }
        self.queue_status(false);
    }

    fn shortcut(&self, key: usize) -> bool {
        let control = unsafe { GetKeyState(VK_CONTROL) } < 0;
        let alt = unsafe { GetKeyState(VK_MENU) } < 0;
        let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
        if self.extra_key(key, control, alt, shift) {
            return true;
        }
        if !control && !alt && self.search_key(key, shift) {
            return true;
        }
        if !control && !alt && key == 0x72 {
            self.action(if shift { PREV_MATCH } else { NEXT_MATCH });
            return true;
        }
        if control && alt && key == 0x53 {
            self.action(SAVE_ALL);
            return true;
        }
        if !control || alt {
            return false;
        }
        if self.language() == 0
            && self.focused_text_field() == self.active_editor()
            && !self.show_settings.get()
        {
            let id = match (key, shift) {
                (0x42, false) => 302,
                (0x49, false) => 303,
                (0x4b, false) => 305,
                (0x58, true) => 304,
                _ => 0,
            };
            if id > 0 {
                self.action(id);
                return true;
            }
        }
        let command = match (key as u32, shift) {
            (0x41, false) => {
                unsafe { SendMessageW(self.focused_text_field(), EM_SETSEL, 0, -1) };
                return true;
            }
            (0x4E | 0x54, false) => NEW,
            (0x4F, false) => OPEN,
            (0x53, false) => SAVE,
            (0x53, true) => SAVE_AS,
            (0x57, false) => CLOSE_TAB,
            (0x50, false) => PRINT,
            (0x46, false) => FIND,
            (0x48, false) => REPLACE,
            (0x5A, true) | (0x59, false) if self.focused_text_field() == self.active_editor() => {
                REDO
            }
            (0xBB | 0x6B, _) => ZOOM_IN,
            (0xBD | 0x6D, _) => ZOOM_OUT,
            (0x30 | 0x60, false) => ZOOM_RESET,
            (0x09, _) => {
                let count = self.tabs.borrow().len();
                if count > 1 {
                    let offset = if shift { count - 1 } else { 1 };
                    self.select((self.active.get() + offset) % count);
                }
                return true;
            }
            _ => return false,
        };
        self.action(command);
        true
    }

    fn run(&self, action: impl FnOnce()) {
        if self.busy.replace(true) {
            return;
        }
        action();
        self.busy.set(false);
        let window = self.window.get();
        if window != 0 && self.activation.get() {
            unsafe { PostMessageW(window, instance::OPEN_PENDING, 0, 0) };
        }
    }

    fn action(&self, command: u16) {
        self.run(|| {
            if self.show_settings.get()
                && matches!(
                    command,
                    FILE | FORMAT
                        | EDIT_MENU
                        | CODE
                        | ADD_TAB
                        | NEW
                        | OPEN
                        | FIND
                        | REPLACE
                        | FIND_ALL
                        | GO
                )
            {
                self.show_settings.set(false);
                self.layout();
            }
            let command = self.menu(command);
            match command {
                300..=307 => self.format_text(command),
                NEW => {
                    if !self.add_tab("", Document::default()) {
                        self.error("No se pudo crear la pestaña.");
                    }
                }
                OPEN => self.open_files(self.file_dialog(false, None)),
                RECENTS => self.show_recents(),
                HISTORY => self.show_history(),
                SAVE | SAVE_AS => {
                    self.save(self.active.get(), command == SAVE_AS);
                }
                SAVE_ALL => self.save_all(),
                CLOSE_TAB => self.close_tab_at(self.active.get()),
                CLOSE_OTHERS | CLOSE_RIGHT => {
                    self.close_group(self.active.get(), command == CLOSE_RIGHT)
                }
                FIND | REPLACE => {
                    self.show_search(command == REPLACE);
                    return;
                }
                NEXT_MATCH | PREV_MATCH | REPLACE_ONE | REPLACE_ALL => {
                    self.search_command(command);
                    return;
                }
                HIDE_SEARCH => self.hide_search(),
                GO | FIND_ALL | CASE | WHOLE | ALL_TABS => {
                    self.extra_action(command);
                    return;
                }
                WRAP if self.language() > 0 => self.option_action(CODE_WRAP),
                WRAP => {
                    let mut prefs = self.appearance.get();
                    prefs.wrap = !prefs.wrap;
                    self.appearance.set(prefs);
                    prefs.save();
                    for editor in self.editors() {
                        self.wrap_editor(editor);
                    }
                    self.layout();
                }
                ZOOM_IN => self.set_zoom(self.zoom.get() + 10),
                ZOOM_OUT => self.set_zoom(self.zoom.get() - 10),
                ZOOM_RESET => self.set_zoom(100),
                SELECT_ALL => unsafe {
                    SendMessageW(self.active_editor(), EM_SETSEL, 0, -1);
                },
                UNDO | REDO | CUT | COPY | PASTE => {
                    let message = match command {
                        UNDO => WM_UNDO,
                        REDO => EM_REDO,
                        CUT => WM_CUT,
                        COPY => WM_COPY,
                        _ => WM_PASTE,
                    };
                    unsafe {
                        SendMessageW(self.active_editor(), message, 0, 0);
                    }
                }
                PRINT => {
                    let index = self.active.get();
                    let name = self.tabs.borrow()[index].label();
                    let appearance = self.appearance.get();
                    let result = Self::editor_text(self.active_editor()).and_then(|text| {
                        printing::print(
                            self.window.get(),
                            &name,
                            &text.replace('\r', "\r\n"),
                            appearance::FAMILIES[appearance.family],
                            appearance::SIZES[appearance.size],
                        )
                    });
                    if let Err(message) = result {
                        self.error(message);
                    }
                }
                EXIT => self.close_window(),
                FONT_MENU if self.language() > 0 => {
                    let action = self.choose(
                        self.buttons.get()[2],
                        &[(232, "Fuente de código…"), (233, "Tamaño de código…")],
                    );
                    self.option_action(action);
                }
                FONT_MENU => {
                    self.hide_search();
                    self.show_format.set(!self.show_format.get());
                    self.layout();
                }
                SETTINGS => {
                    self.show_format.set(false);
                    self.hide_search();
                    self.show_settings.set(!self.show_settings.get());
                    unsafe {
                        InvalidateRect(self.window.get(), null(), 1);
                    }
                    self.layout();
                }
                THEME => {
                    let mut appearance = self.appearance.get();
                    appearance.dark = !appearance.dark;
                    self.appearance.set(appearance);
                    appearance.save();
                    self.apply_theme();
                }
                _ => self.extra_action(command),
            }
            if self.window.get() != 0 {
                self.focus_editor();
            }
        });
    }

    fn active_editor(&self) -> Handle {
        self.tabs
            .borrow()
            .get(self.active.get())
            .map_or(0, |tab| tab.editor)
    }

    fn focus_editor(&self) {
        let editor = self.active_editor();
        if editor != 0 && !self.show_settings.get() {
            unsafe { SetFocus(editor) };
        }
    }

    fn select(&self, index: usize) {
        let Some(editor) = self.tabs.borrow().get(index).map(|tab| tab.editor) else {
            return;
        };
        let previous = self.active_editor();
        if self.active.get() != index && previous != 0 {
            self.update_name(self.active.get());
        }
        self.active.set(index);
        if self.show_settings.replace(false) {
            unsafe {
                InvalidateRect(self.window.get(), null(), 1);
            }
        }
        self.metrics.take();
        self.scrolling.set(0);
        self.queue_status(true);
        unsafe {
            if previous != 0 && previous != editor {
                ShowWindow(previous, SW_HIDE);
            }
            SendMessageW(self.tab_strip.get(), TCM_SETCURSEL, index, 0);
            InvalidateRect(editor, null(), 1);
            InvalidateRect(self.tab_strip.get(), null(), 1);
        }
        self.layout();
        unsafe { ShowWindow(editor, SW_SHOW) };
        self.update_label(index);
        self.focus_editor();
    }

    fn tab_item(&self, operation: u32, index: usize, label: &str) -> isize {
        let label = wide(label);
        let item = TabItem {
            mask: TCIF_TEXT,
            state: 0,
            state_mask: 0,
            text: label.as_ptr(),
            text_max: 0,
            image: -1,
            parameter: 0,
        };
        unsafe {
            SendMessageW(
                self.tab_strip.get(),
                operation,
                index,
                &item as *const TabItem as isize,
            )
        }
    }

    fn update_label(&self, index: usize) {
        let label = self.tabs.borrow()[index].label();
        self.tab_item(TCM_SETITEMW, index, &label);
        if index == self.active.get() {
            let title = wide(&format!("{label} · {APP_NAME}"));
            unsafe { SetWindowTextW(self.window.get(), title.as_ptr()) };
        }
    }

    fn editor_changed(&self, editor: Handle) {
        self.loaded.take();
        if editor == self.active_editor() {
            self.queue_status(true);
        }
        let changed = {
            let mut tabs = self.tabs.borrow_mut();
            tabs.iter_mut()
                .enumerate()
                .find(|(_, tab)| tab.editor == editor)
                .and_then(|(index, tab)| {
                    tab.recovery_pending = true;
                    let newly_dirty = !tab.dirty;
                    tab.dirty = true;
                    newly_dirty.then_some(index)
                })
        };
        if let Some(index) = changed {
            self.update_label(index);
            unsafe {
                InvalidateRect(self.tab_strip.get(), null(), 1);
            }
        }
    }

    fn write_drafts(&self) {
        let pending: Vec<_> = self
            .tabs
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.recovery_pending)
            .map(|(index, tab)| {
                (
                    index,
                    tab.editor,
                    tab.document.path.clone(),
                    tab.document.format,
                    tab.draft.clone(),
                )
            })
            .collect();
        for (index, editor, original, format, record) in pending {
            let Some(record) = record else {
                continue;
            };
            let Ok(text) = Self::editor_text(editor) else {
                continue;
            };
            let (bytes, _) = format.encode(&text);
            if recovery::save(&record, original.as_deref(), &bytes).is_ok() {
                if self.tabs.borrow()[index].document.styled {
                    if !styles::save(editor, &record) {
                        continue;
                    }
                }
                if self.tabs.borrow()[index]
                    .document
                    .archived
                    .is_none_or(|t| t.elapsed().as_secs() >= 300)
                {
                    self.archive_draft(&record);
                    self.tabs.borrow_mut()[index].document.archived =
                        Some(std::time::Instant::now());
                }
                let tab = &mut self.tabs.borrow_mut()[index];
                tab.recovery_pending = false;
            }
        }
    }

    fn fill_editor(
        &self,
        editor: Handle,
        text: &str,
        doc: &mut Document,
        record: Option<&Path>,
    ) -> bool {
        self.replacing.set(true);
        self.loaded.take();
        self.scrolling.set(0);
        let code = code::detect(doc, self.options.get().flags[8]) != 0;
        let large = text.len() >= 512 * 1024;
        // Configure the empty control first, avoiding another layout of the entire file.
        unsafe {
            SendMessageW(editor, EM_SETEVENTMASK, 0, 0);
            SendMessageW(editor, 0x45b, 0, 0);
            // Reset default character and paragraph styles when the final note is closed.
            if text.is_empty() && GetWindowTextLengthW(editor) > 0 {
                SetWindowTextW(editor, wide("").as_ptr());
            }
        }

        self.configure_as(editor, code);
        let mut data = Vec::with_capacity(text.len() + 1);
        if text.is_ascii() {
            data.extend(text.bytes().map(u16::from));
        } else {
            data.extend(text.encode_utf16());
        }
        if large {
            let mut cr = false;
            data.retain_mut(|ch| {
                let v = *ch;
                let keep = v != 10 || !cr;
                cr = v == 13;
                if v == 10 {
                    *ch = 13;
                }
                keep
            });
        }
        data.push(0);
        // The UTF-16 buffer and stream callback live through the synchronous message.
        let mut ok = if text.starts_with("{\\rtf") || text.starts_with("{\\urtf") {
            styles::plain(editor, text.as_bytes())
        } else {
            unsafe { SetWindowTextW(editor, data.as_ptr()) != 0 }
        };
        if ok {
            if let Some(path) = record.or(doc.path.as_deref()) {
                if let Some(rtf) = styles::read(path) {
                    if styles::restore(editor, &rtf)
                        && Self::editor_text(editor)
                            .is_ok_and(|v| v == text.replace("\r\n", "\r").replace('\n', "\r"))
                    {
                        doc.styled = true;
                        self.color_editor(editor);
                    } else {
                        ok = styles::plain(editor, text.as_bytes());
                    }
                }
            }
            if large {
                data.pop();
                self.loaded.replace(Some((editor, data)));
            }
        }
        unsafe {
            if !large && !code {
                SendMessageW(editor, 0x45b, 1, 0);
            }
            SendMessageW(editor, EM_SETSEL, 0, 0);
            SendMessageW(editor, EM_EMPTYUNDOBUFFER, 0, 0);
            SendMessageW(editor, EM_SETEVENTMASK, 0, 1 | 0x80000 | 0x04000000);
        }

        self.replacing.set(false);
        ok
    }
    fn add_tab(&self, text: &str, document: Document) -> bool {
        self.add_loaded(text, document, None)
    }
    fn add_loaded(&self, text: &str, mut document: Document, record: Option<&Path>) -> bool {
        let editor = self.create_control(
            "RICHEDIT50W",
            "",
            EDITOR,
            WS_VSCROLL | 0x04000000 | 0x2000 // WS_CLIPSIBLINGS, ES_DISABLENOSCROLL
                | WS_HSCROLL
                | ES_MULTILINE
                | ES_AUTOVSCROLL
                | ES_AUTOHSCROLL
                | ES_NOHIDESEL
                | ES_NOOLEDRAGDROP,
        );
        if editor == 0 {
            return false;
        }
        if !self.prepare_editor(editor) {
            unsafe {
                DestroyWindow(editor);
            }
            return false;
        }
        if !self.fill_editor(editor, text, &mut document, record) {
            unsafe { DestroyWindow(editor) };
            return false;
        }
        let index = self.tabs.borrow().len();
        let tab = Tab {
            editor,
            document,
            dirty: false,
            draft: None,
            recovery_pending: false,
        };
        if self.tab_item(TCM_INSERTITEMW, index, &tab.label()) < 0 {
            unsafe { DestroyWindow(editor) };
            return false;
        }
        self.tabs.borrow_mut().push(tab);
        self.select(index);
        true
    }

    fn replace_tab(&self, index: usize, text: &str, document: Document) -> bool {
        self.replace_loaded(index, text, document, None)
    }
    fn replace_loaded(
        &self,
        index: usize,
        text: &str,
        mut document: Document,
        record: Option<&Path>,
    ) -> bool {
        self.remember_cursor(index);
        let editor = self.tabs.borrow()[index].editor;
        if !self.fill_editor(editor, text, &mut document, record) {
            return false;
        }
        let previous = std::mem::replace(
            &mut self.tabs.borrow_mut()[index],
            Tab {
                editor,
                document,
                dirty: false,
                draft: None,
                recovery_pending: false,
            },
        );
        recovery::remove(previous.draft.as_deref());
        self.select(index);
        true
    }

    fn tab_for_path(&self, path: &Path, identity: Option<&Path>) -> Option<usize> {
        self.tabs.borrow().iter().position(|tab| {
            tab.document.path.as_deref() == Some(path)
                || identity.is_some_and(|key| tab.document.identity.as_deref() == Some(key))
        })
    }

    fn open_files(&self, paths: Vec<PathBuf>) {
        for path in paths {
            let identity = fs::canonicalize(&path).ok();
            if let Some(index) = self.tab_for_path(&path, identity.as_deref()) {
                self.select(index);
                self.touch_recent(&path);
                continue;
            }
            let result = fs::read(&path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| {
                    let (text, format) = document::decode(&bytes).map_err(str::to_owned)?;
                    Ok((
                        text,
                        Document {
                            path: Some(path.clone()),
                            identity,
                            format,
                            saved_bytes: Some(bytes),
                            ..Default::default()
                        },
                    ))
                });
            let (text, document) = match result {
                Ok(opened) => opened,
                Err(error) => {
                    self.error(&format!(
                        "No se pudo abrir «{}».\n\n{error}",
                        path.display()
                    ));
                    continue;
                }
            };
            let reuse_blank = {
                let tabs = self.tabs.borrow();
                tabs.len() == 1
                    && tabs[0].document.path.is_none()
                    && !tabs[0].dirty
                    && !tabs[0].document.pinned
                    && tabs[0].document.mode == 0
            };
            let opened = if reuse_blank {
                self.replace_tab(0, &text, document)
            } else {
                self.add_tab(&text, document)
            };
            if !opened {
                self.error("No se pudo cargar el texto en una pestaña.");
            } else {
                let cursor = self.touch_recent(&path);
                self.restore_cursor(cursor);
            }
        }
    }

    fn save_all(&self) {
        let active = self.active.get();
        let dirty: Vec<_> = self
            .tabs
            .borrow()
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| tab.dirty.then_some(index))
            .collect();
        for index in dirty {
            self.select(index);
            if !self.save(index, false) {
                return;
            }
        }
        self.select(active);
    }

    fn save(&self, index: usize, save_as: bool) -> bool {
        let (current_path, dirty, editor, format) = {
            let tabs = self.tabs.borrow();
            let tab = &tabs[index];
            (
                tab.document.path.clone(),
                tab.dirty,
                tab.editor,
                tab.document.format,
            )
        };
        let path = if let (false, Some(path)) = (save_as, current_path.as_ref()) {
            if !dirty && path.is_file() {
                return true;
            }
            path.clone()
        } else {
            let Some(path) = self.file_dialog(true, current_path.as_deref()).pop() else {
                return false;
            };
            path
        };
        let identity = fs::canonicalize(&path).ok();
        if self
            .tab_for_path(&path, identity.as_deref())
            .is_some_and(|other| other != index)
        {
            self.error("Ese archivo ya está abierto en otra pestaña.");
            return false;
        }
        let saved = if dirty {
            None
        } else {
            self.tabs.borrow()[index].document.saved_bytes.clone()
        };
        let (bytes, format) = match saved {
            Some(bytes) => (bytes, format),
            None => match Self::editor_text(editor) {
                Ok(text) => format.encode(&text),
                Err(message) => {
                    self.error(message);
                    return false;
                }
            },
        };
        if dirty && self.tabs.borrow()[index].recovery_pending && self.options.get().recovery {
            self.checkpoint();
        }
        if !self.allow_save(index, &path) {
            return false;
        }
        if let Err(error) = document::write(&path, &bytes) {
            self.save_error.set(editor);
            self.queue_status(false);
            self.error(&format!("No se pudo guardar el archivo.\n\n{error}"));
            return false;
        }

        self.save_error.set(0);
        self.remember_cursor(index);
        self.touch_recent(&path);
        let (mode, pinned, styled) = {
            let tabs = self.tabs.borrow();
            (
                tabs[index].document.mode,
                tabs[index].document.pinned,
                tabs[index].document.styled,
            )
        };
        if styled {
            if !styles::save(editor, &path) {
                self.error(
                    "El texto se guardó, pero no se pudieron conservar los estilos locales.",
                );
                self.save_error.set(editor);
                self.queue_status(false);
                return false;
            }
        } else {
            styles::remove(&path);
        }
        let identity = fs::canonicalize(&path).ok();
        let previous = std::mem::replace(
            &mut self.tabs.borrow_mut()[index],
            Tab {
                editor,
                dirty: false,
                draft: None,
                recovery_pending: false,
                document: Document {
                    path: Some(path),
                    identity,
                    format,
                    saved_bytes: Some(bytes),
                    styled,
                    mode,
                    pinned,
                    ..Default::default()
                },
            },
        );
        recovery::remove(previous.draft.as_deref());
        if code::detect(&previous.document, self.options.get().flags[8]) != self.language_of(editor)
        {
            self.configure(editor);
        }
        self.layout();
        self.update_label(index);
        unsafe {
            InvalidateRect(self.tab_strip.get(), null(), 1);
        }
        self.queue_status(false);
        true
    }

    fn editor_text(editor: Handle) -> Result<String, &'static str> {
        String::from_utf16(&editor::units(editor)?)
            .map_err(|_| "El texto contiene un carácter Unicode incompleto.")
    }

    fn can_discard(&self, index: usize) -> bool {
        if !self.tabs.borrow()[index].dirty {
            return true;
        }
        self.select(index);
        if self.tabs.borrow()[index].recovery_pending {
            self.checkpoint();
        }
        let label = self.tabs.borrow()[index].label();
        let prompt = format!(
            "¿Quieres guardar los cambios en «{}»?",
            label.trim_start_matches("* ")
        );
        match self.message(&prompt, MB_YESNOCANCEL | MB_ICONWARNING) {
            IDYES => self.save(index, false),
            IDNO => true,
            _ => false,
        }
    }

    fn close_tab_at(&self, index: usize) {
        let count = self.tabs.borrow().len();
        if index >= count {
            return;
        }
        let previous = self.active.get();
        if !self.can_discard(index) {
            return;
        }
        if count == 1 {
            self.keep_closed(index);
            if !self.replace_tab(index, "", Document::default()) {
                self.error("No se pudo limpiar el editor.");
            }
            return;
        }
        self.remove_tab(index);
        let next = if index == previous {
            index.min(count - 2)
        } else if index < previous {
            previous - 1
        } else {
            previous
        };
        self.select(next);
    }

    fn close_window(&self) {
        if !self.activation.get() && self.finish_session() {
            unsafe { DestroyWindow(self.window.get()) };
        }
    }

    fn file_dialog(&self, saving: bool, initial: Option<&Path>) -> Vec<PathBuf> {
        let ext = if saving {
            code::extension(self.language())
        } else {
            "txt"
        };
        let filter=wide(&format!("Documento (*.{ext})\0*.{ext}\0Código\0*.rs;*.py;*.js;*.html;*.css;*.json;*.sql;*.c;*.cpp;*.h;*.hpp;*.ps1;*.xml;*.toml;*.md\0Todos los archivos (*.*)\0*.*\0"));
        let extension = wide(ext);
        let title = wide(if saving {
            "Guardar como"
        } else {
            "Abrir archivos"
        });
        let mut filename = vec![0u16; 65536];
        if saving {
            if let Some(path) = initial {
                for (slot, unit) in filename
                    .iter_mut()
                    .take(65535)
                    .zip(path.as_os_str().encode_wide())
                {
                    *slot = unit;
                }
            }
        }

        let mut dialog = OpenFileName {
            size: std::mem::size_of::<OpenFileName>() as u32,
            owner: self.window.get(),
            instance: 0,
            filter: filter.as_ptr(),
            custom_filter: null_mut(),
            custom_filter_max: 0,
            filter_index: 1,
            file: filename.as_mut_ptr(),
            file_max: filename.len() as u32,
            file_title: null_mut(),
            file_title_max: 0,
            initial_directory: null(),
            title: title.as_ptr(),
            flags: OFN_EXPLORER
                | OFN_HIDEREADONLY
                | OFN_NOCHANGEDIR
                | OFN_PATHMUSTEXIST
                | if saving {
                    OFN_OVERWRITEPROMPT
                } else {
                    OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT
                },
            file_offset: 0,
            extension_offset: 0,
            default_extension: if saving { extension.as_ptr() } else { null() },
            custom_data: 0,
            hook: None,
            template: null(),
            reserved: null_mut::<c_void>(),
            reserved_value: 0,
            flags_extended: 0,
        };
        let accepted = unsafe {
            if saving {
                GetSaveFileNameW(&mut dialog)
            } else {
                GetOpenFileNameW(&mut dialog)
            }
        };
        if accepted == 0 {
            let code = unsafe { CommDlgExtendedError() };
            if code != 0 {
                self.error(&format!(
                    "No se pudo mostrar el cuadro de archivos (código {code:#x})."
                ));
            }
            return Vec::new();
        }

        let mut names = filename
            .split(|&unit| unit == 0)
            .take_while(|part| !part.is_empty())
            .map(|part| PathBuf::from(OsString::from_wide(part)));
        let Some(first) = names.next() else {
            return Vec::new();
        };
        let remaining: Vec<_> = names.map(|name| first.join(name)).collect();
        if remaining.is_empty() {
            vec![first]
        } else {
            remaining
        }
    }

    fn message(&self, text: &str, flags: u32) -> i32 {
        unsafe {
            MessageBoxW(
                self.window.get(),
                wide(text).as_ptr(),
                wide(APP_NAME).as_ptr(),
                flags,
            )
        }
    }

    fn error(&self, text: &str) {
        self.message(text, MB_OK | MB_ICONERROR);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
