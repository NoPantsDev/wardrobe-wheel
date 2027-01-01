//! Hooks that run before a game function without touching its registers: the two calls that hand script data to the UI
//! (the wheel reads and draws there) and the natives lock (the mod's tick, on game script threads).
//! From bbc-mods `mods/undress-wardrobe/src/undress_log.rs` (fxceless, GPL-3.0-or-later).

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::game::read;

// More than 5 bytes each: a runner may have put a 5-byte jump here, and VISE then checks only the bytes after it.
const RVA_UI_EVENT: usize = 0x056B_6B10;
const UI_EVENT_ENTRY: &[u8] = &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x48];
const RVA_UI_REPLY: usize = 0x0230_C540;
const UI_REPLY_ENTRY: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40];
const RVA_LOCK: usize = 0x0000_4B40;
const LOCK_ENTRY: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28];
const RVA_NATIVES_LOCK: usize = 0x0AAD_44E0;

/// UI data roots: the loadout wheel and the shop / wardrobe menu.
const WHEEL_ROOT: u32 = 0xaae9_639c;
const SHOP_ROOT: u32 = 0x37a2_5411;

static ORIG_EVENT: AtomicUsize = AtomicUsize::new(0);
static ORIG_REPLY: AtomicUsize = AtomicUsize::new(0);
static ORIG_LOCK: AtomicUsize = AtomicUsize::new(0);
static NATIVES_LOCK: AtomicUsize = AtomicUsize::new(usize::MAX);

unsafe extern "C" {
    fn wardrobe_wheel_event_stub();
    fn wardrobe_wheel_reply_stub();
    fn wardrobe_wheel_lock_stub();
}

macro_rules! save {
    () => {
        "push rcx
         push rdx
         push r8
         push r9
         push rax
         push r10
         push r11
         sub rsp, 0x60
         movups [rsp + 0x20], xmm0
         movups [rsp + 0x30], xmm1
         movups [rsp + 0x40], xmm2
         movups [rsp + 0x50], xmm3"
    };
}
macro_rules! restore {
    () => {
        "movups xmm0, [rsp + 0x20]
         movups xmm1, [rsp + 0x30]
         movups xmm2, [rsp + 0x40]
         movups xmm3, [rsp + 0x50]
         add rsp, 0x60
         pop r11
         pop r10
         pop rax
         pop r9
         pop r8
         pop rdx
         pop rcx"
    };
}

std::arch::global_asm!(
    ".globl wardrobe_wheel_event_stub",
    ".p2align 4",
    "wardrobe_wheel_event_stub:",
    save!(),
    "mov rcx, rdx",
    "mov rdx, r8",
    "call {event}",
    restore!(),
    "jmp qword ptr [rip + {orig_event}]",
    ".globl wardrobe_wheel_reply_stub",
    ".p2align 4",
    "wardrobe_wheel_reply_stub:",
    save!(),
    "mov rcx, rdx",
    "mov rdx, r8",
    "call {reply}",
    restore!(),
    "jmp qword ptr [rip + {orig_reply}]",
    ".globl wardrobe_wheel_lock_stub",
    ".p2align 4",
    "wardrobe_wheel_lock_stub:",
    "cmp rcx, qword ptr [rip + {natives_lock}]",
    "jne 2f",
    save!(),
    "call {tick}",
    restore!(),
    "2:",
    "jmp qword ptr [rip + {orig_lock}]",
    event = sym on_event,
    reply = sym on_reply,
    tick = sym on_natives_lock,
    orig_event = sym ORIG_EVENT,
    orig_reply = sym ORIG_REPLY,
    orig_lock = sym ORIG_LOCK,
    natives_lock = sym NATIVES_LOCK,
);

fn on_refresh(whole_object: bool, root_hash: usize, address: usize) {
    match read::<u32>(root_hash) {
        Some(WHEEL_ROOT) => crate::wheel::on_wheel_refresh(whole_object, address),
        Some(SHOP_ROOT) => crate::wheel::note_shop(),
        _ => {}
    }
}

extern "win64" fn on_event(root_hash: usize, address: usize) {
    on_refresh(false, root_hash, address);
}

extern "win64" fn on_reply(root_hash: usize, address: usize) {
    on_refresh(true, root_hash, address);
}

extern "win64" fn on_natives_lock() {
    crate::wheel::tick();
}

pub(crate) fn install(host: crate::vise::Host) -> Result<(), String> {
    NATIVES_LOCK.store(crate::game::base() + RVA_NATIVES_LOCK, Ordering::Release);
    for (rva, entry, stub, orig) in [
        (RVA_UI_EVENT, UI_EVENT_ENTRY, wardrobe_wheel_event_stub as *const () as usize, &ORIG_EVENT),
        (RVA_UI_REPLY, UI_REPLY_ENTRY, wardrobe_wheel_reply_stub as *const () as usize, &ORIG_REPLY),
        (RVA_LOCK, LOCK_ENTRY, wardrobe_wheel_lock_stub as *const () as usize, &ORIG_LOCK),
    ] {
        host.hook(rva, entry, stub, orig)?;
    }
    Ok(())
}
