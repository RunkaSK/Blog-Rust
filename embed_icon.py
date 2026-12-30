"""Install the bundled multi-resolution icon in a compiled Windows executable."""

import ctypes as ct
from ctypes import wintypes as win
from pathlib import Path
import struct
import sys


def embed(executable, icon):
    kernel = ct.WinDLL("kernel32", use_last_error=True)
    begin = kernel.BeginUpdateResourceW
    begin.argtypes = [win.LPCWSTR, win.BOOL]
    begin.restype = win.HANDLE
    update = kernel.UpdateResourceW
    update.argtypes = [win.HANDLE, ct.c_void_p, ct.c_void_p, win.WORD, ct.c_void_p, win.DWORD]
    update.restype = win.BOOL
    end = kernel.EndUpdateResourceW
    end.argtypes = [win.HANDLE, win.BOOL]
    end.restype = win.BOOL

    data = icon.read_bytes()
    reserved, kind, count = struct.unpack_from("<HHH", data)
    if (reserved, kind) != (0, 1) or not count:
        raise ValueError("Invalid ICO header")
    handle = begin(str(executable.resolve()), False)
    if not handle:
        raise ct.WinError(ct.get_last_error())

    def add(kind, name, contents):
        buffer = ct.create_string_buffer(contents)
        if not update(handle, kind, name, 0, buffer, len(contents)):
            raise ct.WinError(ct.get_last_error())

    group = bytearray(data[:6])
    try:
        for index in range(count):
            start = 6 + index * 16
            length, offset = struct.unpack_from("<II", data, start + 8)
            image = data[offset:offset + length]
            if len(image) != length:
                raise ValueError("Truncated ICO image")
            resource_id = index + 1
            add(3, resource_id, image)
            group.extend(data[start:start + 12])
            group.extend(struct.pack("<H", resource_id))
        add(14, 101, bytes(group))
    except BaseException:
        end(handle, True)
        raise
    if not end(handle, False):
        raise ct.WinError(ct.get_last_error())


if __name__ == "__main__":
    embed(Path(sys.argv[1]), Path(__file__).with_name("blog-rust.ico"))
