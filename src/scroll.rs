use super::*;

#[derive(Default)]
struct Axis {
    window: Cell<Handle>,
    hover: Cell<bool>,
    anchor: Cell<Option<i32>>,
}

impl Axis {
    fn refresh(&self) {
        let bar = self.window.get();
        if bar != 0 {
            unsafe {
                InvalidateRect(bar, null(), 0);
            }
        }
    }
}

#[derive(Default)]
pub struct Bar {
    vertical: Axis,
    horizontal: Axis,
    editor: Cell<Handle>,
    visible: Cell<bool>,
    horizontal_visible: Cell<bool>,
}

impl Bar {
    pub fn visible(&self, show: bool) {
        self.visible.set(show);
        unsafe {
            ShowWindow(
                self.vertical.window.get(),
                if show { SW_SHOW } else { SW_HIDE },
            );
        }
        self.refresh();
    }

    pub fn refresh(&self) {
        self.vertical.refresh();
        // Wrapping can change the non-client area without a new app layout.
        let editor = self.editor.get();
        let show = self.visible.get()
            && editor != 0
            && unsafe { GetWindowLongPtrW(editor, -16) as u32 & WS_HSCROLL != 0 };
        if self.horizontal_visible.replace(show) != show {
            unsafe {
                ShowWindow(
                    self.horizontal.window.get(),
                    if show { SW_SHOW } else { SW_HIDE },
                );
            }
        }
        if show {
            self.horizontal.refresh();
        }
    }
}

struct Thumb {
    start: i32,
    length: i32,
    travel: i32,
    range: i64,
}

impl App {
    pub(super) fn create_scrollbar(&self) -> bool {
        // The overlays keep both native RichEdit ranges and keyboard behavior.
        for (axis, id, vertical) in [
            (&self.scroll.vertical, 153, 1),
            (&self.scroll.horizontal, 154, 0),
        ] {
            let bar = self.create_control("STATIC", "", id, 0x0100);
            if bar == 0
                || unsafe {
                    SetWindowSubclass(
                        bar,
                        Some(scroll_proc),
                        vertical,
                        self as *const App as usize,
                    ) == 0
                }
            {
                return false;
            }
            axis.window.set(bar);
        }
        true
    }

    pub(super) unsafe fn layout_scrollbar(&self, width: i32, top: i32, height: i32) {
        let editor = self.active_editor();
        self.scroll.editor.set(editor);
        let mut client = Rect::default();
        GetClientRect(editor, &mut client);
        let gutter = (width - client.right).max(0);
        let bottom = if height > client.bottom {
            height - client.bottom
        } else {
            GetSystemMetrics(3) // SM_CYHSCROLL
        };
        MoveWindow(
            self.scroll.vertical.window.get(),
            client.right,
            top,
            gutter,
            height,
            1,
        );
        MoveWindow(
            self.scroll.horizontal.window.get(),
            0,
            top + height - bottom,
            client.right,
            bottom,
            1,
        );
        self.scroll.refresh();
    }

    unsafe fn thumb(&self, editor: Handle, vertical: bool, extent: i32) -> Option<Thumb> {
        let mut info = ScrollInfo {
            size: size_of::<ScrollInfo>() as u32,
            mask: 7,
            ..Default::default()
        };
        if editor == 0 || GetScrollInfo(editor, i32::from(vertical), &mut info) == 0 {
            return None;
        }
        // During background layout RichEdit initially reports a range without a page.
        let page = if info.page == 0 {
            i64::from(extent - self.scale(20))
        } else {
            i64::from(info.page)
        };
        let full = i64::from(info.max) - i64::from(info.min) + 1;
        let range = full - page;
        let track = extent - 2 * self.scale(3);
        if range <= 0 || page <= 0 || track <= self.scale(26) {
            return None;
        }
        let length = ((i64::from(track) * page) / full) as i32;
        let length = length.clamp(self.scale(24), track - 1);
        let travel = track - length;
        let position = (i64::from(info.pos) - i64::from(info.min)).clamp(0, range);
        let start = self.scale(3) + ((position * i64::from(travel) + range / 2) / range) as i32;
        Some(Thumb {
            start,
            length,
            travel,
            range,
        })
    }

