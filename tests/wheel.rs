//! Drives the mod through its real hooks against a stand-in for the game: an image with the game's entry bytes at the
//! game's addresses, a wheel root with eight tiles, and a player whose worn list the clothing requests change.

mod support;

use std::ffi::{CStr, c_char};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

type Cloth = (u32, u32, u32); // item, variant, slot
const V: u32 = 0x44e2_1c90;
const TOP: Cloth = (0x101, V, 0xb717_4333);
const BRA: Cloth = (0x102, V, 0xa997_270c);
const PANTS: Cloth = (0x103, V, 0x1d4c_528a);
const UNDIES: Cloth = (0x104, V, 0x768b_c00a);
const SHOES: Cloth = (0x105, V, 0xd7c6_badd);
const SOCKS: Cloth = (0x106, V, 0x7b42_0f92);
const SHADES: Cloth = (0x107, V, 0xd49a_5421);
const RING: Cloth = (0x108, V, 0x7939_aa29);
const BELT: Cloth = (0x10A, V, 0xa6d1_34c6);
const DRESS: Cloth = (0x10B, V, 0xa292_6f9b);
const JACKET: Cloth = (0x10C, V, 0xb82d_0dba);
const MESH: Cloth = (0x10D, V, 0x3459_6ce1);
const TIGHTS: Cloth = (0x10E, V, 0x4e34_7dc1);
const BIKE_SHORTS: Cloth = (0x10F, V, 0x4e34_7dc1);
const HAIR: Cloth = (0x109, V, 0x1234_5678);
const NIPPLES: Cloth = (0xc4a5_0ff5, V, 0x560b_fb65);
const GENITALS: Cloth = (0x5ba5_864b, V, 0xc8bc_4e01);
const PUBIC: Cloth = (0x1058_a252, V, 0xa228_cc57);
const NUDE: [Cloth; 3] = [NIPPLES, GENITALS, PUBIC];
const ALL: &[Cloth] = &[
    TOP, MESH, JACKET, BRA, PANTS, UNDIES, SHOES, SOCKS, SHADES, RING, BELT, DRESS, HAIR, NIPPLES, GENITALS, PUBIC, TIGHTS,
    BIKE_SHORTS,
];
/// The design the tights are made from, which names their garment class.
const TIGHTS_DESIGN: u32 = 0x20E;
const DRESSED: &[Cloth] = &[HAIR, TOP, JACKET, BRA, PANTS, UNDIES, SHOES, SOCKS, SHADES, RING, BELT];
/// What each wheel slot holds of `DRESSED`.
const SLOTS: [&[Cloth]; 7] = [&[TOP], &[BRA], &[PANTS], &[UNDIES], &[SHOES, SOCKS], &[SHADES, RING, BELT], &[JACKET]];

const FOCUS: usize = 0xFC;
const TAB_INDEX: usize = 0x104;
const NO_FOCUS: u32 = 0xA;
const LB: u32 = 2;
const RB: u32 = 3;
const B: u32 = 5;
const A: u32 = 6;
const QUICK_SELECT: u32 = 0x2c79_0e9c;
const SHOP: u32 = 0x4CE0_2008;
const PROMPT: u32 = 0xdd55_35f5;

static BASE: AtomicUsize = AtomicUsize::new(0);
static WORN: Mutex<Vec<Cloth>> = Mutex::new(Vec::new());
static REQUEST: Mutex<Vec<(u32, bool)>> = Mutex::new(Vec::new());
static BUSY: AtomicBool = AtomicBool::new(false);
static BUSY_FLAGS: [u8; 0x200] = [0xFF; 0x200];
static ZEROS: [u8; 0x200] = [0; 0x200];
static PAD_SAW: AtomicU32 = AtomicU32::new(0);
static EVENTS_SEEN: AtomicU32 = AtomicU32::new(0);

fn base() -> usize {
    BASE.load(SeqCst)
}
fn poke<T>(at: usize, v: T) {
    unsafe { (at as *mut T).write_unaligned(v) }
}
fn peek<T: Copy>(at: usize) -> T {
    unsafe { (at as *const T).read_unaligned() }
}
/// Zeroed memory that stays for the whole test process.
fn mem(size: usize) -> usize {
    vec![0u64; size.div_ceil(8)].leak().as_ptr() as usize
}

