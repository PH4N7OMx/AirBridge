use std::{ptr, sync::OnceLock};
use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
// MAKEINTRESOURCE(1): an integer resource identifier, never dereferenced as a pointer.
const ICON_RESOURCE: *const u16 = ptr::without_provenance(1);
pub fn handle() -> HICON {
    static ICON: OnceLock<usize> = OnceLock::new();
    *ICON.get_or_init(|| unsafe {
        let icon = LoadIconW(GetModuleHandleW(ptr::null()), ICON_RESOURCE);
        if icon.is_null() {
            LoadIconW(ptr::null_mut(), IDI_APPLICATION) as usize
        } else {
            icon as usize
        }
    }) as HICON
}
