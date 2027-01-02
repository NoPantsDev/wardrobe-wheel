//! The tab's texts, served through the game's own text lookup. Top, Bottoms, Shoes and the category title use stock
//! keys, so the game translates them itself. Where something else has already changed that lookup (another launcher or
//! mod), VISE's text overrides serve our words instead.

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

use crate::gameui;

const RVA_TEXT_LOOKUP: usize = 0x0375_D280;
const TEXT_LOOKUP_ENTRY: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x45, 0x31, 0xC9, 0x31, 0xF6];

// The wheel's tab bar (left -> right): WEAPONS | stock VEHICLE pill, shown as ITEMS | stock ITEMS pill, shown as CLOTHES.
const TAB_VEHICLE_LO: u32 = 0x155a_962c;
const TAB_VEHICLE_UP: u32 = 0x8f4c_1e6f;
const TAB_ITEMS_LO: u32 = 0xbdc3_1176;
const TAB_ITEMS_UP: u32 = 0xf522_df79;
/// The wheel's use prompt.
const TXT_PROMPT: u32 = 0xdd55_35f5;
// Keys of our own.
pub(crate) const TXT_BRA: u32 = 0xBEBE_1001;
pub(crate) const TXT_UNDERWEAR: u32 = 0xBEBE_1002;
pub(crate) const TXT_ACCESSORIES: u32 = 0xBEBE_1003;
pub(crate) const TXT_JACKETS: u32 = 0xBEBE_1004;
pub(crate) const TXT_RECORD: u32 = 0xBEBE_1005;

struct Strings {
    tab: &'static CStr,
    /// The game's word for its own tab, for the overrides only: they cannot ask the game for it.
    items: &'static CStr,
    bra: &'static CStr,
    underwear: &'static CStr,
    accessories: &'static CStr,
    jackets: &'static CStr,
    record: &'static CStr,
    take_off: &'static CStr,
    put_on: &'static CStr,
    update: &'static CStr,
}

static ENGLISH: Strings = Strings {
    tab: c"CLOTHES",
    items: c"ITEMS",
    bra: c"Bra / Pasties",
    underwear: c"Underwear",
    accessories: c"Accessories",
    jackets: c"Jackets",
    record: c"Update Current Outfit",
    take_off: c"Take Off",
    put_on: c"Put On",
    update: c"Update",
};

static GERMAN: Strings = Strings {
    tab: c"KLEIDUNG",
    items: c"GEGENSTÄNDE",
    bra: c"BH / Pasties",
    underwear: c"Unterwäsche",
    accessories: c"Accessoires",
    jackets: c"Jacken",
    record: c"Aktuelles Outfit aktualisieren",
    take_off: c"Ausziehen",
    put_on: c"Anziehen",
    update: c"Aktualisieren",
};

static STRINGS: OnceLock<&'static Strings> = OnceLock::new();
static ORIG: AtomicUsize = AtomicUsize::new(0);
static PROMPT: AtomicU8 = AtomicU8::new(Prompt::Stock as u8);
/// The text hook was refused: the words go through VISE's overrides.
static OVERRIDES: AtomicBool = AtomicBool::new(false);
/// Every override has been set once, which only VISE's tick may do.
static OVERRIDES_SET: AtomicBool = AtomicBool::new(false);

/// What the wheel's use prompt says.
#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum Prompt {
    Stock,
    TakeOff,
    PutOn,
    Update,
}

pub(crate) fn set_prompt(prompt: Prompt) {
    if PROMPT.swap(prompt as u8, Ordering::Relaxed) != prompt as u8 && OVERRIDES_SET.load(Ordering::Acquire) {
        override_prompt();
    }
}

fn override_prompt() {
    let Some(s) = STRINGS.get() else { return };
    match PROMPT.load(Ordering::Relaxed) {
        p if p == Prompt::TakeOff as u8 => _ = gameui::text_override(TXT_PROMPT, s.take_off),
        p if p == Prompt::PutOn as u8 => _ = gameui::text_override(TXT_PROMPT, s.put_on),
        p if p == Prompt::Update as u8 => _ = gameui::text_override(TXT_PROMPT, s.update),
        _ => gameui::text_clear(TXT_PROMPT),
    }
}

