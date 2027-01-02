//! The tile icons: drawn here from outlines, handed to the game through VISE's picture store.

use std::ffi::CStr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use crate::game::{log, ms};

const SIZE: usize = 256;

type Point = (f32, f32);

/// An icon on a 100 x 100 grid. `outline` is closed; with `mirrored` it is the right half, from the middle axis back to
/// it. `lines` are seams on top.
struct Shape {
    mirrored: bool,
    outline: &'static [Point],
    lines: &'static [&'static [Point]],
    /// The area inside closed `lines` is dark glass.
    glass: bool,
}

/// In the order of the wheel's slots.
const SHAPES: [Shape; 8] = [
    // Top: a T-shirt
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 22.0), (56.0, 20.5), (60.0, 16.5), (62.0, 12.0), (70.0, 14.0), (79.0, 19.0), (92.0, 38.0), (79.0, 47.0),
            (74.0, 41.0), (74.5, 64.0), (76.0, 88.0), (50.0, 89.5),
        ],
        lines: &[
            &[(34.5, 13.0), (38.5, 21.0), (44.0, 25.5), (50.0, 27.0), (56.0, 25.5), (61.5, 21.0), (65.5, 13.0)],
            &[(26.0, 41.0), (28.0, 28.0)],
            &[(74.0, 41.0), (72.0, 28.0)],
        ],
        glass: false,
    },
    // Bra
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 54.0), (54.0, 52.0), (60.0, 42.0), (68.0, 34.0), (70.5, 12.0), (75.0, 12.0), (75.0, 35.0), (82.0, 47.0),
            (92.0, 52.0), (92.0, 62.0), (80.0, 67.0), (68.0, 71.0), (57.0, 68.0), (50.0, 62.0),
        ],
        lines: &[
            &[(80.0, 48.0), (78.0, 58.0), (69.0, 64.0), (59.0, 61.0), (54.0, 54.0)],
            &[(20.0, 48.0), (22.0, 58.0), (31.0, 64.0), (41.0, 61.0), (46.0, 54.0)],
        ],
        glass: false,
    },
    // Bottoms: trousers
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 10.0), (70.0, 10.0), (73.0, 26.0), (76.0, 50.0), (77.0, 91.0), (58.0, 91.0), (55.0, 58.0), (52.0, 40.0),
            (50.0, 38.0),
        ],
        lines: &[
            &[(29.5, 17.0), (50.0, 18.0), (70.5, 17.0)],
            &[(50.0, 18.0), (50.0, 37.0)],
            &[(62.0, 18.0), (65.0, 25.0), (72.0, 28.0)],
            &[(38.0, 18.0), (35.0, 25.0), (28.0, 28.0)],
        ],
        glass: false,
    },
    // Underwear: briefs
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 32.0), (68.0, 31.0), (88.0, 28.0), (91.0, 42.0), (78.0, 47.0), (68.0, 56.0), (60.0, 70.0), (50.0, 73.0),
        ],
        lines: &[
            &[(10.5, 36.0), (32.0, 39.0), (50.0, 40.0), (68.0, 39.0), (89.5, 36.0)],
            &[(41.5, 64.0), (50.0, 62.0), (58.5, 64.0)],
        ],
        glass: false,
    },
    // Shoes: a sneaker
    Shape {
        mirrored: false,
        outline: &[
            (9.0, 34.0), (15.0, 30.0), (23.0, 37.0), (32.0, 37.0), (39.0, 28.0), (46.0, 30.0), (57.0, 42.0), (71.0, 50.0),
            (85.0, 54.0), (92.0, 61.0), (93.0, 73.0), (88.0, 76.0), (12.0, 76.0), (8.0, 72.0), (9.0, 54.0),
        ],
        lines: &[
            &[(8.5, 66.0), (50.0, 67.0), (92.5, 65.0)],
            &[(41.0, 43.0), (48.0, 36.0)],
            &[(48.0, 48.0), (55.0, 41.5)],
            &[(55.0, 53.0), (62.0, 46.0)],
            &[(75.0, 66.0), (75.5, 58.0), (80.0, 53.0)],
        ],
        glass: false,
    },
    // Accessories: sunglasses
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 40.0), (57.0, 37.0), (74.0, 34.0), (93.0, 34.0), (94.0, 42.0), (91.0, 45.0), (87.0, 59.0), (77.0, 66.0),
            (66.0, 64.0), (58.0, 55.0), (54.0, 46.5), (50.0, 46.0),
        ],
        lines: &[
            &[(60.0, 43.0), (74.0, 40.0), (86.5, 41.0), (83.0, 55.5), (76.0, 60.0), (68.0, 58.5), (62.5, 51.5), (60.0, 43.0)],
            &[(40.0, 43.0), (26.0, 40.0), (13.5, 41.0), (17.0, 55.5), (24.0, 60.0), (32.0, 58.5), (37.5, 51.5), (40.0, 43.0)],
        ],
        glass: true,
    },
    // Jackets: a zipped jacket with long sleeves
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 15.0), (57.0, 14.0), (62.0, 9.0), (67.0, 14.0), (80.0, 20.0), (87.0, 40.0), (94.0, 76.0), (81.0, 80.0),
            (75.0, 50.0), (76.0, 90.0), (50.0, 90.0),
        ],
        lines: &[
            &[(50.0, 34.0), (50.0, 89.0)],
            &[(33.5, 14.5), (38.0, 28.0), (50.0, 34.0), (62.0, 28.0), (66.5, 14.5)],
            &[(75.0, 50.0), (73.0, 32.0)],
            &[(25.0, 50.0), (27.0, 32.0)],
            &[(24.5, 82.0), (75.5, 82.0)],
            &[(68.0, 58.0), (60.0, 70.0)],
            &[(32.0, 58.0), (40.0, 70.0)],
            &[(79.5, 73.0), (92.5, 69.0)],
            &[(20.5, 73.0), (7.5, 69.0)],
        ],
        glass: false,
    },
    // Update current outfit: a clipboard with a check mark
    Shape {
        mirrored: true,
        outline: &[
            (50.0, 8.0), (58.0, 9.0), (62.0, 16.0), (78.0, 16.0), (80.0, 19.0), (80.0, 89.0), (77.0, 92.0), (50.0, 92.0),
        ],
        lines: &[
            &[(36.0, 16.0), (36.0, 25.0), (64.0, 25.0), (64.0, 16.0)],
            &[(33.0, 57.0), (45.0, 70.0), (68.0, 42.0)],
            &[(34.5, 55.5), (45.0, 67.0), (66.5, 40.5)],
            &[(31.5, 58.5), (45.0, 73.0), (69.5, 43.5)],
        ],
        glass: false,
    },
];

fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (ab, ap) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((ap.0 * ab.0 + ap.1 * ab.1) / (ab.0 * ab.0 + ab.1 * ab.1)).clamp(0.0, 1.0);
    (ap.0 - ab.0 * t).hypot(ap.1 - ab.1 * t)
}

/// Distance to the polygon's edge, negative inside.
fn signed_distance(p: Point, polygon: &[Point]) -> f32 {
    let (mut distance, mut inside) = (f32::MAX, false);
    let mut a = polygon[polygon.len() - 1];
    for &b in polygon {
        distance = distance.min(distance_to_segment(p, a, b));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        a = b;
    }
    if inside { -distance } else { distance }
}

/// Cuts every corner twice, by at most a few units, so outlines look drawn instead of folded.
fn rounded(points: &[Point], closed: bool) -> Vec<Point> {
    let mut points = points.to_vec();
    for reach in [3.0f32, 1.2] {
        let n = points.len();
        let toward = |a: Point, b: Point| {
            let length = (b.0 - a.0).hypot(b.1 - a.1);
            let t = (reach / length).min(0.3);
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        };
        points = (0..n)
            .flat_map(|i| {
                let p = points[i];
                if !closed && (i == 0 || i == n - 1) {
                    return [Some(p), None];
                }
                [Some(toward(p, points[(i + n - 1) % n])), Some(toward(p, points[(i + 1) % n]))]
            })
            .flatten()
            .collect();
    }
    points
}