// ---- the game's functions the mod calls or hooks ----
extern "win64" fn nothing() {}
extern "win64" fn lock(at: usize) {
    if at == base() + 0x0AAD_44E0 {
        poke(at, 77u64 << 32 | 1); // held by game thread 77
    }
}
extern "win64" fn pad(_pad: usize, _button: u32, pressed: u32) {
    PAD_SAW.store(pressed, SeqCst);
}
extern "win64" fn push_event() {
    EVENTS_SEEN.fetch_add(1, SeqCst);
}
extern "win64" fn text(_ctx: usize, hash: u32, _flag: u32) -> *const c_char {
    if hash == 0xbdc3_1176 { c"stock items".as_ptr() } else { c"stock".as_ptr() }
}
/// Lucia's nude pieces are only defined once her own look was asked for.
extern "win64" fn item_def(_store: u8, item: u32) -> usize {
    if item == TIGHTS_DESIGN {
        let (def, look, attribute, class) = (mem(0x58), mem(0xB8), mem(0x30), mem(4));
        poke(def + 0xC, 1u32);
        poke(def + 0x10, look);
        poke(look + 0xA8, attribute);
        poke(look + 0xB0, 2u16);
        poke(attribute + 0x18, 0xd4a5_bd74u32);
        poke(attribute + 0x28, class);
        poke(class, 0x9356_af00u32);
        return def;
    }
    let asked = support::NATIVES.lock().unwrap().iter().any(|(hash, _)| *hash == 0x5649_5345_4D4F_5231);
    ALL.iter().find(|c| c.0 == item && (asked || !NUDE.contains(c))).map_or(0, |c| {
        let def = mem(0x20);
        poke(def + 0x18, c.2);
        poke(def + 4, if *c == TIGHTS { TIGHTS_DESIGN } else { 0 });
        def
    })
}
extern "win64" fn default_look(look: *mut [u32; 4], number: u32, index: u32) {
    assert_eq!((number, index), (7, 0));
    unsafe { *look = [0x4C55_4349, 0, 0, 0] };
}
extern "win64" fn ped_object(_handle: u32) -> usize {
    ZEROS.as_ptr() as usize
}
extern "win64" fn ped_flags(_handle: u32) -> usize {
    if BUSY.load(SeqCst) { BUSY_FLAGS.as_ptr() as usize } else { 0 }
}
extern "win64" fn req_alloc(id: *mut u32, _tmp: usize, _flags: u8) {
    unsafe { *id = 1 };
    REQUEST.lock().unwrap().clear();
}
extern "win64" fn req_remove(item: u32, _id: u32) {
    REQUEST.lock().unwrap().push((item, false));
}
extern "win64" fn req_add(pair: *const [u32; 2], _id: u32, _a: u32, _b: u32) {
    REQUEST.lock().unwrap().push((unsafe { (*pair)[0] }, true));
}
extern "win64" fn req_submit() {
    let mut worn = WORN.lock().unwrap().clone();
    for (item, add) in REQUEST.lock().unwrap().drain(..) {
        worn.retain(|c| c.0 != item);
        if add {
            worn.push(*ALL.iter().find(|c| c.0 == item).unwrap());
        }
    }
    wear(&worn);
}

/// Dresses the player: the list the mod reads is laid out as in the game.
fn wear(list: &[Cloth]) {
    *WORN.lock().unwrap() = list.to_vec();
    let object: usize = peek(peek::<usize>(base() + 0x0ABB_EEE8) + 0x70);
    for (i, c) in list.iter().enumerate() {
        let page: usize = peek(object + 0x168 + i / 3 * 8);
        let item: usize = peek(page + i % 3 * 0x28 + 8);
        poke(item, [c.0, c.1, 0, c.2]);
    }
    poke(object + 0x160, list.len() as u32);
}
fn sorted(list: &[Cloth]) -> Vec<Cloth> {
    let mut v = list.to_vec();
    v.sort();
    v
}
fn worn() -> Vec<Cloth> {
    sorted(&WORN.lock().unwrap())
}

/// `entry` (checked by the mod), then `undo` of what it did to the stack, then a jump to `f`.
fn function(rva: usize, entry: &[u8], undo: &[u8], f: usize) {
    let code = [entry, undo, &[0xFF, 0x25, 0, 0, 0, 0], &f.to_le_bytes()].concat();
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), (base() + rva) as *mut u8, code.len()) };
}