/// VISE's tick: sets the overrides once VISE takes them.
pub(crate) fn tick() {
    static TRIES: AtomicUsize = AtomicUsize::new(0);
    const MAX_TRIES: usize = 3600;
    if !OVERRIDES.load(Ordering::Relaxed)
        || OVERRIDES_SET.load(Ordering::Relaxed)
        || TRIES.load(Ordering::Relaxed) >= MAX_TRIES
    {
        return;
    }
    let Some(s) = STRINGS.get() else { return };
    for (hash, words) in [
        (TAB_ITEMS_LO, s.tab),
        (TAB_ITEMS_UP, s.tab),
        (TAB_VEHICLE_LO, s.items),
        (TAB_VEHICLE_UP, s.items),
        (TXT_BRA, s.bra),
        (TXT_UNDERWEAR, s.underwear),
        (TXT_ACCESSORIES, s.accessories),
        (TXT_JACKETS, s.jackets),
        (TXT_RECORD, s.record),
        (TXT_PROMPT, s.take_off),
    ] {
        let status = gameui::text_override(hash, words);
        if status != Some(crate::vise::OK) {
            if TRIES.fetch_add(1, Ordering::Relaxed) + 1 == MAX_TRIES {
                crate::game::log(format!("{} VISE does not take our labels (status {status:?})", crate::game::ms()));
            }
            return;
        }
    }
    OVERRIDES_SET.store(true, Ordering::Release);
    override_prompt();
    crate::game::log(format!("{} labels set through VISE's text overrides", crate::game::ms()));
}

/// Gives the game its own words back when the plugin stops.
pub(crate) fn clear_overrides() {
    if OVERRIDES.swap(false, Ordering::Relaxed) {
        OVERRIDES_SET.store(false, Ordering::Relaxed);
        for hash in [
            TAB_ITEMS_LO, TAB_ITEMS_UP, TAB_VEHICLE_LO, TAB_VEHICLE_UP, TXT_BRA, TXT_UNDERWEAR, TXT_ACCESSORIES,
            TXT_JACKETS, TXT_RECORD, TXT_PROMPT,
        ] {
            gameui::text_clear(hash);
        }
    }
}

/// `language = de | en | auto` from the ini text; auto (or anything else) follows Windows.
fn wants_german(ini: &str, windows_is_german: bool) -> bool {
    let value = ini.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case("language"));
    match value.map(|(_, v)| v.trim().to_ascii_lowercase()).as_deref() {
        Some("de") => true,
        Some("en") => false,
        _ => windows_is_german,
    }
}

unsafe extern "system" fn hook_text_lookup(ctx: *mut c_void, hash: u32, flag: u32) -> *const c_char {
    type Lookup = unsafe extern "system" fn(*mut c_void, u32, u32) -> *const c_char;
    // SAFETY: the trampoline the detour stored before this hook could run; same arguments.
    let stock = |hash| unsafe {
        let orig: Lookup = std::mem::transmute(ORIG.load(Ordering::Acquire));
        orig(ctx, hash, flag)
    };
    if !crate::active() {
        return stock(hash);
    }
    let Some(s) = STRINGS.get() else { return stock(hash) };
    let ours = match hash {
        TAB_ITEMS_LO | TAB_ITEMS_UP => s.tab,
        // The game's own word for ITEMS moves one pill to the left.
        TAB_VEHICLE_LO => return stock(TAB_ITEMS_LO),
        TAB_VEHICLE_UP => return stock(TAB_ITEMS_UP),
        TXT_BRA => s.bra,
        TXT_UNDERWEAR => s.underwear,
        TXT_ACCESSORIES => s.accessories,
        TXT_JACKETS => s.jackets,
        TXT_RECORD => s.record,
        TXT_PROMPT => match PROMPT.load(Ordering::Relaxed) {
            p if p == Prompt::TakeOff as u8 => s.take_off,
            p if p == Prompt::PutOn as u8 => s.put_on,
            p if p == Prompt::Update as u8 => s.update,
            _ => return stock(hash),
        },
        _ => return stock(hash),
    };
    ours.as_ptr()
}

pub(crate) fn install(host: crate::vise::Host) -> Result<(), String> {
    let ini = crate::game::root_dir()
        .and_then(|r| std::fs::read_to_string(r.join("plugins").join("wardrobe_wheel.ini")).ok())
        .unwrap_or_default();
    // SAFETY: no arguments, no preconditions. The low 10 bits are the primary language; 7 is German.
    let windows_is_german = unsafe { GetUserDefaultUILanguage() } & 0x3FF == 7;
    let _ = STRINGS.set(if wants_german(&ini, windows_is_german) { &GERMAN } else { &ENGLISH });
    let hooked = host.hook(RVA_TEXT_LOOKUP, TEXT_LOOKUP_ENTRY, hook_text_lookup as *const () as usize, &ORIG);
    if hooked.is_err() && gameui::has_text_override() {
        OVERRIDES.store(true, Ordering::Relaxed);
        host.log(
            crate::vise::LOG_INFO,
            "wardrobe_wheel: something else already changed the text lookup, so the labels go through VISE's text overrides",
        );
        return Ok(());
    }
    hooked
}

#[cfg(test)]
mod tests {
    use super::wants_german;

    #[test]
    fn ini_language_overrides_windows_and_auto_follows_it() {
        assert!(wants_german("; note\r\nLanguage = DE\r\n", false));
        assert!(!wants_german("language=en", true));
        assert!(wants_german("language = auto", true));
        assert!(!wants_german("", false));
    }
}