/// RGBA8, straight alpha: light grey cloth with a darker rim and seams, like the game's own item icons.
fn draw(shape: &Shape) -> Vec<u8> {
    let mut polygon = shape.outline.to_vec();
    if shape.mirrored {
        polygon.extend(shape.outline.iter().rev().filter(|p| p.0 != 50.0).map(|p| (100.0 - p.0, p.1)));
    }
    let polygon = rounded(&polygon, true);
    let lines: Vec<Vec<Point>> = shape.lines.iter().map(|l| rounded(l, false)).collect();
    let unit = 100.0 / SIZE as f32;
    // How much of a pixel lies within `reach` of something `distance` away.
    let cover = |distance: f32, reach: f32| ((reach - distance) / unit + 0.5).clamp(0.0, 1.0);
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = ((x as f32 + 0.5) * unit, (y as f32 + 0.5) * unit);
            let edge = signed_distance(p, &polygon);
            let seam = lines
                .iter()
                .flat_map(|l| l.windows(2))
                .map(|w| distance_to_segment(p, w[0], w[1]))
                .fold(f32::MAX, f32::min);
            let cloth = 214.0 - 0.45 * p.1 - 0.15 * p.0;
            let glass = shape.glass && lines.iter().any(|l| signed_distance(p, l) < 0.0);
            let dark = cover(edge.abs(), 1.0).max(if glass { 0.85 } else { 0.8 * cover(seam, 0.7) });
            let grey = (cloth + (92.0 - cloth) * dark) as u8;
            pixels.extend([grey, grey, grey, (cover(edge, 1.0) * 255.0) as u8]);
        }
    }
    pixels
}

static DRAWN: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
static KEYS: [AtomicU64; SHAPES.len()] = [const { AtomicU64::new(0) }; SHAPES.len()];
/// Ticks until the next try; `u32::MAX`: done or given up.
static WAIT: AtomicU32 = AtomicU32::new(0);

/// Draws the icons off the game's threads.
pub(crate) fn start() {
    let _ = std::thread::Builder::new().name("wardrobe-wheel-icons".into()).spawn(|| {
        let _ = DRAWN.set(SHAPES.iter().map(draw).collect());
    });
}

/// The icon of wheel slot `slot`, or None while the game does not have it.
pub(crate) fn key(slot: usize) -> Option<u64> {
    KEYS.get(slot).map(|k| k.load(Relaxed)).filter(|&k| k != 0)
}

/// Hands the drawn icons to the game; on VISE's script tick, where the picture store may be used.
pub(crate) fn tick() {
    static TRIES: AtomicU32 = AtomicU32::new(0);
    const NAMES: [&CStr; SHAPES.len()] = [
        c"wardrobe_wheel_top",
        c"wardrobe_wheel_bra",
        c"wardrobe_wheel_bottoms",
        c"wardrobe_wheel_underwear",
        c"wardrobe_wheel_shoes",
        c"wardrobe_wheel_accessories",
        c"wardrobe_wheel_jackets",
        c"wardrobe_wheel_record",
    ];
    match WAIT.load(Relaxed) {
        u32::MAX => return,
        0 => {}
        n => return WAIT.store(n - 1, Relaxed),
    }
    let Some(drawn) = DRAWN.get() else { return };
    let mut status = None;
    for ((name, pixels), slot) in NAMES.iter().zip(drawn).zip(&KEYS) {
        if slot.load(Relaxed) == 0 {
            match crate::gameui::picture(name, SIZE as u32, pixels) {
                Ok(key) => slot.store(key, Relaxed),
                Err(e) => {
                    status = Some(e);
                    break;
                }
            }
        }
    }
    if status.is_none() {
        log(format!("{} icons ready", ms()));
        return WAIT.store(u32::MAX, Relaxed);
    }
    // The picture store may not be up yet.
    if TRIES.fetch_add(1, Relaxed) >= 30 {
        log(format!("{} no icons of our own, the stock one stays (status {status:?})", ms()));
        return WAIT.store(u32::MAX, Relaxed);
    }
    WAIT.store(60, Relaxed);
}
