//! Has the game stream Lucia's own look, whose files define her nude pieces, when her current look lacks them.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::game::{base, log, ms, read};

// The game's model map (key -> number).
const MAP_COUNT: usize = 0x076d_5cd4;
const MAP_BUCKETS: usize = 0x076d_5cd8;
const BUCKET: usize = 0x58;
const NO_MODEL: u32 = 0x3f_ffff;
const LUCIA_KEY: u64 = 0x6b13_b6b4_3f95_9856;
/// Fills a model's default look, whose first word is the outfit's id.
const DEFAULT_LOOK: usize = 0x05b5_6080;

/// VISE::_REQUEST_MODEL_OUTFIT(model, outfit) -> request; all zero when refused.
const REQUEST_MODEL_OUTFIT: u64 = 0x5649_5345_4D4F_5231;
/// MISC::_RELEASE_OUTFIT_REQUEST(request)
const RELEASE_OUTFIT_REQUEST: u64 = 0x73D9_CF64_D856_1193;

static WANTED: AtomicBool = AtomicBool::new(false);
/// The live request: the game keeps the look's files in memory for as long as it is held.
static HELD: Mutex<Option<[u64; 2]>> = Mutex::new(None);

/// Asks for the files on the next tick, unless they are held and `missing` is false.
pub(crate) fn load_lucias_files(missing: bool) {
    if missing || HELD.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        WANTED.store(true, Relaxed);
    }
}

/// Lucia's model number, the way the game's own lookup goes through its map.
fn lucias_model() -> Option<u32> {
    let buckets = u64::from(read::<u32>(base() + MAP_COUNT)?);
    if buckets == 0 {
        return None;
    }
    let bucket = base() + MAP_BUCKETS + (LUCIA_KEY % buckets) as usize * BUCKET;
    let entries = (read::<u32>(bucket + 4)? as usize).min(1 << 20);
    let (keys, numbers) = (read::<usize>(bucket + 8)?, read::<usize>(bucket + 0x18)?);
    let i = (0..entries).find(|&i| read::<u64>(keys + i * 8) == Some(LUCIA_KEY))?;
    Some(read::<u32>(numbers + i * 4)? & NO_MODEL).filter(|&n| n != NO_MODEL)
}

fn default_outfit() -> Option<u32> {
    let number = lucias_model()?;
    let mut look = [0u32; 4];
    // SAFETY: the game's routine that fills a model's default look, into 16 bytes of ours.
    unsafe {
        let default_look: unsafe extern "win64" fn(*mut u32, u32, u32) = std::mem::transmute(base() + DEFAULT_LOOK);
        default_look(look.as_mut_ptr(), number, 0);
    }
    Some(look[0]).filter(|&outfit| outfit != 0)
}

/// VISE's script tick: natives may be called here.
pub(crate) unsafe extern "C" fn tick(_user: *mut c_void, dt: f64) {
    if crate::active() {
        crate::text::tick();
    }
    if let Some(host) = crate::host() {
        crate::underwear::tick(host, dt);
    }
    crate::icons::tick();
    if crate::host().is_some_and(crate::record::tick) {
        crate::wheel::redraw_soon();
    }
    if !WANTED.swap(false, Relaxed) {
        return;
    }
    let (Some(host), Some(outfit)) = (crate::host(), default_outfit()) else {
        log(format!("{} Lucia's own look is not known to the game yet", ms()));
        return;
    };
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = held.take() {
        let _ = host.native(RELEASE_OUTFIT_REQUEST, &old);
    }
    let answer = host.native(REQUEST_MODEL_OUTFIT, &[LUCIA_KEY, u64::from(outfit)]);
    log(format!("{} Lucia's own look {outfit:08x} asked for: {answer:x?}", ms()));
    *held = answer.ok().filter(|request| *request != [0; 2]);
}
