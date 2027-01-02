//! `wardrobe_wheel.asi`: a VISE plugin that adds a CLOTHES tab to the loadout wheel, and nothing else.
//!
//! Extracted from bbc-mods (fxceless and contributors, GPL-3.0-or-later).

mod bare;
mod clothing;
mod game;
mod gameui;
mod icons;
mod looks;
mod probes;
mod record;
mod text;
mod underwear;
pub mod vise;
mod wheel;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;

use vise::{Host, HostApi, PluginInfo, Status, Str};

/// Set while every hook is placed and the plugin runs; otherwise the hooks only pass through.
static ACTIVE: AtomicBool = AtomicBool::new(false);
static HOST: OnceLock<Host> = OnceLock::new();

fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// VISE's functions, until the plugin has shut down.
fn host() -> Option<Host> {
    HOST.get().copied().filter(|_| active())
}

fn install(host: Host) -> Result<(), String> {
    for other in [c"bbc_mods.dll", c"clothes_tab.asi", c"clothes_tab.dll"] {
        // SAFETY: a NUL-terminated module name.
        if !unsafe { GetModuleHandleA(other.as_ptr().cast()) }.is_null() {
            return Err(format!("{} is loaded and brings its own CLOTHES tab", other.to_string_lossy()));
        }
    }
    game::set(host.image_base()?);
    wheel::check_build(game::base())?;
    host.on_tick(looks::tick)?;
    text::install(host)?;
    wheel::install(host)?;
    probes::install(host)?;
    bare::install(host)
}

/// # Safety
/// Called by VISE with its host table and an info struct to fill.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_init(api: *const HostApi, info: *mut PluginInfo) -> Status {
    // SAFETY: the caller's contract.
    let (Some(host), Some(info)) = (unsafe { (Host::new(api), info.as_mut()) }) else {
        return vise::ERR_ABI_MISMATCH;
    };
    *info = PluginInfo {
        size: size_of::<PluginInfo>() as u32,
        abi_major: 1,
        abi_minor: 6,
        name: Str::new("wardrobe_wheel"),
        version: Str::new(env!("CARGO_PKG_VERSION")),
        author: Str::new("NoPantsDev, based on bbc-mods by fxceless"),
    };
    match install(host) {
        Ok(()) => {
            game::start_log();
            icons::start();
            let _ = HOST.set(host);
            ACTIVE.store(true, Ordering::Release);
            host.log(vise::LOG_INFO, "wardrobe_wheel: ready (WEAPONS | ITEMS | CLOTHES)");
            game::log(format!("wardrobe_wheel {} ready", env!("CARGO_PKG_VERSION")));
            vise::OK
        }
        Err(e) => {
            host.log(vise::LOG_WARN, &format!("wardrobe_wheel: OFF: {e}"));
            vise::ERR_NOT_SUPPORTED
        }
    }
}

/// VISE has already taken the hooks out; one it could not remove only passes through.
#[unsafe(no_mangle)]
pub extern "C" fn vise_plugin_shutdown(_api: *const HostApi) {
    ACTIVE.store(false, Ordering::Release);
    text::clear_overrides();
}
