use crate::document;
use crate::wide;
use crate::win32::*;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;

pub const FAMILIES: [&str; 5] = ["Consolas", "Segoe UI", "Courier New", "Arial", "Georgia"];
pub const SIZES: [i32; 9] = [9, 10, 11, 12, 14, 16, 18, 20, 24];

pub unsafe fn set_title_theme(window: Handle, dark: bool) {
    let module = LoadLibraryExW(wide("dwmapi.dll").as_ptr(), 0, 0x0800);
    if module == 0 {
        return;
    }
    let address = GetProcAddress(module, b"DwmSetWindowAttribute\0".as_ptr());
    if !address.is_null() {
        let set: unsafe extern "system" fn(Handle, u32, *const c_void, u32) -> i32 =
            std::mem::transmute(address);
        let mode = i32::from(dark);
        let value = (&mode as *const i32).cast();
        if set(window, 20, value, 4) != 0 {
            set(window, 19, value, 4);
        }
    }
    FreeLibrary(module);
}

#[derive(Clone, Copy)]
pub struct Appearance {
    pub dark: bool,
    pub wrap: bool,
    pub family: usize,
    pub size: usize,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            dark: false,
            wrap: true,
            family: 0,
            size: 4,
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(path).join("Blog-Rust"))
}

impl Appearance {
    pub fn load() -> Self {
        let mut appearance = Self::default();
        let Some(text) =
            data_dir().and_then(|path| fs::read_to_string(path.join("apariencia.txt")).ok())
        else {
            return appearance;
        };
        let mut values = text.lines();
        appearance.dark = values.next() == Some("oscuro");
        if let Some(family) = values
            .next()
            .and_then(|value| FAMILIES.iter().position(|name| *name == value))
        {
            appearance.family = family;
        }
        if let Some(size) = values
            .next()
            .and_then(|value| value.parse::<i32>().ok())
            .and_then(|value| SIZES.iter().position(|size| *size == value))
        {
            appearance.size = size;
        }
        appearance.wrap = values.next() != Some("sin-ajuste");
        appearance
    }

    pub fn save(self) {
        if let Some(dir) = data_dir() {
            let theme = if self.dark { "oscuro" } else { "claro" };
            let wrap = if self.wrap { "ajuste" } else { "sin-ajuste" };
            let text = format!(
                "{theme}\n{}\n{}\n{wrap}\n",
                FAMILIES[self.family], SIZES[self.size]
            );
            let _ = fs::create_dir_all(&dir)
                .and_then(|()| document::write(&dir.join("apariencia.txt"), text.as_bytes()));
        }
    }
}

pub struct Palette {
    pub surface: u32,
    pub edit: u32,
    pub title: u32,
    pub muted: u32,
    pub hover: u32,
    pub pressed: u32,
    pub border: u32,
    pub ink: u32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            surface: 0x2C2C2C,
            edit: 0x272727,
            title: 0x202020,
            muted: 0xD0D0D0,
            hover: 0x3A3A3A,
            pressed: 0x484848,
            border: 0x454545,
            ink: 0xF2F2F2,
        }
    } else {
        Palette {
            surface: 0xF3F3F3,
            edit: 0xFFFFFF,
            title: 0xEDEDED,
            muted: 0x444444,
            hover: 0xE5E5E5,
            pressed: 0xD7D7D7,
            border: 0xB0B0B0,
            ink: 0x191919,
        }
    }
}
