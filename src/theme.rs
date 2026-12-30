use super::*;

#[repr(C)]
#[derive(Default)]
struct ComboInfo {
    size: u32,
    item: Rect,
    button: Rect,
    state: u32,
    combo: Handle,
    edit: Handle,
    list: Handle,
}

type SetTheme = unsafe extern "system" fn(Handle, *const u16, *const u16) -> i32;

#[link(name = "user32")]
extern "system" {
    fn EnumChildWindows(
        parent: Handle,
        callback: unsafe extern "system" fn(Handle, isize) -> i32,
        data: isize,
    ) -> i32;
    fn GetComboBoxInfo(window: Handle, info: *mut ComboInfo) -> i32;
    fn GetClassNameW(window: Handle, name: *mut u16, size: i32) -> i32;
}

pub(super) unsafe fn apply(window: Handle, dark: bool) {
    let module = LoadLibraryExW(wide("uxtheme.dll").as_ptr(), 0, 0x0800);
    if module == 0 {
        return;
    }
    let address = GetProcAddress(module, b"SetWindowTheme\0".as_ptr());
    if !address.is_null() {
        let set: SetTheme = std::mem::transmute(address);
        apply_native(window, dark, set);
    }
    FreeLibrary(module);
}

unsafe fn apply_native(window: Handle, dark: bool, set: SetTheme) {
    let name = wide(if dark {
        "DarkMode_Explorer"
    } else {
        "Explorer"
    });
    set(window, name.as_ptr(), null());
    InvalidateRect(window, null(), 0);
    // The dropdown is a separate popup, outside EnumChildWindows.
    let mut class = [0u16; 32];
    let len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
    if !String::from_utf16_lossy(&class[..len as usize]).eq_ignore_ascii_case("ComboBox") {
        return;
    }
    let mut combo = ComboInfo {
        size: size_of::<ComboInfo>() as u32,
        ..Default::default()
    };
    if GetComboBoxInfo(window, &mut combo) != 0 && combo.list != 0 {
        set(combo.list, name.as_ptr(), null());
        InvalidateRect(combo.list, null(), 1);
    }
}

pub(super) unsafe fn apply_children(parent: Handle, dark: bool) {
    unsafe extern "system" fn visit(window: Handle, dark: isize) -> i32 {
        apply(window, dark != 0);
        1
    }
    EnumChildWindows(parent, visit, dark as isize);
}