/// The routine that adds default clothes: reports its arguments, and an incomplete outfit.
static FILLED_IN: Mutex<Vec<[usize; 6]>> = Mutex::new(Vec::new());
extern "win64" fn fill_in(outfit: u32, ped: usize, item: usize, bottoms: usize, top: usize, switches: u32) -> u8 {
    FILLED_IN.lock().unwrap().push([outfit as usize, ped, item, bottoms, top, switches as usize]);
    0
}

fn build_game() -> (usize, [usize; 8], usize) {
    let image = unsafe { VirtualAlloc(std::ptr::null(), 0x0C00_0000, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) };
    assert!(!image.is_null());
    BASE.store(image as usize, SeqCst);
    macro_rules! f {
        ($f:expr) => {
            $f as *const () as usize
        };
    }
    function(
        0x4B40,
        &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28],
        &[0x48, 0x83, 0xC4, 0x28, 0x5B, 0x5D, 0x5F, 0x5E, 0x41, 0x5E, 0x41, 0x5F],
        f!(lock),
    );
    function(
        0x056B_6B10,
        &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x48],
        &[0x48, 0x83, 0xC4, 0x48, 0x5B, 0x5F, 0x5E, 0x41, 0x5E],
        f!(nothing),
    );
    function(0x0230_C540, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40], &[0x48, 0x83, 0xC4, 0x40, 0x5B, 0x5F, 0x5E], f!(nothing));
    function(
        0x01B9_6760,
        &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54],
        &[0x41, 0x5C, 0x41, 0x5D, 0x41, 0x5E, 0x41, 0x5F],
        f!(push_event),
    );
    function(0x0439_EEB0, &[0xB8, 1, 0, 0, 0, 0xC4, 0xE2, 0x69, 0xF7, 0xC0], &[], f!(pad));
    function(
        0x0375_D280,
        &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x45, 0x31, 0xC9, 0x31, 0xF6],
        &[0x48, 0x83, 0xC4, 0x40, 0x5B, 0x5F, 0x5E],
        f!(text),
    );
    for rva in [0x044D_1200, 0x044D_11D0] {
        let undo = [0xC0, 0x48, 0x83, 0xC4, 0x28, 0x5F, 0x5E]; // C0 completes `mov rax, rax`
        function(rva, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89], &undo, f!(nothing));
    }
    function(0x0385_0C10, &[0x41, 0x57, 0x41, 0x56, 0x56], &[], f!(nothing));
    function(0x0012_AC20, &[0x48, 0x8B, 0x05, 0xB1, 0xFF, 0x86, 0x09, 0x0F, 0xB7, 0x50, 0x28], &[], f!(nothing));
    for (rva, f) in [
        (0x04D9_DAB0, f!(nothing)), // unlock
        (0x0006_5FB0, f!(item_def)),
        (0x00FE_83B0, f!(ped_object)),
        (0x04EF_6280, f!(ped_flags)),
        (0x04E5_9150, f!(ped_object)), // request info
        (0x01AD_8D40, f!(req_alloc)),
        (0x01AA_B2B0, f!(nothing)), // request init
        (0x01AD_8A60, f!(nothing)), // request attach
        (0x0277_7040, f!(req_remove)),
        (0x01D8_E120, f!(req_add)),
        (0x0279_93D0, f!(req_submit)),
        (0x05b5_6080, f!(default_look)),
    ] {
        function(rva, &[], &[], f);
    }

    function(
        0x0277_2770,
        &[0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xA8, 0, 0, 0],
        &[0x48, 0x81, 0xC4, 0xA8, 0, 0, 0, 0x5B, 0x5F, 0x5E, 0x41, 0x5C, 0x41, 0x5D, 0x41, 0x5E, 0x41, 0x5F, 0x5D],
        f!(fill_in),
    );

    // The model map: one bucket that holds Lucia as model 7.
    let (keys, numbers) = (mem(8), mem(8));
    poke(keys, 0x6b13_b6b4_3f95_9856u64);
    poke(numbers, 7u32);
    poke(base() + 0x076d_5cd4, 1u32);
    poke(base() + 0x076d_5cd8 + 4, 1u32);
    poke(base() + 0x076d_5cd8 + 8, keys);
    poke(base() + 0x076d_5cd8 + 0x18, numbers);

    // The player, Lucia's model, and the worn list.
    let (ped, model, name) = (mem(0x1000), mem(0x300), mem(0x100));
    poke(base() + 0x0AB5_6E38, ped);
    poke(ped + 0x9C, 0x6_0001u32);
    poke(ped + 0x20, model);
    poke(model + 0x60, 0x6b13_b6b4_3f95_9856u64);
    poke(model + 0x21C, 0x11u32);
    let (table, pool, object) = (mem(0x100), mem(0x100), mem(0x400));
    poke(base() + 0x0ABB_EECC, 1u32);
    poke(base() + 0x0ABB_EED8, table);
    poke(base() + 0x0ABB_EEE8, pool);
    poke(pool + 0x70, object);
    poke(pool + 0x78, 0x400u64);
    for page in 0..8 {
        let p = mem(0x100);
        poke(object + 0x168 + page * 8, p);
        for k in 0..3 {
            poke(p + k * 0x28 + 8, mem(0x10));
        }
    }
    let ped_pool = mem(0x100);
    poke(base() + 0x0ABB_6918, ped_pool);
    poke(ped_pool, ped);
    poke(ped_pool + 8, 0x1000u32);
    poke(ped_pool + 0x28, name);

    // The wheel: a root and eight tiles.
    let root = mem(0x200);
    let quick = mem(8);
    poke(quick, 0x1D_1AB0_82D8u64);
    poke(root + 0x190, quick);
    poke(root + 0x1A0, quick);
    poke(root + 0x18, mem(8));
    poke(root + 0x20, mem(8));
    let tiles = std::array::from_fn(|i| {
        let t = mem(0xA0);
        poke(t, 0x1D_1AA6_6940u64);
        poke(t + 8, [i as u32; 2]);
        poke(t + 0x10, 0x1C0u64 + i as u64);
        t
    });
    (root, tiles, model)
}

