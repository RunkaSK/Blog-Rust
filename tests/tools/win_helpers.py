import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import subprocess
import time


user = c.WinDLL("user32", use_last_error=True)
kernel = c.WinDLL("kernel32", use_last_error=True)
callback_type = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)


def api(module, name, result, *arguments):
    function = getattr(module, name)
    function.restype = result
    function.argtypes = arguments
    return function


class Startup(c.Structure):
    _fields_ = [
        ("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR),
        ("title", w.LPWSTR), ("x", w.DWORD), ("y", w.DWORD), ("width", w.DWORD),
        ("height", w.DWORD), ("columns", w.DWORD), ("lines", w.DWORD),
        ("fill", w.DWORD), ("flags", w.DWORD), ("show", w.WORD),
        ("reserved_size", w.WORD), ("reserved2", c.c_void_p),
        ("stdin", w.HANDLE), ("stdout", w.HANDLE), ("stderr", w.HANDLE),
    ]


class Process(c.Structure):
    _fields_ = [("handle", w.HANDLE), ("thread", w.HANDLE), ("id", w.DWORD), ("tid", w.DWORD)]


create_desktop = api(user, "CreateDesktopW", w.HANDLE, w.LPCWSTR, w.LPCWSTR, c.c_void_p, w.DWORD, w.DWORD, c.c_void_p)
set_desktop = api(user, "SetThreadDesktop", w.BOOL, w.HANDLE)
close_desktop = api(user, "CloseDesktop", w.BOOL, w.HANDLE)
thread_desktop = api(user, "GetThreadDesktop", w.HANDLE, w.DWORD)
thread_id = api(kernel, "GetCurrentThreadId", w.DWORD)
create_process = api(kernel, "CreateProcessW", w.BOOL, w.LPCWSTR, w.LPWSTR, c.c_void_p, c.c_void_p, w.BOOL, w.DWORD, c.c_void_p, w.LPCWSTR, c.POINTER(Startup), c.POINTER(Process))
close_handle = api(kernel, "CloseHandle", w.BOOL, w.HANDLE)
wait = api(kernel, "WaitForSingleObject", w.DWORD, w.HANDLE, w.DWORD)
terminate = api(kernel, "TerminateProcess", w.BOOL, w.HANDLE, w.UINT)
enum_windows = api(user, "EnumWindows", w.BOOL, callback_type, w.LPARAM)
enum_children = api(user, "EnumChildWindows", w.BOOL, w.HWND, callback_type, w.LPARAM)
class_name = api(user, "GetClassNameW", c.c_int, w.HWND, w.LPWSTR, c.c_int)
window_title = api(user, "GetWindowTextW", c.c_int, w.HWND, w.LPWSTR, c.c_int)
window_pid = api(user, "GetWindowThreadProcessId", w.DWORD, w.HWND, c.POINTER(w.DWORD))
get_item = api(user, "GetDlgItem", w.HWND, w.HWND, c.c_int)
control_id = api(user, "GetDlgCtrlID", c.c_int, w.HWND)
parent_of = api(user, "GetParent", w.HWND, w.HWND)
visible = api(user, "IsWindowVisible", w.BOOL, w.HWND)
get_rect = api(user, "GetWindowRect", w.BOOL, w.HWND, c.POINTER(w.RECT))
send = api(user, "SendMessageTimeoutW", w.LPARAM, w.HWND, w.UINT, w.WPARAM, w.LPARAM, w.UINT, w.UINT, c.POINTER(c.c_size_t))
post = api(user, "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)


def deliver(hwnd, message, wparam=0, lparam=0):
    reply = c.c_size_t()
    assert send(hwnd, message, wparam, lparam, 2, 2500, c.byref(reply)), (hwnd, hex(message), c.get_last_error())
    return reply.value


def text(hwnd):
    length = deliver(hwnd, 0x000E)
    buffer = c.create_unicode_buffer(length + 1)
    deliver(hwnd, 0x000D, len(buffer), c.addressof(buffer))
    return buffer.value


def kind(hwnd):
    buffer = c.create_unicode_buffer(256)
    class_name(hwnd, buffer, len(buffer))
    return buffer.value


def windows(parent=None):
    found = []

    @callback_type
    def collect(hwnd, _):
        found.append(hwnd)
        return True

    if parent:
        enum_children(parent, collect, 0)
    else:
        enum_windows(collect, 0)
    return found


def owner(hwnd):
    pid = w.DWORD()
    window_pid(hwnd, c.byref(pid))
    return pid.value


def until(condition, description, seconds=12):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = condition()
        if result:
            return result
        time.sleep(0.05)
    raise AssertionError(description)


def app_window(pid, window_kind, title=None):
    def caption(hwnd):
        buffer = c.create_unicode_buffer(256)
        window_title(hwnd, buffer, len(buffer))
        return buffer.value

    return next((hwnd for hwnd in windows() if owner(hwnd) == pid and kind(hwnd) == window_kind
                 and (title is None or caption(hwnd) == title)), None)


def choose_file(pid, title, path):
    dialog = until(lambda: app_window(pid, "#32770", title), f"file dialog {title}")
    edit = until(lambda: next((hwnd for hwnd in windows(dialog) if kind(hwnd) == "Edit"
                               and kind(parent_of(hwnd)) == "ComboBox" and visible(hwnd)), None),
                 f"filename field {title}")
    target = c.create_unicode_buffer(str(path))
    deliver(edit, 0x00B1, 0, -1)
    deliver(edit, 0x00C2, 1, c.addressof(target))
    assert text(edit) == str(path)
    assert post(get_item(dialog, 1), 0x00F5, 0, 0)
    try:
        until(lambda: not app_window(pid, "#32770", title), f"file accepted by {title}")
    except AssertionError:
        for hwnd in windows():
            if owner(hwnd) == pid:
                print(kind(hwnd), text(hwnd))
                for child in windows(hwnd):
                    if kind(child) in {"Edit", "ComboBoxEx32", "ComboBox", "Button", "Static"}:
                        print(" ", visible(child), control_id(child), kind(child), repr(text(child)))
        raise


