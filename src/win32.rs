use std::ffi::c_void;

pub type Handle = isize;
#[repr(C)]
#[derive(Default)]
pub struct Paint {
    pub dc: Handle,
    erase: i32,
    area: Rect,
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
pub struct Tracking {
    pub size: u32,
    pub flags: u32,
    pub window: Handle,
    pub time: u32,
}

pub const WM_VSCROLL: u32 = 0x115;
pub const EM_GETSCROLLPOS: u32 = 0x04dd;
pub const EM_SETSCROLLPOS: u32 = 0x04de;
#[repr(C)]
#[derive(Default)]
pub struct ScrollInfo {
    pub size: u32,
    pub mask: u32,
    pub min: i32,
    pub max: i32,
    pub page: u32,
    pub pos: i32,
    pub track: i32,
}
pub const WM_PAINT: u32 = 0x000f;
pub const WM_DROPFILES: u32 = 0x0233;
pub const ES_NOOLEDRAGDROP: u32 = 0x0008;

#[repr(C)]
#[derive(Default)]
pub struct WindowPlacement {
    pub length: u32,
    pub flags: u32,
    pub show: u32,
    pub minimized: Point,
    pub maximized: Point,
    pub normal: Rect,
}

#[link(name = "shell32")]
extern "system" {
    pub fn DragAcceptFiles(window: Handle, accept: i32);
    pub fn DragQueryFileW(drop: Handle, index: u32, name: *mut u16, capacity: u32) -> u32;
    pub fn DragFinish(drop: Handle);
}
pub const WM_MOUSELEAVE: u32 = 0x02a3;
pub const WM_PRINTCLIENT: u32 = 0x0318;
pub type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
pub struct WindowClass {
    pub style: u32,
    pub procedure: Option<WndProc>,
    pub class_extra: i32,
    pub window_extra: i32,
    pub instance: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub background: Handle,
    pub menu_name: *const u16,
    pub class_name: *const u16,
}

#[repr(C)]
#[derive(Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct DrawItem {
    pub control_type: u32,
    pub id: u32,
    pub item: u32,
    pub action: u32,
    pub state: u32,
    pub window: Handle,
    pub dc: Handle,
    pub rect: Rect,
    pub data: usize,
}

#[repr(C)]
pub struct MinMaxInfo {
    pub reserved: Point,
    pub maximum_size: Point,
    pub maximum_position: Point,
    pub minimum_track_size: Point,
    pub maximum_track_size: Point,
}

#[repr(C)]
#[derive(Default)]
pub struct Message {
    pub window: Handle,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub point: Point,
    pub private: u32,
}

#[repr(C)]
pub struct OpenFileName {
    pub size: u32,
    pub owner: Handle,
    pub instance: Handle,
    pub filter: *const u16,
    pub custom_filter: *mut u16,
    pub custom_filter_max: u32,
    pub filter_index: u32,
    pub file: *mut u16,
    pub file_max: u32,
    pub file_title: *mut u16,
    pub file_title_max: u32,
    pub initial_directory: *const u16,
    pub title: *const u16,
    pub flags: u32,
    pub file_offset: u16,
    pub extension_offset: u16,
    pub default_extension: *const u16,
    pub custom_data: isize,
    pub hook: Option<unsafe extern "system" fn(Handle, u32, usize, isize) -> usize>,
    pub template: *const u16,
    pub reserved: *mut c_void,
    pub reserved_value: u32,
    pub flags_extended: u32,
}

#[repr(C)]
pub struct CommonControls {
    pub size: u32,
    pub classes: u32,
}

#[repr(C)]
pub struct Notification {
    pub source: Handle,
    pub id: usize,
    pub code: i32,
}

#[repr(C)]
pub struct TabItem {
    pub mask: u32,
    pub state: u32,
    pub state_mask: u32,
    pub text: *const u16,
    pub text_max: i32,
    pub image: i32,
    pub parameter: isize,
}

#[repr(C)]
pub struct CopyData {
    pub kind: usize,
    pub size: u32,
    pub data: *const c_void,
}

pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_AUTOVSCROLL: u32 = 0x0040;
pub const ES_NOHIDESEL: u32 = 0x0100;
pub const CW_USEDEFAULT: i32 = i32::MIN;
pub const COLOR_BTNFACE: Handle = 15;
pub const IDC_ARROW: usize = 32512;
pub const APP_ICON: usize = 101;
pub const GWLP_USERDATA: i32 = -21;
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUERYENDSESSION: u32 = 0x0011;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_COPYDATA: u32 = 0x004A;
pub const WM_NOTIFY: u32 = 0x004E;
pub const WM_NCCREATE: u32 = 0x0081;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_DRAWITEM: u32 = 0x002B;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_CTLCOLORLISTBOX: u32 = 0x0134;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_UNDO: u32 = 0x0304;
pub const WM_CUT: u32 = 0x0300;
pub const WM_COPY: u32 = 0x0301;
pub const WM_PASTE: u32 = 0x0302;
pub const WS_HSCROLL: u32 = 0x0010_0000;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const EM_REPLACESEL: u32 = 0x00C2;
pub const EM_SCROLLCARET: u32 = 0x00B7;
pub const EM_SETBKGNDCOLOR: u32 = 0x0443;
pub const EM_SETCHARFORMAT: u32 = 0x0444;
pub const EM_SETTARGETDEVICE: u32 = 0x0448;
pub const EM_SETEVENTMASK: u32 = 0x0445;
pub const EM_EXGETSEL: u32 = 0x0434;
pub const EM_EXSETSEL: u32 = 0x0437;
pub const EM_SETTEXTMODE: u32 = 0x0459;
pub const EM_REDO: u32 = 0x0454;
pub const EM_SETZOOM: u32 = 0x04E1;
pub const EM_FINDTEXTEXW: u32 = 0x047C;
pub const EN_SELCHANGE: i32 = 0x0702;
pub const WM_APP: u32 = 0x8000;
pub const EN_CHANGE: u16 = 0x0300;
pub const EM_SETSEL: u32 = 0x00B1;
pub const EM_SETRECTNP: u32 = 0x00B4;
pub const EM_LIMITTEXT: u32 = 0x00C5;
pub const EM_EMPTYUNDOBUFFER: u32 = 0x00CD;
pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const SW_SHOW: i32 = 5;
pub const SW_HIDE: i32 = 0;
pub const SW_RESTORE: i32 = 9;
pub const ICC_TAB_CLASSES: u32 = 8;
pub const TCS_FIXEDWIDTH: u32 = 0x0400;
pub const TCS_FOCUSNEVER: u32 = 0x8000;
pub const TCM_GETITEMRECT: u32 = 0x130A;
pub const TCIF_TEXT: u32 = 1;
pub const TCM_GETCURSEL: u32 = 0x130B;
pub const TCM_SETCURSEL: u32 = 0x130C;
pub const TCM_DELETEITEM: u32 = 0x1308;
pub const TCM_SETITEMSIZE: u32 = 0x1329;
pub const TCM_SETITEMW: u32 = 0x133D;
pub const TCM_INSERTITEMW: u32 = 0x133E;
pub const TCN_SELCHANGE: i32 = -551;
pub const MB_OK: u32 = 0;
pub const MB_YESNOCANCEL: u32 = 3;
pub const MB_ICONERROR: u32 = 0x10;
pub const MB_ICONWARNING: u32 = 0x30;
pub const IDYES: i32 = 6;
pub const IDNO: i32 = 7;
pub const OFN_OVERWRITEPROMPT: u32 = 0x0002;
pub const OFN_HIDEREADONLY: u32 = 0x0004;
pub const OFN_NOCHANGEDIR: u32 = 0x0008;
pub const OFN_ALLOWMULTISELECT: u32 = 0x0200;
pub const OFN_PATHMUSTEXIST: u32 = 0x0800;
pub const OFN_FILEMUSTEXIST: u32 = 0x1000;
pub const OFN_EXPLORER: u32 = 0x0008_0000;

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    pub fn GlobalAlloc(flags: u32, size: usize) -> Handle;
    pub fn GlobalLock(block: Handle) -> *mut u16;
    pub fn GlobalUnlock(block: Handle) -> i32;
    pub fn GlobalFree(block: Handle) -> Handle;
    pub fn GetLocalTime(time: *mut [u16; 8]);
    pub fn LoadLibraryExW(name: *const u16, reserved: Handle, flags: u32) -> Handle;
    pub fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
    pub fn FreeLibrary(module: Handle) -> i32;
    pub fn CreateMutexW(attributes: *const c_void, owned: i32, name: *const u16) -> Handle;
    pub fn WaitForSingleObject(object: Handle, milliseconds: u32) -> u32;
    pub fn ReleaseMutex(object: Handle) -> i32;
    pub fn CloseHandle(object: Handle) -> i32;
}

