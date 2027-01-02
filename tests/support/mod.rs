//! A stand-in for VISE's host table: hooks through a plain detour, ticks and natives recorded for the test.

mod detour;

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress, LoadLibraryW};

use wardrobe_wheel::vise::{self, Handle, HookDesc, HostApi, ImageInfo, NativeCall, PluginInfo, Status, Str, TickFn};

/// Set for the run where VISE refuses the text hook, as when another launcher has changed that function.
pub const TEXT_REFUSED: &str = "WARDROBE_WHEEL_TEXT_REFUSED";

static BASE: AtomicUsize = AtomicUsize::new(0);
static TICK: Mutex<Option<TickFn>> = Mutex::new(None);
/// The outfit slot the game says is active.
pub static ACTIVE_OUTFIT: AtomicU32 = AtomicU32::new(0xB8A0_5664);
pub static NATIVES: Mutex<Vec<(u64, Vec<u64>)>> = Mutex::new(Vec::new());

unsafe extern "C" fn log(_: *mut c_void, _level: i32, text: Str) {
    let bytes = unsafe { std::slice::from_raw_parts(text.data, text.len) };
    println!("[vise] {}", String::from_utf8_lossy(bytes));
}
unsafe extern "C" fn register_tick(_: *mut c_void, f: TickFn, _: *mut c_void, _: *mut Handle) -> Status {
    *TICK.lock().unwrap() = Some(f);
    vise::OK
}
unsafe extern "C" fn target_image(_: *mut c_void, out: *mut ImageInfo) -> Status {
    unsafe { (*out).base_address = BASE.load(SeqCst) as u64 };
    vise::OK
}
unsafe extern "C" fn invoke_native(_: *mut c_void, hash: u64, call: *mut NativeCall) -> Status {
    let call = unsafe { &mut *call };
    NATIVES.lock().unwrap().push((hash, call.args[..call.arg_count as usize].to_vec()));
    call.returns = [0xAA, 0xBB, 0, 0];
    if hash == 0x191B_F9A5_3177_25A0 {
        call.returns[0] = ACTIVE_OUTFIT.load(SeqCst) as u64;
    }
    if hash == 0x5649_5345_4949_4144 {
        call.returns[0] = 1; // VISE::_ITEM_INFO_ADD
    }
    vise::OK
}
unsafe extern "C" fn register_hook(_: *mut c_void, desc: *const HookDesc, _: *mut Handle) -> Status {
    let d = unsafe { &*desc };
    if d.target_rva == 0x0375_D280 && std::env::var_os(TEXT_REFUSED).is_some() {
        return 6;
    }
    // VISE looks past a runner's 5-byte jump only if there are expected bytes after it.
    if d.expected_len <= 5 {
        println!("+{:#x}: {} expected bytes, nothing left to check after a jump", d.target_rva, d.expected_len);
        return vise::ERR_NOT_SUPPORTED;
    }
    let expected = unsafe { std::slice::from_raw_parts(d.expected, d.expected_len as usize) };
    let original = unsafe { AtomicUsize::from_ptr(d.original.cast()) };
    let target = BASE.load(SeqCst) + d.target_rva as usize;
    match unsafe { detour::detour(target, expected, &[], d.detour as usize, original) } {
        Ok(()) => vise::OK,
        Err(e) => {
            println!("{e}");
            vise::ERR_NOT_SUPPORTED
        }
    }
}

/// A function of the stand-in `vise_core.dll`, if this run has loaded it.
fn core(name: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe {
        let core = GetModuleHandleA(c"vise_core.dll".as_ptr().cast());
        if core.is_null() { None } else { GetProcAddress(core, name.as_ptr().cast()) }
    }
}
#[allow(dead_code)]
fn on_tick(on: bool) {
    if let Some(f) = core(c"test_on_tick") {
        unsafe { std::mem::transmute::<_, extern "C" fn(bool)>(f)(on) };
    }
}
/// The words VISE serves for `hash` instead of the game's.
#[allow(dead_code)]
pub fn override_of(hash: u32) -> Option<String> {
    let f = core(c"test_text")?;
    let words = unsafe { std::mem::transmute::<_, extern "C" fn(u32) -> *const std::ffi::c_char>(f)(hash) };
    (!words.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(words) }.to_str().unwrap().to_owned())
}
#[allow(dead_code)]
pub fn load_stand_in_core() {
    let exe = std::env::current_exe().unwrap();
    let dll = exe.ancestors().map(|d| d.join("examples").join("vise_core.dll")).find(|p| p.exists()).expect("vise_core.dll");
    let wide: Vec<u16> = dll.to_str().unwrap().encode_utf16().chain([0]).collect();
    assert!(!unsafe { LoadLibraryW(wide.as_ptr()) }.is_null());
}

#[allow(dead_code)] // real_exe never runs the game
pub fn tick() {
    let f = *TICK.lock().unwrap();
    on_tick(true);
    unsafe { f.expect("no tick registered")(std::ptr::null_mut(), 0.016) };
    on_tick(false);
}

pub fn load_plugin(base: usize) -> Status {
    BASE.store(base, SeqCst);
    let unused = std::ptr::null();
    let host = Box::leak(Box::new(HostApi {
        size: size_of::<HostApi>() as u32,
        abi_major: 1,
        abi_minor: 11,
        ctx: std::ptr::null_mut(),
        log,
        register_tick,
        unregister_tick_to_unregister_ui: [unused; 4],
        invoke_native,
        invoke_interface_to_is_menu_open: [unused; 3],
        target_image,
        subscribe_event_to_return_to_pause_entry: [unused; 14],
        register_hook,
        unregister_hook: unused,
    }));
    let mut info = std::mem::MaybeUninit::<PluginInfo>::zeroed();
    unsafe { wardrobe_wheel::vise_plugin_init(host, info.as_mut_ptr()) }
}
