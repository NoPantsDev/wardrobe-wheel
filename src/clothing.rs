//! What a ped wears, and changing it through the game's own clothing requests.
//! From bbc-mods `mods/undress-wardrobe/src/wardrobe.rs` (fxceless, GPL-3.0-or-later).

use crate::game::{base, read};

const RVA_COMP_MUL: usize = 0x0ABB_EECC;
const RVA_COMP_TABLE: usize = 0x0ABB_EED8;
const RVA_COMP_POOL: usize = 0x0ABB_EEE8;
const RVA_ITEM_DEF: usize = 0x0006_5FB0;
const RVA_GET_PED_COMP: usize = 0x00FE_83B0;
const RVA_GET_PED_FLAGS: usize = 0x04EF_6280;
const RVA_GET_REQ_INFO: usize = 0x04E5_9150;
const RVA_REQ_ALLOC: usize = 0x01AD_8D40;
const RVA_REQ_INIT: usize = 0x01AA_B2B0;
const RVA_REQ_ATTACH: usize = 0x01AD_8A60;
const RVA_REQ_REMOVE: usize = 0x0277_7040;
const RVA_REQ_ADD: usize = 0x01D8_E120;
const RVA_REQ_SUBMIT: usize = 0x0279_93D0;
const RVA_PED_POOL: usize = 0x0ABB_6918;
const RVA_CB1_INVOKE: usize = 0x0279_9230;
const RVA_CB1_COPY: usize = 0x0236_C450;
const RVA_CB2_INVOKE: usize = 0x0279_9220;
const RVA_CB2_COPY: usize = 0x013B_41F0;
const RVA_CB_NOOP: usize = 0x0000_4380;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub item: u32,
    pub variant: u32,
    pub slot: u32,
}

pub(crate) struct Step {
    pub piece: Piece,
    pub add: bool,
}

/// What a ped wears (clothing object found as the game's 0x1450A16E0 does; list layout as its getters read it).
pub(crate) fn worn(ped: usize) -> Vec<Piece> {
    let b = base();
    let mut out = Vec::new();
    let Some(handle) = read::<u32>(ped + 0x9C) else { return out };
    if handle & 0x3E_0000 != 0x6_0000 {
        return out;
    }
    let (Some(mul), Some(table), Some(pool)) =
        (read::<u32>(b + RVA_COMP_MUL), read::<usize>(b + RVA_COMP_TABLE), read::<usize>(b + RVA_COMP_POOL))
    else {
        return out;
    };
    let idx = ((handle & 0x1_FFFF).wrapping_mul(mul)).wrapping_add(7) as usize;
    let Some(e) = read::<u16>(table + idx * 2).filter(|&e| e != 0xFFFF) else { return out };
    let (Some(stride), Some(first)) = (read::<u64>(pool + 0x78), read::<u64>(pool + 0x70)) else { return out };
    let v = (e as u64).wrapping_mul(stride).wrapping_add(first) as usize;
    let count = read::<u32>(v + 0x160).unwrap_or(0).min(400) as usize;
    for i in 0..count {
        let Some(page) = read::<usize>(v + 0x168 + (i / 3) * 8) else { break };
        let Some(item) = read::<usize>(page + (i % 3) * 0x28 + 8) else { continue };
        if let Some(w) = read::<[u32; 4]>(item) {
            out.push(Piece { item: w[0], variant: w[1], slot: w[3] });
        }
    }
    out
}

fn item_def(item: u32) -> usize {
    // SAFETY: the game's item-store lookup (store 0, item), a pure lookup.
    unsafe {
        let f: extern "win64" fn(u8, u32) -> usize = std::mem::transmute(base() + RVA_ITEM_DEF);
        f(0, item)
    }
}

/// The game has this piece's definition loaded.
pub(crate) fn item_def_exists(item: u32) -> bool {
    item_def(item) != 0
}

/// The clothing slot a piece belongs to, while its definition is loaded.
pub(crate) fn slot_of(item: u32) -> Option<u32> {
    read(item_def(item) + 0x18)
}

/// The garment class some pieces, or the designs they are made from, name for themselves: what fits over what goes by it.
pub(crate) fn garment_of(item: u32) -> Option<u32> {
    const GARMENT: u32 = 0xd4a5_bd74;
    let mut def = item_def(item);
    for _ in 0..8 {
        if read::<u32>(def + 0xC)? != 0 {
            let look = read::<usize>(def + 0x10)?;
            let (list, count) = (read::<usize>(look + 0xA8)?, read::<u16>(look + 0xB0)? as usize);
            if let Some(i) = (0..count).find(|i| read(list + i * 0x18) == Some(GARMENT)) {
                return read(read(list + i * 0x18 + 0x10)?);
            }
        }
        def = item_def(read(def + 4)?);
    }
    None
}

