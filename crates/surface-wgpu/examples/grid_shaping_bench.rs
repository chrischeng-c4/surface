//! What it costs to shape a new screen of a character grid (issue 650).
//!
//! It draws nothing and needs no GPU: it fills the row cache, as a frame
//! does before it prepares the text. It counts the allocations and takes the
//! lowest time of many short runs.
//!
//! Three frames are measured: a first screen; a second screen with the words
//! of the first in other places, so the same characters in other rows; and
//! the first screen scrolled up by one row. The time of the second and the
//! third is the time of two frames less the time of the first.
//!
//! `cargo run --release -p surface-wgpu --example grid_shaping_bench -- \
//! [font file [family [columns rows]]]`

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Instant,
};

use surface::{Cell, CellFlags, CellGrid, Color, FontFamily};
use surface_wgpu::{cached_grid_rows, TextSystem};

const RUNS: usize = 15;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

struct Counting;

fn add(bytes: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    BYTES.fetch_add(bytes as u64, Relaxed);
}

// SAFETY: every call goes to the system allocator with the same arguments.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        add(size);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Which words of a row are three Chinese characters. The others are six hex
/// digits.
#[derive(Clone, Copy)]
enum Chinese {
    None,
    /// The first half of the row, as in the first screen that Rusterm
    /// measured (rusterm issue 321).
    FirstHalf,
    /// Each second word, as in the second one.
    EachSecond,
    All,
}

/// Words of 7 columns, each with a color of its own.
fn screen((columns, rows): (usize, usize), seed: usize, chinese: Chinese) -> Vec<Cell> {
    let mut x = seed as u32 * 7919 + 1;
    let mut cells = Vec::new();
    for _ in 0..rows {
        let mut row = Vec::new();
        for word in 0..columns / 7 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let color = Color::rgb(
                (x >> 24) as u8 | 64,
                (x >> 16) as u8 | 64,
                (x >> 8) as u8 | 64,
            );
            let wide = match chinese {
                Chinese::None => false,
                Chinese::FirstHalf => word < columns / 14,
                Chinese::EachSecond => word % 2 == 0,
                Chinese::All => true,
            };
            if wide {
                for by in [8, 12, 16] {
                    let c = char::from_u32(0x4e00 + (x >> by) % 3000).unwrap();
                    row.push(Cell::new(c, color, Color::TRANSPARENT).flags(CellFlags::WIDE));
                    row.push(Cell::new(' ', color, Color::TRANSPARENT));
                }
            } else {
                let hex = format!("{:06x}", x >> 8);
                row.extend(hex.chars().map(|c| Cell::new(c, color, Color::TRANSPARENT)));
            }
            row.push(Cell::EMPTY);
        }
        row.resize(columns, Cell::EMPTY);
        cells.extend(row);
    }
    cells
}

fn grid((columns, rows): (usize, usize), cells: Vec<Cell>, family: &FontFamily) -> CellGrid {
    CellGrid::new(columns as u32, rows as u32, cells)
        .unwrap()
        .font_family(family.clone())
        .ligatures(false)
}

/// The words of `cells`, each moved 5 places on.
fn moved((columns, _): (usize, usize), cells: &[Cell]) -> Vec<Cell> {
    let mut words: Vec<Vec<Cell>> = cells
        .chunks(columns)
        .flat_map(|row| row.chunks_exact(7).map(<[Cell]>::to_vec))
        .collect();
    words.rotate_left(5);
    words
        .chunks(columns / 7)
        .flat_map(|row| {
            let mut row = row.concat();
            row.resize(columns, Cell::EMPTY);
            row
        })
        .collect()
}

/// `cells` without its first row, and `new` below.
fn scrolled((columns, _): (usize, usize), cells: &[Cell], new: &[Cell]) -> Vec<Cell> {
    [&cells[columns..], &new[..columns]].concat()
}

/// The time in ms and the held bytes of the frames of `grids`.
fn measure(text: &mut TextSystem, grids: &[CellGrid]) -> (f64, usize) {
    let start = Instant::now();
    let (held, cache) = cached_grid_rows(text, grids);
    let time = start.elapsed().as_secs_f64() * 1000.;
    drop(cache);
    (time, held)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let file = args
        .next()
        .unwrap_or_else(|| "/System/Library/Fonts/Menlo.ttc".to_owned());
    let family = FontFamily::Named(args.next().unwrap_or_else(|| "Menlo".to_owned()));
    let mut number = |default| {
        args.next()
            .map_or(default, |n| n.parse().expect("a number"))
    };
    let size = (number(200), number(60));
    let (columns, rows) = size;
    let mut text = TextSystem::default();
    text.add_font_file(&file).expect("font file");

    // Faces, shape plans and font matches are loaded once.
    let warm = grid(size, screen(size, 0, Chinese::All), &family);
    drop(cached_grid_rows(&mut text, &[warm]));

    println!("screen {columns}x{rows}, lowest of {RUNS} runs, font {file}");
    for (name, chinese) in [
        ("ASCII", Chinese::None),
        ("first half Chinese", Chinese::FirstHalf),
        ("each second Chinese", Chinese::EachSecond),
        ("all Chinese", Chinese::All),
    ] {
        // First screen, then with a second screen, then with one scroll.
        let mut best = [f64::MAX; 3];
        let mut held = [0; 3];
        let (mut allocations, mut bytes) = (0, 0);
        for run in 0..RUNS {
            let first = screen(size, 1 + run, chinese);
            let second = moved(size, &first);
            let scroll = scrolled(size, &first, &screen(size, 1000 + run, chinese));
            let first = grid(size, first, &family);
            let frames = [
                vec![first.clone()],
                vec![first.clone(), grid(size, second, &family)],
                vec![first, grid(size, scroll, &family)],
            ];
            for (at, grids) in frames.iter().enumerate() {
                let before = (ALLOCATIONS.load(Relaxed), BYTES.load(Relaxed));
                let (time, kept) = measure(&mut text, grids);
                if run == 0 && at == 0 {
                    allocations = ALLOCATIONS.load(Relaxed) - before.0;
                    bytes = BYTES.load(Relaxed) - before.1;
                }
                if run == 0 {
                    held[at] = kept;
                }
                best[at] = best[at].min(time);
            }
        }
        println!(
            "{name:>19}: {:6.2} ms first, {:6.2} ms second, {:5.2} ms scroll; \
             {allocations:6} allocations ({:5.1} MB); {:5.0} KB kept, {:5.0} KB with the second",
            best[0],
            best[1] - best[0],
            best[2] - best[0],
            bytes as f64 / 1e6,
            held[0] as f64 / 1e3,
            held[1] as f64 / 1e3,
        );
    }
}