#[link(name = "user32")]
extern "system" {
    pub fn SetProcessDPIAware() -> i32;
    pub fn GetWindowPlacement(window: Handle, placement: *mut WindowPlacement) -> i32;
    pub fn SetWindowPlacement(window: Handle, placement: *const WindowPlacement) -> i32;
    pub fn GetScrollInfo(hwnd: Handle, bar: i32, info: *mut ScrollInfo) -> i32;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn IsZoomed(hwnd: Handle) -> i32;
    pub fn ScreenToClient(hwnd: Handle, point: *mut Point) -> i32;
    pub fn DrawIconEx(
        dc: Handle,
        x: i32,
        y: i32,
        icon: Handle,
        width: i32,
        height: i32,
        step: u32,
        brush: Handle,
        flags: u32,
    ) -> i32;
    pub fn GetDC(window: Handle) -> Handle;
    pub fn ReleaseDC(window: Handle, dc: Handle) -> i32;
    pub fn HideCaret(window: Handle) -> i32;
    pub fn ShowCaret(window: Handle) -> i32;
    pub fn OpenClipboard(window: Handle) -> i32;
    pub fn CloseClipboard() -> i32;
    pub fn EmptyClipboard() -> i32;
    pub fn SetClipboardData(format: u32, data: Handle) -> Handle;
    pub fn GetDpiForWindow(window: Handle) -> u32;
    pub fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
    pub fn GetWindowThreadProcessId(window: Handle, process: *mut u32) -> u32;
    pub fn AllowSetForegroundWindow(process: u32) -> i32;
    pub fn SetForegroundWindow(window: Handle) -> i32;
    pub fn IsIconic(window: Handle) -> i32;
    pub fn FindWindowExW(
        parent: Handle,
        after: Handle,
        class: *const u16,
        title: *const u16,
    ) -> Handle;
    pub fn PostMessageW(window: Handle, message: u32, wparam: usize, lparam: isize) -> i32;
    pub fn SendMessageTimeoutW(
        window: Handle,
        message: u32,
        wparam: usize,
        lparam: isize,
        flags: u32,
        milliseconds: u32,
        result: *mut usize,
    ) -> isize;
    pub fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    pub fn LoadIconW(instance: Handle, name: *const u16) -> Handle;
    pub fn RegisterClassW(class: *const WindowClass) -> u16;
    pub fn CreateWindowExW(
        extended_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        parameter: *const c_void,
    ) -> Handle;
    pub fn SetWindowLongPtrW(window: Handle, index: i32, value: isize) -> isize;
    pub fn GetWindowLongPtrW(window: Handle, index: i32) -> isize;
    pub fn DefWindowProcW(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
    pub fn GetMessageW(message: *mut Message, window: Handle, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(message: *const Message) -> i32;
    pub fn DispatchMessageW(message: *const Message) -> isize;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn PostQuitMessage(exit_code: i32);
    pub fn DestroyWindow(window: Handle) -> i32;
    pub fn ShowWindow(window: Handle, command: i32) -> i32;
    pub fn GetClientRect(window: Handle, rect: *mut Rect) -> i32;
    pub fn MoveWindow(window: Handle, x: i32, y: i32, width: i32, height: i32, repaint: i32)
        -> i32;
    pub fn SetFocus(window: Handle) -> Handle;
    pub fn GetFocus() -> Handle;
    pub fn SetCapture(window: Handle) -> Handle;
    pub fn ReleaseCapture() -> i32;
    pub fn ClientToScreen(window: Handle, point: *mut Point) -> i32;
    pub fn KillTimer(window: Handle, id: usize) -> i32;
    pub fn ShowScrollBar(window: Handle, bar: i32, show: i32) -> i32;
    pub fn SendMessageW(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
    pub fn SetWindowTextW(window: Handle, text: *const u16) -> i32;
    pub fn GetWindowTextLengthW(window: Handle) -> i32;
    pub fn GetWindowTextW(window: Handle, buffer: *mut u16, capacity: i32) -> i32;
    pub fn MessageBoxW(owner: Handle, text: *const u16, caption: *const u16, flags: u32) -> i32;
    pub fn InvalidateRect(window: Handle, rect: *const Rect, erase: i32) -> i32;
    pub fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
    pub fn BeginPaint(window: Handle, paint: *mut Paint) -> Handle;
    pub fn EndPaint(window: Handle, paint: *const Paint) -> i32;

    pub fn TrackMouseEvent(event: *mut Tracking) -> i32;
    pub fn DrawTextW(dc: Handle, text: *const u16, count: i32, rect: *mut Rect, flags: u32) -> i32;
    pub fn GetWindowRect(window: Handle, rect: *mut Rect) -> i32;
    pub fn CreatePopupMenu() -> Handle;
    pub fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        owner: Handle,
        rect: *const Rect,
    ) -> u32;
    pub fn DestroyMenu(menu: Handle) -> i32;
    pub fn SetTimer(window: Handle, id: usize, elapsed: u32, callback: usize) -> usize;
}

#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(controls: *const CommonControls) -> i32;
    pub fn SetWindowSubclass(
        window: Handle,
        procedure: Option<
            unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize,
        >,
        id: usize,
        data: usize,
    ) -> i32;
    pub fn DefSubclassProc(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        output_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> Handle;
    pub fn DeleteObject(object: Handle) -> i32;
    pub fn GetStockObject(index: i32) -> Handle;
    pub fn SetDCBrushColor(dc: Handle, color: u32) -> u32;
    pub fn SaveDC(dc: Handle) -> i32;
    pub fn RestoreDC(dc: Handle, index: i32) -> i32;
    pub fn IntersectClipRect(dc: Handle, l: i32, t: i32, r: i32, b: i32) -> i32;
    pub fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, n: i32) -> i32;
    pub fn RoundRect(
        dc: Handle,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    pub fn CreateSolidBrush(color: u32) -> Handle;
    pub fn SetTextColor(dc: Handle, color: u32) -> u32;
    pub fn SetBkColor(dc: Handle, color: u32) -> u32;
    pub fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub fn SelectObject(dc: Handle, object: Handle) -> Handle;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(dialog: *mut OpenFileName) -> i32;
    pub fn GetSaveFileNameW(dialog: *mut OpenFileName) -> i32;
    pub fn CommDlgExtendedError() -> u32;
}
