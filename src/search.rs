use super::*;
use editor::{select_range, selection, Selection};

const QUERY: u16 = 140;
const REPLACEMENT: u16 = 141;
const DOWN: usize = 1;

#[repr(C)]
struct FindText {
    range: Selection,
    needle: *const u16,
    found: Selection,
}

fn find_in(
    editor: Handle,
    needle: &[u16],
    range: Selection,
    forward: bool,
    flags: usize,
) -> Option<Selection> {
    let mut request = FindText {
        range,
        needle: needle.as_ptr(),
        found: Selection::default(),
    };
    let flags = flags | if forward { DOWN } else { 0 };
    let result = unsafe {
        SendMessageW(
            editor,
            EM_FINDTEXTEXW,
            flags,
            &mut request as *mut FindText as isize,
        )
    };
    (result >= 0 && request.found.end > request.found.start).then_some(request.found)
}

#[derive(Default)]
pub struct Search {
    controls: Cell<[Handle; 9]>,
    pub(super) visible: Cell<bool>,
    flags: Cell<usize>,
    all: Cell<bool>,
    goto: Cell<bool>,
    refresh: Cell<bool>,
    extras: Cell<[Handle; 4]>,
    pub(super) hits: RefCell<Vec<(Handle, Selection)>>,
    replace: Cell<bool>,
}

impl App {
    pub fn create_search(&self) -> bool {
        let controls = [
            self.create_control("STATIC", "Buscar", 142, 0),
            self.create_control("EDIT", "", QUERY, ES_AUTOHSCROLL | 0x0080_0000),
            self.create_control("BUTTON", "Anterior", PREV_MATCH, 0x000B),
            self.create_control("BUTTON", "Siguiente", NEXT_MATCH, 0x000B),
            self.create_control("BUTTON", "×", HIDE_SEARCH, 0x000B),
            self.create_control("STATIC", "Cambiar por", 143, 0),
            self.create_control("EDIT", "", REPLACEMENT, ES_AUTOHSCROLL | 0x0080_0000),
            self.create_control("BUTTON", "Reemplazar", REPLACE_ONE, 0x000B),
            self.create_control("BUTTON", "Reemplazar todo", REPLACE_ALL, 0x000B),
        ];
        let extras = [
            self.create_control("BUTTON", "Aa", CASE, 11),
            self.create_control("BUTTON", "Palabra completa", WHOLE, 11),
            self.create_control("BUTTON", "Todas las pestañas", ALL_TABS, 11),
            self.create_control("STATIC", "", 144, 0),
        ];
        self.search.extras.set(extras);
        if extras.contains(&0) || controls.contains(&0) {
            return false;
        }
        for control in controls.into_iter().chain(extras) {
            unsafe {
                SendMessageW(control, WM_SETFONT, self.fonts.get()[1] as usize, 1);
            }
        }
        self.search.controls.set(controls);
        true
    }

