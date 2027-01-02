//! Tells the game what the character is really wearing, so the wardrobe can save a look made with the wheel.
//!
//! Taking a piece off here changes the character, not the outfit the game has on record. This copies the one into the
//! other with the game's own steps: its outfit script (17ca1d94) copies the worn clothes into the "worn now" slot
//! (f_10d41e), and makes that slot the active one when the saved outfit being worn is deleted (f_2a54c3).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::game::{log, ms};
use crate::vise::Host;

/// The character's outfit slot for what is worn now.
pub(crate) const WORN_NOW: u32 = 0x9D26_590D;
/// The ten slots of the wardrobe's Saved Outfits: may be active, are never written.
pub(crate) const SAVED: [u32; 10] = [
    0x8802_74E1, 0x9C0B_9D3B, 0x9DC7_A0B3, 0xB8A0_5664, 0xCA63_79EA, 0xE251_A9C6, 0xFD37_5F91, 0xFEFD_631D, 0x563E_915A,
    0x6D89_BEDC,
];

const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
/// PERSCHAR::_GET_PERSCHAR_INDEX_FROM_PED_INDEX(ped) -> character
const CHARACTER_OF_PED: u64 = 0xC2AF_EF69_CD5E_1C47;
/// PERSCHAR::_IS_PERSISTENT_CHARACTER_VALID(character)
const IS_CHARACTER_VALID: u64 = 0x6ECC_AA0C_7FF2_0C03;
/// PERSCHAR::_GET_PERSCHAR_INFO_HASH(character)
const CHARACTER_HASH: u64 = 0xE14D_40F7_F7B2_B95D;
/// PERSCHAR::_GET_ACTIVE_PERSCHAR_OUTFIT_HASH(hash, which)
const GET_ACTIVE: u64 = 0x191B_F9A5_3177_25A0;
/// PERSCHAR::_SET_ACTIVE_PERSCHAR_OUTFIT_HASH(hash, slot, which)
const SET_ACTIVE: u64 = 0xD6F4_C201_E1AF_E58E;
/// MISC::_REQUEST_OUTFIT_COLLECTION() -> collection
const NEW_COLLECTION: u64 = 0xF3C8_7E2F_9F2F_F6B1;
/// MISC::_RELEASE_OUTFIT_COLLECTION(collection)
const FREE_COLLECTION: u64 = 0x8D7F_C247_5110_7432;
/// MISC::_COPY_PED_BASE_OUTFIT_TO_COLLECTION(ped, collection)
const COPY_WORN: u64 = 0x0190_5CE1_0F8F_2159;
/// MISC::_COPY_OUTFIT_COLLECTION_TO_PERSCHAR_OUTFIT(hash, collection, slot)
const STORE: u64 = 0xFE3B_247C_095D_E5E5;

static WANTED: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);

/// Updates the record on VISE's next tick, where natives may be called.
pub(crate) fn ask() {
    WANTED.store(true, Relaxed);
}

/// The record was updated and nothing was changed on the wheel since.
pub(crate) fn done() -> bool {
    DONE.load(Relaxed)
}

pub(crate) fn outdated() {
    DONE.store(false, Relaxed);
}

/// True when the record was just updated.
pub(crate) fn tick(host: Host) -> bool {
    if !WANTED.swap(false, Relaxed) {
        return false;
    }
    let result = update(host);
    log(format!("{} UNDRESS the game's record of the worn outfit: {result:?}", ms()));
    DONE.store(result.is_ok(), Relaxed);
    result.is_ok()
}

fn update(host: Host) -> Result<(), String> {
    let call = |hash: u64, args: &[u64]| host.native(hash, args).map_err(|s| format!("native {hash:016x}: status {s}"));
    let ped = call(PLAYER_PED_ID, &[])?;
    let character = call(CHARACTER_OF_PED, &ped)?;
    if call(IS_CHARACTER_VALID, &character)?[0] as u8 == 0 {
        return Err("not a story character".into());
    }
    let who = u64::from(call(CHARACTER_HASH, &character)?[0] as u32);
    for which in [0, 1] {
        let slot = call(GET_ACTIVE, &[who, which])?[0] as u32;
        if slot != WORN_NOW && !SAVED.contains(&slot) {
            return Err(format!("a mission or special outfit is on ({slot:08x})"));
        }
    }
    let collection = u64::from(call(NEW_COLLECTION, &[])?[0] as u32);
    if collection as u32 == u32::MAX {
        return Err("no free collection".into());
    }
    let yes = |hash: u64, args: &[u64]| call(hash, args).map(|r| r[0] as u8 != 0);
    let stored = yes(COPY_WORN, &[ped[0], ped[1], collection])
        .and_then(|copied| Ok(copied && yes(STORE, &[who, collection, u64::from(WORN_NOW)])?));
    let freed = call(FREE_COLLECTION, &[collection]);
    if !stored? {
        return Err("the game refused the copy".into());
    }
    freed?;
    for which in [1, 0] {
        call(SET_ACTIVE, &[who, u64::from(WORN_NOW), which])?;
    }
    Ok(())
}
