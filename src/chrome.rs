use super::*;

#[link(name = "user32")]
extern "system" {
    fn DrawFocusRect(dc: Handle, rect: *const Rect) -> i32;
}

pub(super) unsafe fn track_leave(window: Handle) {
    TrackMouseEvent(&mut Tracking {
        size: std::mem::size_of::<Tracking>() as u32,
        flags: 2,
        window,
        time: 0,
    });
}

pub(super) unsafe extern "system" fn button_proc(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    _: usize,
    data: usize,
) -> isize {
    let app = &*(data as *const App);
    if message == WM_ERASEBKGND {
        // WM_DRAWITEM already fills the complete button, including its corners.
        return 1;
    }
    if message == WM_MOUSEMOVE && app.hovered.replace(window) != window {
        track_leave(window);
        InvalidateRect(window, null(), 0);
    } else if message == WM_MOUSELEAVE && app.hovered.get() == window {
        app.hovered.set(0);
        InvalidateRect(window, null(), 0);
    }
    DefSubclassProc(window, message, wparam, lparam)
}

pub(super) unsafe fn shape(dc: Handle, r: Rect, color: u32, rounding: i32) {
    let pen = SelectObject(dc, GetStockObject(8)); // NULL_PEN
    let brush = SelectObject(dc, GetStockObject(18)); // DC_BRUSH
    let old = SetDCBrushColor(dc, color);
    RoundRect(
        dc,
        r.left,
        r.top,
        r.right + 1,
        r.bottom + 1,
        rounding,
        rounding,
    );
    SetDCBrushColor(dc, old);
    SelectObject(dc, brush);
    SelectObject(dc, pen);
}

pub(super) unsafe fn label(
    dc: Handle,
    mut r: Rect,
    font: Handle,
    ink: u32,
    value: &str,
    center: bool,
) {
    let prev = SelectObject(dc, font);
    let color = SetTextColor(dc, ink);
    let mode = SetBkMode(dc, 1);
    DrawTextW(
        dc,
        wide(value).as_ptr(),
        -1,
        &mut r,
        0x0004 | 0x0020 | 0x0800 | 0x8000 | u32::from(center),
    );
    SetBkMode(dc, mode);
    SetTextColor(dc, color);
    SelectObject(dc, prev);
}

// Keep the native dropdown and scrolling behavior. Only draw the closed
// pickers and the two arrows created by the tab control on overflow.
pub(super) unsafe extern "system" fn picker_proc(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    kind: usize,
    data: usize,
) -> isize {
    let app = &*(data as *const App);
    if message == WM_CTLCOLORLISTBOX || message == WM_CTLCOLOREDIT {
        let p = appearance::palette(app.appearance.get().dark);
        SetBkColor(wparam as Handle, p.edit);
        SetTextColor(wparam as Handle, p.ink);
        return app.brushes.get()[1];
    }
    if !matches!(message, WM_PAINT | WM_PRINTCLIENT | 0x0317) {
        let result = button_proc(window, message, wparam, lparam, kind, data);
        if matches!(
            message,
            WM_SETFOCUS
                | 0x0008
                | 0x014e
                | 0x014f
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_CAPTURECHANGED
                | WM_KEYDOWN
        ) {
            InvalidateRect(window, null(), 0);
        }
        return result;
    }
    let mut paint = Paint::default();
    let dc = if message == WM_PAINT && wparam == 0 {
        BeginPaint(window, &mut paint)
    } else {
        wparam as Handle
    };
    let mut r = Rect::default();
    GetClientRect(window, &mut r);
    let p = appearance::palette(app.appearance.get().dark);
    let f = app.fonts.get();
    let s = |n| app.scale(n);
    let hover = app.hovered.get() == window;
    if kind == 2 {
        FillRect(dc, &r, app.brushes.get()[2]);
        if hover {
            shape(dc, r, p.hover, s(8));
        }
        label(
            dc,
            Rect {
                right: r.right / 2,
                ..r
            },
            f[3],
            p.muted,
            "\u{e76b}",
            true,
        );
        label(
            dc,
            Rect {
                left: r.right / 2,
                ..r
            },
            f[3],
            p.muted,
            "\u{e76c}",
            true,
        );
    } else {
        FillRect(dc, &r, app.brushes.get()[0]);
        shape(
            dc,
            r,
            if GetFocus() == window {
                p.muted
            } else {
                p.border
            },
            s(9),
        );
        let inner = Rect {
            left: 1,
            top: 1,
            right: r.right - 1,
            bottom: r.bottom - 1,
        };
        let fill = if SendMessageW(window, 0x0157, 0, 0) != 0 {
            // CB_GETDROPPEDSTATE
            p.pressed
        } else if hover {
            p.hover
        } else {
            p.edit
        };
        shape(dc, inner, fill, s(8));
        let mut text = [0u16; 64];
        let n = GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32);
        let split = r.right - s(23);
        label(
            dc,
            Rect {
                left: s(7),
                right: split,
                ..r
            },
            f[1],
            p.ink,
            &String::from_utf16_lossy(&text[..n as usize]),
            false,
        );
        label(
            dc,
            Rect { left: split, ..r },
            f[3],
            p.muted,
            "\u{e70d}",
            true,
        );
    }
    if message == WM_PAINT && wparam == 0 {
        EndPaint(window, &paint);
    }
    0
}