    pub fn layout_search(&self, top: i32, width: i32) -> i32 {
        let controls = self.search.controls.get();
        let visible = self.search.visible.get();
        let goto = self.search.goto.get();
        let second = visible && self.search.replace.get();
        let input_left = self.scale(97);
        let action_left = width - self.scale(233);
        let input_width = action_left - input_left - self.scale(8);
        let height = self.scale(25);
        let next = top + self.scale(31);
        unsafe {
            if visible {
                MoveWindow(
                    controls[0],
                    self.scale(12),
                    top + self.scale(4),
                    self.scale(80),
                    height,
                    1,
                );
                MoveWindow(controls[1], input_left, top, input_width, height, 1);
                MoveWindow(controls[2], action_left, top, self.scale(91), height, 1);
                MoveWindow(
                    controls[3],
                    action_left + self.scale(96),
                    top,
                    self.scale(94),
                    height,
                    1,
                );
                MoveWindow(
                    controls[4],
                    action_left + self.scale(195),
                    top,
                    self.scale(29),
                    height,
                    1,
                );
            }
            if second {
                MoveWindow(
                    controls[5],
                    self.scale(12),
                    next + self.scale(4),
                    self.scale(83),
                    height,
                    1,
                );
                MoveWindow(controls[6], input_left, next, input_width, height, 1);
                MoveWindow(controls[7], action_left, next, self.scale(91), height, 1);
                MoveWindow(
                    controls[8],
                    action_left + self.scale(96),
                    next,
                    self.scale(128),
                    height,
                    1,
                );
            }
            for (i, control) in controls.iter().enumerate() {
                ShowWindow(
                    *control,
                    if visible && (i < 5 || second) && (!goto || i != 2) {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
        let y = if second { next + self.scale(31) } else { next };
        unsafe {
            if visible {
                SetWindowTextW(
                    controls[0],
                    wide(if goto { "Ir a línea" } else { "Buscar" }).as_ptr(),
                );
                SetWindowTextW(
                    controls[3],
                    wide(if goto { "Ir" } else { "Siguiente" }).as_ptr(),
                );
            }
            let mut x = self.scale(10);
            let flags = self.search.flags.get();
            for (i, c) in self.search.extras.get().into_iter().enumerate() {
                let show = visible && !goto && !(second && i == 2);
                if show {
                    let w = if i == 3 {
                        width - x
                    } else {
                        self.scale([59, 148, 162][i])
                    };
                    if i < 3 {
                        let mark = if [flags & 4 != 0, flags & 2 != 0, self.search.all.get()][i] {
                            "✓ "
                        } else {
                            ""
                        };
                        SetWindowTextW(
                            c,
                            wide(&format!(
                                "{mark}{}",
                                ["Aa", "Palabra completa", "Todas las pestañas"][i]
                            ))
                            .as_ptr(),
                        );
                    }
                    MoveWindow(
                        c,
                        x,
                        y + if i == 3 { 3 } else { 0 },
                        (w - 4).max(1),
                        height,
                        1,
                    );
                    x += w;
                }
                ShowWindow(c, if show { SW_SHOW } else { SW_HIDE });
            }
        }
        if !visible {
            top
        } else if goto {
            next
        } else {
            y + self.scale(31)
        }
    }
    pub fn query_changed(&self) {
        self.search.refresh.set(true);
        self.queue_status(false);
    }
    pub fn special_search(&self, id: u16) {
        self.show_search(false);
        self.search.all.set(id == FIND_ALL);
        self.search.goto.set(id == GO);
        if id == GO {
            unsafe {
                SetWindowTextW(self.search.controls.get()[1], wide("").as_ptr());
            }
        }
        self.layout();
        self.query_changed();
        unsafe {
            SetFocus(self.search.controls.get()[1]);
        }
    }
    pub fn toggle_search(&self, id: u16) {
        let state = &self.search;
        if id == ALL_TABS {
            state.all.set(!state.all.get());
        } else {
            state
                .flags
                .set(state.flags.get() ^ if id == CASE { 4 } else { 2 });
        }
        self.layout();
        self.query_changed();
        unsafe {
            SetFocus(state.controls.get()[1]);
        }
    }
    pub fn update_hits(&self, changed: bool) {
        let s = &self.search;
        if !s.visible.get() || (!s.refresh.replace(false) && !changed) {
            return;
        }
        let query = field_text(s.controls.get()[1]);
        let mut hits = vec![];
        if query.len() > 1 && !s.goto.get() {
            let editors = if s.all.get() {
                self.editors()
            } else {
                vec![self.active_editor()]
            };
            'outer: for hwnd in editors {
                let mut start = 0;
                while let Some(hit) = find_in(
                    hwnd,
                    &query,
                    Selection { start, end: -1 },
                    true,
                    s.flags.get(),
                ) {
                    if hit.end <= start {
                        break;
                    }
                    start = hit.end;
                    hits.push((hwnd, hit));
                    if hits.len() >= 10000 {
                        break 'outer;
                    }
                }
            }
        }
        let n = hits.len();
        s.hits.replace(hits);
        unsafe {
            SetWindowTextW(
                s.extras.get()[3],
                wide(&format!(
                    "{}{} {}",
                    n,
                    if n == 10000 { "+" } else { "" },
                    if n == 1 { "resultado" } else { "resultados" }
                ))
                .as_ptr(),
            );
        }
        self.invalidate_code();
    }
    pub fn show_search(&self, replace: bool) {
        let query = self.search.controls.get()[1];
        let editor = self.active_editor();
        let range = selection(editor);
        if range.end > range.start && range.end - range.start < 4096 {
            let mut text = vec![0u16; 2 * (range.end - range.start) as usize + 1];
            unsafe {
                SendMessageW(editor, 0x043E, 0, text.as_mut_ptr() as isize); // EM_GETSELTEXT
                if !text.contains(&13) && !text.contains(&10) {
                    SetWindowTextW(query, text.as_ptr());
                }
            }
        }
        self.show_format.set(false);
        self.search.goto.set(false);
        self.search.all.set(false);
        self.search.visible.set(true);
        self.query_changed();
        self.search.replace.set(replace);
        self.layout();
        unsafe {
            SetFocus(query);
            SendMessageW(query, EM_SETSEL, 0, -1);
        }
    }

    pub fn hide_search(&self) {
        self.search.visible.set(false);
        self.search.goto.set(false);
        self.search.all.set(false);
        self.search.hits.take();
        unsafe {
            InvalidateRect(self.active_editor(), null(), 1);
        }
        self.layout();
        self.focus_editor();
    }

    pub fn search_key(&self, key: usize, shift: bool) -> bool {
        if !self.search.visible.get() {
            return false;
        }
        if key == 0x1B {
            self.hide_search();
            return true;
        }
        let controls = self.search.controls.get();
        let focus = unsafe { GetFocus() };
        if focus != controls[1] && focus != controls[6] {
            return false;
        }
        match key {
            0x0D => {
                let command = if focus == controls[6] {
                    REPLACE_ONE
                } else if shift {
                    PREV_MATCH
                } else {
                    NEXT_MATCH
                };
                self.action(command);
            }
            0x09 => {
                if self.search.replace.get() {
                    let next = if focus == controls[1] {
                        controls[6]
                    } else {
                        controls[1]
                    };
                    unsafe {
                        SetFocus(next);
                        SendMessageW(next, EM_SETSEL, 0, -1);
                    }
                } else {
                    self.focus_editor();
                }
            }
            _ => return false,
        }
        true
    }

    pub fn focused_text_field(&self) -> Handle {
        let controls = self.search.controls.get();
        let focus = unsafe { GetFocus() };
        if focus == controls[1] || focus == controls[6] {
            focus
        } else {
            self.active_editor()
        }
    }

    pub fn search_command(&self, command: u16) {
        let controls = self.search.controls.get();
        let query = field_text(controls[1]);
        if self.search.goto.get() {
            let value = String::from_utf16_lossy(&query[..query.len() - 1])
                .trim()
                .parse::<usize>()
                .unwrap_or(0);
            let hwnd = self.active_editor();
            let data = editor::units(hwnd).unwrap_or_default();
            let position = if value == 1 {
                Some(0)
            } else if value > 1 {
                data.iter()
                    .enumerate()
                    .filter(|(_, v)| **v == 13)
                    .nth(value - 2)
                    .map(|(i, _)| i + 1)
            } else {
                None
            };
            if let Some(p) = position {
                self.hide_search();
                select_range(
                    hwnd,
                    Selection {
                        start: p as i32,
                        end: p as i32,
                    },
                );
            } else {
                self.message("Número de línea fuera del documento.", MB_OK);
            }
            return;
        }
        if query.len() == 1 {
            self.show_search(self.search.replace.get());
            return;
        }
        let editor = self.active_editor();
        let replacement = field_text(controls[6]);
        if command == REPLACE_ALL {
            self.replace_matches(editor, &query, &replacement);
            return;
        }
        let mut current = selection(editor);
        let mut replaced = false;
        if command == REPLACE_ONE
            && current.end > current.start
            && find_in(editor, &query, current, true, self.search.flags.get()) == Some(current)
        {
            unsafe {
                SendMessageW(editor, EM_REPLACESEL, 1, replacement.as_ptr() as isize);
            }
            current = selection(editor);
            replaced = true;
        }
        let forward = command != PREV_MATCH;
        let start = if forward { current.end } else { current.start };
        let range = Selection {
            start,
            end: if forward { -1 } else { 0 },
        };
        let mut target = editor;
        let found =
            find_in(editor, &query, range, forward, self.search.flags.get()).or_else(|| {
                if self.search.all.get() {
                    let editors = self.editors();
                    let n = editors.len();
                    for k in 1..n {
                        let i = (self.active.get() + if forward { k } else { n - k }) % n;
                        let hwnd = editors[i];
                        let start = if forward {
                            0
                        } else {
                            editor::units(hwnd).ok()?.len() as i32
                        };
                        if let Some(hit) = find_in(
                            hwnd,
                            &query,
                            Selection { start, ..range },
                            forward,
                            self.search.flags.get(),
                        ) {
                            self.select(i);
                            target = hwnd;
                            return Some(hit);
                        }
                    }
                }

                let restart = if forward {
                    0
                } else {
                    editor::units(editor).ok()?.len() as i32
                };
                find_in(
                    editor,
                    &query,
                    Selection {
                        start: restart,
                        ..range
                    },
                    forward,
                    self.search.flags.get(),
                )
            });
        if let Some(found) = found {
            select_range(target, found);
        } else if !replaced {
            self.message("No se encontraron coincidencias.", MB_OK);
        }
    }

    fn replace_matches(&self, editor: Handle, query: &[u16], replacement: &[u16]) {
        let Ok(input) = editor::units(editor) else {
            self.error("No se pudo leer el texto.");
            return;
        };
        let mut result = Vec::with_capacity(input.len());
        let mut start = 0;
        while let Some(found) = find_in(
            editor,
            query,
            Selection {
                start: start as i32,
                end: -1,
            },
            true,
            self.search.flags.get(),
        ) {
            if found.start < start as i32 || found.end as usize > input.len() {
                self.error("No se pudo completar la búsqueda.");
                return;
            }
            result.extend_from_slice(&input[start..found.start as usize]);
            result.extend_from_slice(&replacement[..replacement.len() - 1]);
            start = found.end as usize;
        }
        if start == 0 {
            self.message("No se encontraron coincidencias.", MB_OK);
            return;
        }
        result.extend_from_slice(&input[start..]);
        result.push(0);
        unsafe {
            SendMessageW(editor, EM_SETSEL, 0, -1);
            SendMessageW(editor, EM_REPLACESEL, 1, result.as_ptr() as isize);
        }
        select_range(editor, Selection::default());
    }
}

fn field_text(control: Handle) -> Vec<u16> {
    unsafe {
        let length = GetWindowTextLengthW(control) + 1;
        let mut buffer = vec![0; length as usize];
        let count = GetWindowTextW(control, buffer.as_mut_ptr(), length);
        buffer.truncate(count as usize + 1);
        buffer
    }
}