/// Puts the thread's own TLS slots back before Windows frees them at thread exit, also after a failed assertion.
struct GameThread(usize);
impl Drop for GameThread {
    fn drop(&mut self) {
        unsafe { std::arch::asm!("mov gs:[0x58], {}", in(reg) self.0) };
    }
}

/// Gives this thread a TLS slot 200 that holds the game's thread block, as the launcher does, and the natives lock.
fn enter_game_thread() -> GameThread {
    let old: usize;
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) old) };
    let slots = mem(256 * 8);
    let mut modules = 0;
    while modules < 64 && peek::<usize>(old + modules * 8) != 0 {
        poke(slots + modules * 8, peek::<usize>(old + modules * 8));
        modules += 1;
    }
    let block = mem(0x2000);
    poke(block + 0x1454, 77u32);
    poke(block + 0x1470, mem(8));
    poke(slots + 200 * 8, block);
    unsafe { std::arch::asm!("mov gs:[0x58], {}", in(reg) slots) };
    lock(base() + 0x0AAD_44E0);
    GameThread(old)
}

struct Wheel {
    root: usize,
    tiles: [usize; 8],
}

impl Wheel {
    fn call(&self, rva: usize, address: usize) {
        static HASH: u32 = 0xaae9_639c;
        let f: extern "win64" fn(usize, *const u32, usize) = unsafe { std::mem::transmute(base() + rva) };
        f(0, &HASH, address);
    }
    fn set(&self, field: usize, v: u32) {
        poke(self.root + field, v);
        self.call(0x056B_6B10, self.root + field);
    }
    /// The script's refresh burst.
    fn burst(&self) {
        for field in [0x110, 0x114, 0x118, 0x108, 0x109, 0x10A, 0x10B] {
            self.call(0x056B_6B10, self.root + field);
        }
        for t in self.tiles {
            self.call(0x0230_C540, t);
        }
    }
    fn open(&self) {
        button(LB, 1);
        poke(self.root + TAB_INDEX, 1u32);
        self.set(FOCUS, 7);
        self.burst();
    }
    fn open_on_clothes(&self) {
        self.open();
        assert_eq!(button(RB, 1), 0, "RB from ITEMS is ours");
        assert_eq!(button(RB, 0), 0);
        run(60);
        assert_eq!(self.tabs(), [0, 1, 0, 1]);
    }
    fn close(&self) {
        self.set(FOCUS, NO_FOCUS);
        button(LB, 0);
        run(500);
    }
    fn tabs(&self) -> [u8; 4] {
        peek(self.root + 0x108)
    }
    fn checked(&self, slot: usize) -> bool {
        peek::<u8>(self.tiles[slot] + 0x88) != 0
    }
}