impl App {
    pub(super) unsafe fn style_scroll_buttons(&self) {
        let arrows = FindWindowExW(
            self.tab_strip.get(),
            0,
            wide("msctls_updown32").as_ptr(),
            null(),
        );
        if arrows != 0 {
            SetWindowSubclass(arrows, Some(picker_proc), 2, self as *const App as usize);
            InvalidateRect(arrows, null(), 0);
        }
    }
    pub(super) unsafe fn paint_background(&self, dc: Handle) {
        let mut area = Rect::default();
        GetClientRect(self.window.get(), &mut area);
        FillRect(dc, &area, self.brushes.get()[0]);
        area.bottom = self.scale(34);
        FillRect(dc, &area, self.brushes.get()[2]);
        DrawIconEx(
            dc,
            self.scale(11),
            self.scale(8),
            LoadIconW(GetModuleHandleW(null()), APP_ICON as *const u16),
            self.scale(18),
            self.scale(18),
            0,
            0,
            3,
        );
        if self.show_settings.get() {
            let col = ((area.right - self.scale(22)) / 2).min(self.scale(320));
            let x = (area.right - col * 2) / 2 + col;
            label(
                dc,
                Rect {
                    left: x,
                    right: x + col,
                    top: self.scale(70),
                    bottom: self.scale(98),
                },
                self.fonts.get()[1],
                appearance::palette(self.appearance.get().dark).ink,
                "Recuperación y código",
                true,
            );
        }
    }

    pub(super) unsafe fn paint_tabs(&self, dc: Handle) {
        let strip = self.tab_strip.get();
        let mut bounds = Rect::default();
        GetClientRect(strip, &mut bounds);
        FillRect(dc, &bounds, self.brushes.get()[2]);
        let colors = appearance::palette(self.appearance.get().dark);
        let fonts = self.fonts.get();
        let s = |n| self.scale(n);
        let active = self.active.get();
        let hot = self.hot_tab.get();
        let tabs = self.tabs.borrow();
        for (index, tab) in tabs.iter().enumerate() {
            let mut r = Rect::default();
            if SendMessageW(strip, TCM_GETITEMRECT, index, &mut r as *mut Rect as isize) == 0
                || r.right <= 0
            {
                continue;
            }
            if r.left >= bounds.right {
                break;
            }
            r.top = 0;
            r.bottom = bounds.bottom;
            let selected = index == active;
            let hover = hot.map(|h| h.0) == Some(index);
            if selected {
                shape(
                    dc,
                    Rect {
                        bottom: r.bottom + s(9),
                        ..r
                    },
                    colors.surface,
                    s(14),
                );
            } else if hover {
                shape(
                    dc,
                    Rect {
                        left: r.left + 1,
                        right: r.right - 1,
                        ..r
                    },
                    colors.hover,
                    s(10),
                );
            } else if index + 1 != active {
                shape(
                    dc,
                    Rect {
                        left: r.right - 1,
                        top: s(7),
                        bottom: s(23),
                        ..r
                    },
                    colors.border,
                    1,
                );
            }
            let ink = if selected { colors.ink } else { colors.muted };
            let x = r.right - s(14);
            let y = r.bottom / 2;
            let close = Rect {
                left: x - s(10),
                right: x + s(10),
                top: y - s(10),
                bottom: y + s(10),
            };
            if hot == Some((index, true)) {
                shape(dc, close, colors.pressed, s(4));
            }
            label(dc, close, fonts[3], ink, "\u{e8bb}", true);
            label(
                dc,
                Rect {
                    left: r.left + s(10),
                    right: close.left - s(3),
                    ..r
                },
                fonts[2],
                ink,
                &tab.label(),
                false,
            );
        }
    }

