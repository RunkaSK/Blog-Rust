use super::*;

pub(crate) unsafe extern "system" fn tab_proc(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    _: usize,
    data: usize,
) -> isize {
    let app = &*(data as *const App);
    match message {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint = Paint::default();
            let dc = BeginPaint(window, &mut paint);
            app.paint_tabs(dc);
            EndPaint(window, &paint);
            return 0;
        }
        WM_PRINTCLIENT => {
            app.paint_tabs(wparam as Handle);
            return 0;
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let hot = if message == WM_MOUSEMOVE {
                app.tab_at(lparam as i16 as i32, (lparam >> 16) as i16 as i32)
            } else {
                None
            };
            if app.hot_tab.replace(hot) != hot {
                if hot.is_some() {
                    chrome::track_leave(window);
                }
                InvalidateRect(window, null(), 0);
            }
        }
        _ => {}
    }
    if message == WM_CAPTURECHANGED {
        app.dragging.set(None);
    }
    if app.busy.get() {
        return DefSubclassProc(window, message, wparam, lparam);
    }
    let x = lparam as i16 as i32;
    let y = (lparam >> 16) as i16 as i32;
    match message {
        WM_LBUTTONDOWN => {
            if let Some((index, on_close)) = app.tab_at(x, y) {
                if on_close {
                    app.run(|| app.close_tab_at(index));
                } else {
                    app.select(index);
                    app.dragging.set(Some((index, x)));
                    SetCapture(window);
                }
                return 0;
            }
        }
        WM_MOUSEMOVE if app.dragging.get().is_some() && wparam & 1 != 0 => {
            if let Some((source, anchor)) = app.dragging.get() {
                if (x - anchor).abs() >= app.scale(5) {
                    if let Some((target, _)) = app.tab_at(x, y) {
                        if target != source
                            && app.tabs.borrow()[target].document.pinned
                                == app.tabs.borrow()[source].document.pinned
                        {
                            app.move_tab(source, target);
                            app.dragging.set(Some((target, x)));
                        }
                    }
                }
            }
            return 0;
        }
        WM_LBUTTONUP if app.dragging.take().is_some() => {
            ReleaseCapture();
            return 0;
        }
        WM_RBUTTONUP => {
            if let Some((index, _)) = app.tab_at(x, y) {
                let mut point = Point { x, y };
                ClientToScreen(window, &mut point);
                app.run(|| {
                    let pinned = app.tabs.borrow()[index].document.pinned;
                    let mut items = vec![
                        (
                            PIN,
                            if pinned {
                                "Desfijar pestaña"
                            } else {
                                "Fijar pestaña"
                            },
                        ),
                        (DUPLICATE, "Duplicar"),
                    ];
                    if app.tabs.borrow()[index].document.path.is_some() {
                        items.extend([(PATH_COPY, "Copiar ruta"), (LOCATION, "Abrir ubicación")]);
                    }
                    items.extend([
                        (CLOSE_TAB, "Cerrar pestaña"),
                        (CLOSE_OTHERS, "Cerrar las demás"),
                        (CLOSE_RIGHT, "Cerrar a la derecha"),
                        (REOPEN, "Reabrir cerrada\tCtrl+Mayús+T"),
                    ]);
                    let action = app.popup(point.x, point.y, &items);
                    match action {
                        CLOSE_TAB => app.close_tab_at(index),
                        CLOSE_OTHERS | CLOSE_RIGHT => app.close_group(index, action == CLOSE_RIGHT),
                        _ => app.tab_action(index, action),
                    }
                });
                return 0;
            }
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

impl App {
    fn tab_at(&self, x: i32, y: i32) -> Option<(usize, bool)> {
        let strip = self.tab_strip.get();
        let mut bounds = Rect::default();
        unsafe {
            GetClientRect(strip, &mut bounds);
        }
        if x < 0 || x >= bounds.right || y < 0 || y >= bounds.bottom {
            return None;
        }
        let count = self.tabs.borrow().len();
        for index in 0..count {
            let mut rect = Rect::default();
            unsafe {
                SendMessageW(
                    strip,
                    TCM_GETITEMRECT,
                    index,
                    &mut rect as *mut Rect as isize,
                );
            }
            if x >= rect.left && x < rect.right {
                return Some((index, x >= rect.right - self.scale(24)));
            }
        }
        None
    }

    pub(super) fn move_tab(&self, source: usize, target: usize) {
        let labels = {
            let mut tabs = self.tabs.borrow_mut();
            if source >= tabs.len() || target >= tabs.len() {
                return;
            }
            let tab = tabs.remove(source);
            tabs.insert(target, tab);
            (source.min(target)..=source.max(target))
                .map(|index| (index, tabs[index].label()))
                .collect::<Vec<_>>()
        };
        self.active.set(target);
        for (index, label) in labels {
            self.tab_item(TCM_SETITEMW, index, &label);
        }
        self.select(target);
    }

    pub fn close_group(&self, keep: usize, right_only: bool) {
        let count = self.tabs.borrow().len();
        if keep >= count {
            return;
        }
        let closing: Vec<_> = (0..count)
            .filter(|&i| {
                !self.tabs.borrow()[i].document.pinned && (i > keep || (!right_only && i < keep))
            })
            .collect();
        if closing.is_empty() {
            return;
        }
        for &index in &closing {
            if !self.can_discard(index) {
                return;
            }
        }
        let remaining = keep - closing.iter().filter(|&&i| i < keep).count();
        self.select(keep);
        for index in closing.into_iter().rev() {
            self.remove_tab(index);
        }
        self.select(remaining);
    }

    pub fn remove_tab(&self, index: usize) {
        self.keep_closed(index);
        self.remember_cursor(index);
        let tab = self.tabs.borrow_mut().remove(index);
        recovery::remove(tab.draft.as_deref());
        unsafe {
            SendMessageW(self.tab_strip.get(), TCM_DELETEITEM, index, 0);
            DestroyWindow(tab.editor);
        }
    }
}
