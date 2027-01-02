//! Lets Lucia and Jason be bare. Whenever the game builds an outfit (a save is loaded, a saved outfit is shown or put on
//! in the wardrobe) one routine adds default bottoms and a default top if there are none. It has a switch to leave out
//! either; both are set here for the two of them, nobody else. A third switch leaves out the underwear it adds under some
//! skirts: set when the player has stored that skirt without any.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::clothing;
use crate::game::{base, read};
use crate::record::{SAVED, WORN_NOW};
use crate::wheel::{self, UNDERWEAR};

const FILL_IN: usize = 0x0277_2770;
#[rustfmt::skip]
const FILL_IN_ENTRY: &[u8] = &[
    0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xA8, 0, 0, 0,
];
const NO_BOTTOMS: u32 = 2;
const NO_TOP: u32 = 4;
const NO_UNDERWEAR: u32 = 8;
/// The garment class of fishnet tights. The game counts the rest of the wheel's Underwear as underwear, but not these.
const TIGHTS: u32 = 0x9356_af00;

// The game's outfit collections, 0x80 bytes each, and the characters with their outfit slots (slot, collection).
const COLLECTIONS: usize = 0x078A_34D0;
const CHARACTERS: usize = 0x078A_BA10;
const CHARACTER: usize = 0x948;

/// (outfit collection, ped, item put on, default bottoms, default top, switches) -> the outfit is complete
type FillIn = unsafe extern "win64" fn(u32, usize, usize, usize, usize, u32) -> u8;

static ORIG: AtomicUsize = AtomicUsize::new(0);

fn pieces(collection: u32) -> Vec<u32> {
    let index = (collection & 0xFFFF) as usize;
    let at = base() + COLLECTIONS + 8 + index * 0x80;
    if read::<u32>(base() + COLLECTIONS + 4).is_none_or(|count| index >= count as usize)
        || read::<u16>(at + 0x78) != Some((collection >> 16) as u16)
    {
        return Vec::new();
    }
    let (count, list) = (read::<u32>(at + 0x4C).unwrap_or(0).min(400), read::<usize>(at + 0x50).unwrap_or(0));
    (0..count as usize).filter_map(|i| read(list + i * 8)).collect()
}

/// What the character wears now and the saved outfits, as the game has them stored.
fn stored(character: u32) -> Vec<(u32, Vec<u32>)> {
    let list = read::<usize>(base() + CHARACTERS).unwrap_or(0);
    let count = read::<u16>(base() + CHARACTERS + 8).unwrap_or(0).min(16) as usize;
    let Some(at) = (0..count).map(|i| list + i * CHARACTER).find(|&at| read(at) == Some(character)) else { return Vec::new() };
    let (slots, count) = (read::<usize>(at + 0x10).unwrap_or(0), read::<u16>(at + 0x18).unwrap_or(0).min(64) as usize);
    (0..count)
        .filter_map(|i| read::<[u32; 2]>(slots + i * 0x10))
        .filter(|[slot, _]| *slot == WORN_NOW || SAVED.contains(slot))
        .map(|[slot, collection]| (slot, pieces(collection)))
        .collect()
}

/// The skirt in this outfit is worn now, or is in this very outfit as it was saved, without underwear. A skirt picked
/// anew is in neither and gets its underwear.
fn stored_without_underwear(character: u32, outfit: u32, item: usize) -> bool {
    let layer = |piece: &u32| clothing::slot_of(*piece).and_then(wheel::item_of);
    let mut outfit = pieces(outfit);
    outfit.extend(read::<u32>(item));
    let below: Vec<u32> = outfit.iter().copied().filter(|&i| clothing::slot_of(i).is_some_and(wheel::covers_below)).collect();
    !below.is_empty()
        && stored(character).iter().any(|(slot, look)| {
            below.iter().all(|piece| look.contains(piece))
                && !look.iter().any(|piece| layer(piece) == Some(UNDERWEAR) && clothing::garment_of(*piece) != Some(TIGHTS))
                && (*slot == WORN_NOW || look.iter().all(|piece| layer(piece).is_none() || outfit.contains(piece)))
        })
}

unsafe extern "win64" fn fill_in(outfit: u32, ped: usize, item: usize, bottoms: usize, top: usize, switches: u32) -> u8 {
    // SAFETY: the trampoline the detour stored before this hook could run.
    let orig: FillIn = unsafe { std::mem::transmute(ORIG.load(Ordering::Acquire)) };
    let Some(character) = Some(ped).filter(|_| crate::active()).and_then(wheel::lucia_or_jason) else {
        // SAFETY: the game's own arguments, here and below.
        return unsafe { orig(outfit, ped, item, bottoms, top, switches) };
    };
    let underwear = if stored_without_underwear(character, outfit, item) { NO_UNDERWEAR } else { 0 };
    unsafe { orig(outfit, ped, item, bottoms, top, switches | NO_BOTTOMS | NO_TOP | underwear) };
    // A bare outfit is as complete as it gets; only one that does not exist fails.
    (outfit as u16 != u16::MAX) as u8
}

pub(crate) fn install(host: crate::vise::Host) -> Result<(), String> {
    host.hook(FILL_IN, FILL_IN_ENTRY, fill_in as *const () as usize, &ORIG)
}