    pub(super) unsafe fn draw_control(&self, item: &DrawItem) {
        let dark = self.appearance.get().dark;
        let colors = appearance::palette(dark);
        let f = self.fonts.get();
        let dc = item.dc;
        let r = item.rect;
        let id = item.id as u16;
        let s = |n| self.scale(n);
        let span = |a, b| Rect {
            left: s(a),
            right: s(b),
            ..r
        };
        let title = matches!(id, ADD_TAB | MINIMIZE | MAXIMIZE | CLOSE_WINDOW);
        FillRect(dc, &r, self.brushes.get()[if title { 2 } else { 0 }]);
        let hover = self.hovered.get() == item.window;
        let pressed = item.state & 1 != 0;
        let mut ink = colors.ink;
        if hover || pressed || id == SETTINGS && self.show_settings.get() {
            let bg = if id == CLOSE_WINDOW {
                ink = 0xffffff;
                0x2311c4
            } else if pressed {
                colors.pressed
            } else {
                colors.hover
            };
            shape(dc, r, bg, if title && id != ADD_TAB { 1 } else { s(8) });
        } else if id >= 200 {
            shape(
                dc,
                Rect {
                    left: s(2),
                    right: r.right - s(2),
                    top: 1,
                    bottom: r.bottom - 1,
                },
                colors.edit,
                s(8),
            );
        }
        match id {
            MINIMIZE | MAXIMIZE | CLOSE_WINDOW | ADD_TAB | SETTINGS => {
                let glyph = match id {
                    MINIMIZE => "\u{e921}",
                    MAXIMIZE if IsZoomed(self.window.get()) != 0 => "\u{e923}",
                    MAXIMIZE => "\u{e922}",
                    CLOSE_WINDOW => "\u{e8bb}",
                    SETTINGS => "\u{e713}",
                    _ => "\u{e710}",
                };
                label(
                    dc,
                    r,
                    if matches!(id, SETTINGS | ADD_TAB) {
                        f[4]
                    } else {
                        f[3]
                    },
                    ink,
                    glyph,
                    true,
                );
            }
            THEME => {
                label(dc, span(2, 25), f[4], ink, "\u{e706}", true);
                label(dc, span(25, 63), f[2], ink, "Claro", true);
                let y = r.bottom / 2;
                let x = if dark { s(94) } else { s(76) };
                shape(
                    dc,
                    Rect {
                        top: y - s(9),
                        bottom: y + s(9),
                        ..span(67, 103)
                    },
                    if dark { 0xecd576 } else { 0x79746e },
                    s(18),
                );
                shape(
                    dc,
                    Rect {
                        left: x - s(6),
                        right: x + s(6),
                        top: y - s(6),
                        bottom: y + s(6),
                    },
                    if dark { 0x262626 } else { 0xffffff },
                    s(12),
                );
                label(dc, span(109, 131), f[4], ink, "\u{e708}", true);
                label(dc, span(131, 179), f[2], ink, "Oscuro", true);
            }
            _ => {
                let mut text = [0u16; 128];
                let len = GetWindowTextW(item.window, text.as_mut_ptr(), text.len() as i32);
                label(
                    dc,
                    r,
                    f[1],
                    ink,
                    &String::from_utf16_lossy(&text[..len as usize]),
                    true,
                );
            }
        }
        if item.state & 0x0210 == 0x0010 {
            // ODS_FOCUS without ODS_NOFOCUSRECT
            let inset = s(3);
            DrawFocusRect(
                dc,
                &Rect {
                    left: inset,
                    top: inset,
                    right: r.right - inset,
                    bottom: r.bottom - inset,
                },
            );
        }
    }
}