    unsafe fn paint_scrollbar(
        &self,
        dc: Handle,
        rect: Rect,
        bar: &Axis,
        vertical: bool,
        thumb: Option<Thumb>,
    ) {
        FillRect(dc, &rect, self.brushes.get()[1]);
        let Some(thumb) = thumb else { return };
        let dragging = bar.anchor.get().is_some();
        let hot = bar.hover.get() || dragging;
        let thickness = if vertical { rect.right } else { rect.bottom };
        let width = self.scale(if hot { 7 } else { 3 }).min(thickness);
        let left = (thickness - width) / 2;
        let color = match (self.appearance.get().dark, hot, dragging) {
            (true, _, true) => 0xc2c2c2,
            (true, true, _) => 0xb5b5b5,
            (true, false, _) => 0x9d9d9d,
            (false, _, true) => 0x606060,
            (false, true, _) => 0x888888,
            (false, false, _) => 0xb3b3b3,
        };
        let area = if vertical {
            Rect {
                left,
                right: left + width,
                top: thumb.start,
                bottom: thumb.start + thumb.length,
            }
        } else {
            Rect {
                left: thumb.start,
                right: thumb.start + thumb.length,
                top: left,
                bottom: left + width,
            }
        };
        chrome::shape(dc, area, color, width);
    }
}

unsafe extern "system" fn scroll_proc(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    axis: usize,
    data: usize,
) -> isize {
    let app = &*(data as *const App);
    let vertical = axis != 0;
    let bar = if vertical {
        &app.scroll.vertical
    } else {
        &app.scroll.horizontal
    };
    let mut rect = Rect::default();
    GetClientRect(window, &mut rect);
    let extent = if vertical { rect.bottom } else { rect.right };
    let coordinate = (if vertical { lparam >> 16 } else { lparam }) as i16 as i32;
    match message {
        WM_ERASEBKGND => return 1,
        WM_PAINT | WM_PRINTCLIENT => {
            let mut paint = Paint::default();
            let dc = if message == WM_PAINT {
                BeginPaint(window, &mut paint)
            } else {
                wparam as Handle
            };
            let thumb = app.thumb(app.active_editor(), vertical, extent);
            app.paint_scrollbar(dc, rect, bar, vertical, thumb);
            if message == WM_PAINT {
                EndPaint(window, &paint);
            }
        }
        WM_MOUSEWHEEL => return SendMessageW(app.active_editor(), message, wparam, lparam),
        WM_LBUTTONDOWN => {
            let editor = app.active_editor();
            if let Some(thumb) = app.thumb(editor, vertical, extent) {
                SetFocus(editor);
                if (thumb.start..thumb.start + thumb.length).contains(&coordinate) {
                    bar.anchor.set(Some(coordinate - thumb.start));
                    SetCapture(window);
                } else {
                    let page = if coordinate < thumb.start { 2 } else { 3 };
                    SendMessageW(editor, if vertical { WM_VSCROLL } else { 0x0114 }, page, 0);
                }
                bar.refresh();
            }
        }
        WM_MOUSEMOVE => {
            if !bar.hover.replace(true) {
                chrome::track_leave(window);
                bar.refresh();
            }
            if let Some(anchor) = bar.anchor.get() {
                let editor = app.active_editor();
                if let Some(thumb) = app.thumb(editor, vertical, extent) {
                    let offset = (coordinate - anchor - app.scale(3)).clamp(0, thumb.travel);
                    let mut point = Point::default();
                    SendMessageW(
                        editor,
                        EM_GETSCROLLPOS,
                        0,
                        &mut point as *mut Point as isize,
                    );
                    let pos = (i64::from(offset) * thumb.range / i64::from(thumb.travel)) as i32;
                    if vertical {
                        point.y = pos;
                    } else {
                        point.x = pos;
                    }
                    SendMessageW(editor, EM_SETSCROLLPOS, 0, &point as *const Point as isize);
                }
            }
        }
        WM_LBUTTONUP => {
            if bar.anchor.take().is_some() {
                ReleaseCapture();
                bar.refresh();
            }
        }
        WM_CAPTURECHANGED => {
            bar.anchor.set(None);
            bar.refresh();
        }
        WM_MOUSELEAVE => {
            bar.hover.set(false);
            bar.refresh();
        }
        _ => return DefSubclassProc(window, message, wparam, lparam),
    }
    0
}
