//! What it costs to shape a new screen of a character grid (issue 650).
//!
//! It draws nothing and needs no GPU: it fills the row cache, as a frame
//! does before it prepares the text. It counts the allocations and takes the
//! lowest time of many short runs.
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
fn screen(
    (columns, rows): (usize, usize),
    seed: usize,
    chinese: Chinese,
    family: &FontFamily,
) -> CellGrid {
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
    CellGrid::new(columns as u32, rows as u32, cells)
        .unwrap()
        .font_family(family.clone())
        .ligatures(false)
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
    drop(cached_grid_rows(
        &mut text,
        &[screen(size, 0, Chinese::All, &family)],
    ));

    println!("screen {columns}x{rows}, lowest of {RUNS} runs, font {file}");
    for (name, chinese) in [
        ("ASCII", Chinese::None),
        ("first half Chinese", Chinese::FirstHalf),
        ("each second Chinese", Chinese::EachSecond),
        ("all Chinese", Chinese::All),
    ] {
        let mut best = f64::MAX;
        let (mut allocations, mut bytes, mut kept) = (0, 0, 0);
        for run in 0..RUNS {
            let grid = [screen(size, 1 + run, chinese, &family)];
            let before = (ALLOCATIONS.load(Relaxed), BYTES.load(Relaxed));
            let start = Instant::now();
            let (held, cache) = cached_grid_rows(&mut text, &grid);
            let time = start.elapsed().as_secs_f64() * 1000.;
            if run == 0 {
                allocations = ALLOCATIONS.load(Relaxed) - before.0;
                bytes = BYTES.load(Relaxed) - before.1;
                kept = held;
            }
            best = best.min(time);
            drop(cache);
        }
        println!(
            "{name:>19}: {best:6.2} ms, {allocations:6} allocations ({:5.1} MB), {:5.0} KB kept",
            bytes as f64 / 1e6,
            kept as f64 / 1e3,
        );
    }
}