/// The request can succeed a moment later: the ped was busy or no request was free.
pub(crate) fn is_transient(error: u8) -> bool {
    matches!(error, 3 | 7)
}

/// Applies all removals, then all additions, in one composed clothing request (the instruction sequence of the game's
/// single-piece routine 0x143850C10), so pieces changed together never overwrite each other's request.
/// Err: 1 handle, 2 clothing object, 3 busy, 5 request info, 6 ped pool, 7 no free request.
pub(crate) fn apply_pieces(ped: usize, steps: &[Step]) -> Result<(), u8> {
    if steps.is_empty() {
        return Ok(());
    }
    let b = base();
    let ped_handle = read::<u32>(ped + 0x9C).ok_or(1)?;
    // SAFETY: the game's functions with the calling sequence of 0x143850C10, on a script thread that holds the natives
    // lock; the callback contexts outlive `req_submit`, which copies them.
    unsafe {
        let get_comp: extern "win64" fn(u32) -> usize = std::mem::transmute(b + RVA_GET_PED_COMP);
        if get_comp(ped_handle) < 0x1_0000 {
            return Err(2);
        }
        let get_flags: extern "win64" fn(u32) -> usize = std::mem::transmute(b + RVA_GET_PED_FLAGS);
        let flags = get_flags(ped_handle);
        if flags >= 0x1_0000 && (read::<u8>(flags + 0x94).unwrap_or(0) | read::<u8>(flags + 0x120).unwrap_or(0)) & 0x80 != 0 {
            return Err(3);
        }
        let get_info: extern "win64" fn(u32) -> usize = std::mem::transmute(b + RVA_GET_REQ_INFO);
        let info = get_info(ped_handle);
        if info < 0x1_0000 {
            return Err(5);
        }
        let req_flags = read::<u8>(info + 0x2A).unwrap_or(0);

        let pool = read::<usize>(b + RVA_PED_POOL).filter(|&p| p >= 0x1_0000).ok_or(6)?;
        let pool_base = read::<usize>(pool).ok_or(6)?;
        let pool_stride = read::<u32>(pool + 0x08).filter(|&s| s != 0).ok_or(6)? as usize;
        let pool_flags = read::<usize>(pool + 0x28).filter(|&p| p >= 0x1_0000).ok_or(6)?;
        let idx = ped.checked_sub(pool_base).ok_or(6)? / pool_stride;
        let slot_word = read::<u32>(pool_flags + idx * 4).ok_or(6)?;
        let guid = (slot_word & 0x07FE_0000) | (idx as u32 & 0x1_FFFF);

        let req_alloc: extern "win64" fn(*mut u32, *mut [u8; 24], u8) = std::mem::transmute(b + RVA_REQ_ALLOC);
        let req_init: extern "win64" fn(u32) = std::mem::transmute(b + RVA_REQ_INIT);
        let req_attach: extern "win64" fn(usize, u32) = std::mem::transmute(b + RVA_REQ_ATTACH);
        let req_remove: extern "win64" fn(u32, u32) = std::mem::transmute(b + RVA_REQ_REMOVE);
        let req_add: extern "win64" fn(*const [u32; 2], u32, u32, u32) = std::mem::transmute(b + RVA_REQ_ADD);
        let req_submit: extern "win64" fn(u32, u8, *const [usize; 4], *const [usize; 4]) =
            std::mem::transmute(b + RVA_REQ_SUBMIT);

        let mut req = 0xFFFF_FFFFu32;
        let mut tmp = [0u8; 24];
        req_alloc(&mut req, &mut tmp, req_flags);
        if req as u16 == 0xFFFF {
            return Err(7);
        }
        req_init(req);
        req_attach(ped, req);
        for s in steps.iter().filter(|s| !s.add) {
            req_remove(s.piece.item, req);
        }
        for s in steps.iter().filter(|s| s.add) {
            req_add(&[s.piece.item, s.piece.variant], req, 0, 0);
        }
        let done: [u32; 2] = [guid, req];
        let cb1 = [(&raw const done) as usize, b + RVA_CB1_INVOKE, b + RVA_CB1_COPY, b + RVA_CB_NOOP];
        let cb2 = [(&raw const req) as usize, b + RVA_CB2_INVOKE, b + RVA_CB2_COPY, b + RVA_CB_NOOP];
        req_submit(req, 1, &cb1, &cb2);
    }
    Ok(())
}