/// Presses / releases a pad button; what the game got to see.
fn button(button: u32, pressed: u32) -> u32 {
    PAD_SAW.store(99, SeqCst);
    let f: extern "win64" fn(usize, u32, u32) = unsafe { std::mem::transmute(base() + 0x0439_EEB0) };
    f(0x5000, button, pressed);
    PAD_SAW.load(SeqCst)
}
/// Lets game script commands run for a while.
fn run(ms: u64) {
    let f: extern "win64" fn(usize) = unsafe { std::mem::transmute(base() + 0x4B40) };
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        f(base() + 0x0AAD_44E0);
        support::tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn press_a() {
    assert_eq!(button(A, 1), 0, "A is ours on the CLOTHES tab");
    button(A, 0);
    run(500);
}
fn text_of(hash: u32) -> String {
    if let Some(words) = support::override_of(hash) {
        return words;
    }
    let f: extern "win64" fn(usize, u32, u32) -> *const c_char = unsafe { std::mem::transmute(base() + 0x0375_D280) };
    unsafe { CStr::from_ptr(f(0, hash, 0)) }.to_str().unwrap().to_owned()
}
fn ui_event(channel: u32, event: u32) -> bool {
    let before = EVENTS_SEEN.load(SeqCst);
    let ev = [event, 0, 0, 0, 0, 0];
    let f: extern "win64" fn(usize, u32, *const [u32; 6]) = unsafe { std::mem::transmute(base() + 0x01B9_6760) };
    f(0, channel, &ev);
    EVENTS_SEEN.load(SeqCst) != before
}
fn without(list: &[Cloth], gone: &[Cloth]) -> Vec<Cloth> {
    sorted(&list.iter().copied().filter(|c| !gone.contains(c)).collect::<Vec<_>>())
}

/// The whole run again, with the text hook refused.
#[test]
fn works_when_the_text_lookup_is_already_changed() {
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "wheel_toggles_each_kind_of_clothing"])
        .env(support::TEXT_REFUSED, "1")
        .output()
        .unwrap();
    assert!(run.status.success(), "{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
}

