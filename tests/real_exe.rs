//! Places every hook in the real game image, mapped but never run. Needs `WARDROBE_WHEEL_GAME_EXE`.

mod support;

use std::os::windows::ffi::OsStrExt;

use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};

#[test]
#[ignore = "needs WARDROBE_WHEEL_GAME_EXE=<path to game_scarlett_master.exe>"]
fn every_hook_is_placed_in_the_real_game_image() {
    let exe = std::env::var_os("WARDROBE_WHEEL_GAME_EXE").expect("WARDROBE_WHEEL_GAME_EXE");
    let wide: Vec<u16> = exe.encode_wide().chain([0]).collect();
    let base = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES) } as usize;
    assert_ne!(base, 0, "{}", std::io::Error::last_os_error());
    let byte = |rva: usize| unsafe { *((base + rva) as *const u8) };

    assert_eq!(support::load_plugin(base), 0);

    // text lookup, UI event, UI reply, natives lock, pad button, push event, default clothes
    for rva in [0x0375_D280, 0x056B_6B10, 0x0230_C540, 0x4B40, 0x0439_EEB0, 0x01B9_6760, 0x0277_2770] {
        assert_eq!(byte(rva), 0xE9, "no hook at +{rva:#x}");
    }
}
