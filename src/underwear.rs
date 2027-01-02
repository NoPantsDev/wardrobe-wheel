//! Makes the plain underwear the game puts under skirts an item of its own, hers to wear and listed with Lucia's other
//! underwear. The game has the clothes, but no item for them. Outfits save the clothes, so they keep it without the mod.

use std::sync::Mutex;

use crate::game::{base, read};
use crate::vise::Host;

const UNDERWEAR: u64 = 0x4110_2f7b;
/// Copied for the item's record and icon; in Lucia's wardrobe list and in no shop's.
const LIKE: u64 = 0xe709_7c92;
/// The slot and variant of the underwear she owns.
const SLOT: u64 = 0x75eb_6957;
const VARIANT: u64 = 0x44e2_1c90;
/// The game's clothes lists: another pointer when it loads them anew.
const LISTS: usize = 0x0abb_8e50;
const LUCIA: u32 = 0xd058_819f;

/// VISE::_ITEM_INFO_ADD(item, item to copy), 1 = there
const INFO_ADD: u64 = 0x5649_5345_4949_4144;
/// VISE::_ITEM_OWN_KIT(item): its own looks, not the copied item's
const OWN_KIT: u64 = 0x5649_5345_494b_4954;
/// VISE::_ITEM_SET_NAME(item, words)
const SET_NAME: u64 = 0x5649_5345_494e_414d;
/// VISE::_ITEM_SET_ADD_LIKE(item, neighbour): every list with the neighbour
const LIST_LIKE: u64 = 0x5649_5345_5341_444c;
/// VISE::_WARDROBE_GRANT_V(item, slot, 1, variant): does nothing if she owns it
const GRANT: u64 = 0x5649_5345_5747_5256;

struct State {
    wait: f64,
    tries: u8,
    lists: usize,
    /// How long Lucia has been played; her clothes are the save's well after a load.
    as_lucia: f64,
    granted: bool,
}
static STATE: Mutex<State> = Mutex::new(State { wait: 0.0, tries: 0, lists: 0, as_lucia: 0.0, granted: false });

/// VISE's script tick.
pub(crate) fn tick(host: Host, dt: f64) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.wait -= dt;
    s.as_lucia += dt;
    if s.wait > 0.0 {
        return;
    }
    s.wait = 2.0;
    let call = |hash: u64, args: &[u64]| host.native(hash, args).map_or(-1, |r| r[0] as i32);
    let lists = read::<usize>(base() + LISTS).unwrap_or(0);
    if lists != 0 && lists != s.lists && s.tries < 30 {
        s.tries += 1;
        if call(INFO_ADD, &[UNDERWEAR, LIKE]) == 1 {
            call(OWN_KIT, &[UNDERWEAR]);
            call(SET_NAME, &[UNDERWEAR, c"Basic Underwear".as_ptr() as u64]);
            if call(LIST_LIKE, &[UNDERWEAR, LIKE]) >= 0 {
                (s.lists, s.tries) = (lists, 0);
            }
        }
    }
    if crate::wheel::player_ped().and_then(crate::wheel::lucia_or_jason) != Some(LUCIA) {
        (s.as_lucia, s.granted) = (0.0, false);
    } else if s.lists != 0 && !s.granted && s.as_lucia >= 20.0 {
        s.granted = true;
        call(GRANT, &[UNDERWEAR, SLOT, 1, VARIANT]);
    }
}