#[test]
fn wheel_toggles_each_kind_of_clothing() {
    let plugins = std::env::current_exe().unwrap().parent().unwrap().join("plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("wardrobe_wheel.ini"), "language = de\n").unwrap();

    let (root, tiles, model) = build_game();
    wear(DRESSED);
    let text_refused = std::env::var_os(support::TEXT_REFUSED).is_some();
    if text_refused {
        support::load_stand_in_core();
    }
    assert_eq!(support::load_plugin(base()), 0);
    let _game_thread = enter_game_thread();
    support::tick();
    let wheel = Wheel { root, tiles };

    // Texts: our tab, and the game's own word for ITEMS one pill to the left.
    assert_eq!(text_of(0xbdc3_1176), "KLEIDUNG");
    assert_eq!(text_of(0x155a_962c), if text_refused { "GEGENSTÄNDE" } else { "stock items" });
    assert_eq!(text_of(0xBEBE_1002), "Unterwäsche");
    assert_eq!(text_of(PROMPT), "stock");

    // WEAPONS and ITEMS keep their own tiles; RB on WEAPONS belongs to the game.
    button(LB, 1);
    poke(root + TAB_INDEX, 0u32);
    wheel.burst();
    assert_eq!(wheel.tabs(), [1, 1, 0, 0]);
    assert_eq!(button(RB, 1), 1);
    button(RB, 0);
    wheel.open();
    assert_eq!(wheel.tabs(), [0, 1, 1, 0]);
    assert_eq!(peek::<u64>(tiles[3] + 0x10), 0x1C3);
    assert!(ui_event(QUICK_SELECT, 1));

    // CLOTHES: seven pieces with a check mark each, and the tile that updates the record.
    wheel.open_on_clothes();
    for slot in 0..8 {
        assert_eq!(peek::<u8>(tiles[slot] + 0x1F), 0, "tile {slot} empty");
        assert_eq!(wheel.checked(slot), slot < 7, "tile {slot} checked");
    }
    // The game's own item use is held back there; focus changes still reach it.
    assert!(!ui_event(QUICK_SELECT, 1));
    assert!(ui_event(QUICK_SELECT, 0x9847_50E7));

    // The jacket alone: the shirt stays on, so no nude piece is needed.
    assert_eq!(text_of(0xBEBE_1004), "Jacken");
    wheel.set(FOCUS, 6);
    press_a();
    assert_eq!(worn(), without(DRESSED, &[JACKET]));
    press_a();
    assert_eq!(worn(), sorted(DRESSED));

    // Each slot alone: off, then exactly the same pieces on again. Hair is never touched.
    for (slot, pieces) in SLOTS.iter().enumerate() {
        wheel.set(FOCUS, slot as u32);
        assert_eq!(text_of(PROMPT), "Ausziehen", "slot {slot}");
        let before = worn();
        press_a();
        assert_eq!(without(&worn(), &[NIPPLES, GENITALS, PUBIC]), without(&before, &[pieces, &[NIPPLES, GENITALS, PUBIC][..]].concat()));
        assert!(!wheel.checked(slot));
        assert_eq!(text_of(PROMPT), "Anziehen", "slot {slot}");
        press_a();
        assert_eq!(without(&worn(), &[NIPPLES, GENITALS, PUBIC]), sorted(DRESSED));
        assert!(wheel.checked(slot));
    }
    // Lucia's look had no nude pieces: the chest and the lower ones were added.
    assert!([NIPPLES, GENITALS, PUBIC].iter().all(|n| worn().contains(n)));

    let natives = support::NATIVES.lock().unwrap().clone();
    assert_eq!(natives, [(0x5649_5345_4D4F_5231, vec![0x6b13_b6b4_3f95_9856, 0x4C55_4349])], "her look is asked for once");

    // The last tile copies what is worn into the "worn now" slot and makes it active, and touches no clothes.
    const STORE: u64 = 0xFE3B_247C_095D_E5E5;
    wheel.set(FOCUS, 7);
    assert_eq!(text_of(PROMPT), "Aktualisieren");
    let before = worn();
    let seen = support::NATIVES.lock().unwrap().len() + 6; // the six questions it asks first
    press_a();
    run(300);
    let natives = support::NATIVES.lock().unwrap()[seen..].to_vec();
    assert_eq!(
        natives,
        [
            (0xF3C8_7E2F_9F2F_F6B1, vec![]),
            (0x0190_5CE1_0F8F_2159, vec![0xAA, 0xBB, 0xAA]),
            (STORE, vec![0xAA, 0xAA, 0x9D26_590D]),
            (0x8D7F_C247_5110_7432, vec![0xAA]),
            (0xD6F4_C201_E1AF_E58E, vec![0xAA, 0x9D26_590D, 1]),
            (0xD6F4_C201_E1AF_E58E, vec![0xAA, 0x9D26_590D, 0]),
        ]
    );
    assert!(wheel.checked(7));
    assert_eq!(worn(), before);
    // In a mission or special outfit it changes nothing.
    support::ACTIVE_OUTFIT.store(0xA714_BF1A, SeqCst);
    press_a();
    run(300);
    assert_eq!(support::NATIVES.lock().unwrap().iter().filter(|(hash, _)| *hash == STORE).count(), 1);
    assert!(!wheel.checked(7));

    // The game builds an outfit: no default top or bottoms for Lucia and Jason, everyone else gets them.
    let build: extern "win64" fn(u32, usize, usize, usize, usize, u32) -> u8 =
        unsafe { std::mem::transmute(base() + 0x0277_2770) };
    let ped: usize = peek(base() + 0x0AB5_6E38);
    let switches = || FILLED_IN.lock().unwrap().pop().unwrap();
    assert_eq!((build(5, ped, 1, 2, 3, 0x40), switches()), (1, [5, ped, 1, 2, 3, 0x46]));
    assert_eq!((build(0xFFFF, ped, 1, 2, 3, 0), switches()[5]), (0, 6), "no such outfit");
    // A skirt (here: the pants) that is stored without underwear gets none; one picked anew does.
    let collection = |index: usize, list: &[Cloth]| {
        let (at, pieces) = (base() + 0x078A_34D0 + 8 + index * 0x80, mem(0x80));
        for (i, c) in list.iter().enumerate() {
            poke(pieces + i * 8, [c.0, c.1]);
        }
        poke(at + 0x78, 1u16);
        poke(at + 0x4C, list.len() as u32);
        poke(at + 0x50, pieces);
        0x1_0000 | index as u32
    };
    poke(base() + 0x078A_34D4, 16u32);
    let (characters, slots) = (mem(0x948 * 2), mem(0x100));
    poke(base() + 0x078A_BA10, characters);
    poke(base() + 0x078A_BA18, 2u16);
    poke(characters + 0x948, 0xD058_819Fu32);
    poke(characters + 0x948 + 0x10, slots);
    poke(characters + 0x948 + 0x18, 2u16);
    let look = collection(7, &[HAIR, TOP, PANTS, SHOES]);
    let underwear = |worn_now: &[Cloth], saved: &[Cloth]| {
        poke(slots, [0x9D26_590Du32, collection(3, worn_now)]);
        poke(slots + 0x10, [0xFD37_5F91u32, collection(4, saved)]);
        build(look, ped, 0, 0, 0, 0);
        switches()[5] & 8 == 0
    };
    assert!(underwear(&[], &[]), "picked anew");
    assert!(underwear(&[TOP, SHOES], &[TOP, RING, PANTS]), "only in another saved outfit");
    assert!(underwear(&[TOP, PANTS, UNDIES], &[]), "worn with underwear");
    assert!(!underwear(&[RING, PANTS], &[]), "worn without");
    assert!(!underwear(&[], &[NIPPLES, TOP, PANTS, SHOES]), "saved without");
    assert!(!underwear(&[TIGHTS, PANTS], &[]), "tights are no underwear");
    assert!(underwear(&[BIKE_SHORTS, PANTS], &[]), "bike shorts are");
    let lucia: u64 = peek(model + 0x60);
    poke(model + 0x60, 0xfbf1_dae4_1545_b75du64);
    assert_eq!((build(5, ped, 1, 2, 3, 0), switches()[5]), (1, 6));
    poke(model + 0x60, 0x22u64);
    assert_eq!((build(5, ped, 1, 2, 3, 0), switches()), (0, [5, ped, 1, 2, 3, 0]));
    poke(model + 0x60, lucia);

    // A mesh top and the bra it is worn over come off one at a time.
    let dressed = worn();
    let mesh = [without(&dressed, &[TOP]), vec![MESH]].concat();
    for (slot, piece) in [(0, MESH), (1, BRA)] {
        wear(&mesh);
        wheel.set(FOCUS, slot);
        press_a();
        assert_eq!(worn(), without(&mesh, &[piece]));
        press_a();
        assert_eq!(worn(), sorted(&mesh));
    }
    wear(&dressed);

    // Closing after a toggle toggles nothing more, although another slot is focused.
    let dressed = worn();
    wheel.set(FOCUS, 0);
    press_a();
    wheel.set(FOCUS, 4);
    wheel.close();
    assert_eq!(worn(), without(&dressed, &[TOP]));
    assert_eq!(text_of(PROMPT), "stock");

    // Closing on a slot without a toggle uses that slot; B closes without using it.
    wheel.open_on_clothes();
    wheel.set(FOCUS, 0);
    wheel.close();
    assert_eq!(worn(), dressed);
    wheel.open_on_clothes();
    wheel.set(FOCUS, 0);
    button(B, 1);
    button(B, 0);
    wheel.close();
    assert_eq!(worn(), dressed);

    // RB leaves CLOTHES through the game's own tab switch.
    wheel.open_on_clothes();
    assert_eq!(button(RB, 1), 1);
    button(RB, 0);
    wheel.set(FOCUS, NO_FOCUS);
    button(LB, 0);
    run(300);

    // The game puts a taken-off piece back on: off again. Bought or picked in a shop: stays on.
    wheel.open_on_clothes();
    wheel.set(FOCUS, 2);
    press_a();
    wheel.close();
    wear(&dressed);
    run(1600);
    assert_eq!(worn(), without(&dressed, &[PANTS]));
    ui_event(SHOP, 1);
    run(50);
    wear(&dressed);
    run(3200);
    assert_eq!(worn(), dressed);

    // A busy ped loses nothing: the pieces go back on once it is free.
    wheel.open_on_clothes();
    wheel.set(FOCUS, 5);
    press_a();
    assert_eq!(worn(), without(&dressed, SLOTS[5]));
    BUSY.store(true, SeqCst);
    press_a();
    assert_eq!(worn(), without(&dressed, SLOTS[5]));
    BUSY.store(false, SeqCst);
    run(500);
    assert_eq!(worn(), dressed);

    // Another character: what was taken off belongs to the one before and is not taken off here.
    let lucia: u64 = peek(model + 0x60);
    let play = |character: u64, list: &[Cloth]| {
        poke(model + 0x60, character);
        wear(list);
        run(1600);
    };
    press_a();
    wheel.close();
    let lucia_left = worn();
    assert_eq!(lucia_left, without(&dressed, SLOTS[5]));
    play(0x22, DRESSED);
    assert_eq!(worn(), sorted(DRESSED));
    wheel.open_on_clothes();
    wheel.set(FOCUS, 2);
    press_a();
    wheel.close();
    let other_left = worn();
    assert_eq!(other_left, without(DRESSED, &[PANTS]));

    // Back on the first: her own pieces are still off and go on again, and nothing of the other's.
    play(lucia, &lucia_left);
    assert_eq!(worn(), lucia_left);
    wheel.open_on_clothes();
    wheel.set(FOCUS, 5);
    press_a();
    assert_eq!(worn(), dressed);

    // Switched while pieces wait to go back on: they are not lost either.
    press_a();
    BUSY.store(true, SeqCst);
    press_a();
    wheel.close();
    poke(model + 0x60, 0x22u64);
    wear(&other_left);
    run(100);
    BUSY.store(false, SeqCst);
    run(1600);
    assert_eq!(worn(), other_left);
    wheel.open_on_clothes();
    wheel.set(FOCUS, 2);
    press_a();
    wheel.close();
    assert_eq!(worn(), sorted(DRESSED));
    play(lucia, &lucia_left);
    wheel.open_on_clothes();
    wheel.set(FOCUS, 5);
    press_a();
    wheel.close();
    assert_eq!(worn(), dressed);

    // A dress is on the Top slot and uncovers chest and below.
    wear(&[HAIR, DRESS]);
    wheel.open_on_clothes();
    wheel.set(FOCUS, 0);
    press_a();
    assert_eq!(worn(), sorted(&[HAIR, NIPPLES, GENITALS, PUBIC]));
    press_a();
    assert!(worn().contains(&DRESS));

    // A jacket on bare skin uncovers the chest.
    wear(&[HAIR, JACKET]);
    wheel.set(FOCUS, 6);
    press_a();
    assert!(worn().contains(&NIPPLES) && !worn().contains(&JACKET));
    press_a();
    assert!(worn().contains(&JACKET));

    // The underwear the game puts under skirts becomes an item once the clothes lists are there: listed once per load of
    // the lists, and Lucia's 20 seconds after she is there, once.
    let added = |lists: usize| {
        poke(base() + 0x0ABB_8E50, lists);
        let seen = support::NATIVES.lock().unwrap().len();
        (0..3000).for_each(|_| support::tick());
        support::NATIVES.lock().unwrap()[seen..].iter().map(|(hash, args)| (*hash, args[0])).collect::<Vec<_>>()
    };
    let listed = [0x5649_5345_4949_4144, 0x5649_5345_494B_4954, 0x5649_5345_494E_414D, 0x5649_5345_5341_444C].map(|n| (n, 0x4110_2F7B));
    assert_eq!(added(0), []);
    assert_eq!(added(0x1000), [&listed[..], &[(0x5649_5345_5747_5256, 0x4110_2F7B)]].concat());
    assert_eq!(added(0x1000), []);
    assert_eq!(added(0x2000), listed);

    // Stopped by VISE: every hook only passes through.
    wardrobe_wheel::vise_plugin_shutdown(std::ptr::null());
    assert_eq!(button(A, 1), 1);
    assert_eq!(text_of(0xbdc3_1176), "stock items");
    assert!(ui_event(QUICK_SELECT, 1));
}
