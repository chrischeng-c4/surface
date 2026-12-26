//! The bytes that the cache of shaped grid rows counts are the bytes that the
//! allocator gives back when the cache is dropped. A binary of its own,
//! because it replaces the allocator.
#![cfg(feature = "bundled-fonts")]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell as Counter,
};

use surface::{Cell, CellFlags, CellGrid, Color};
use surface_wgpu::{cached_grid_rows, TextSystem};

/// The count may differ from the allocator by this share.
const ALLOWED_DIFFERENCE: f64 = 0.05;

thread_local! {
    static LIVE: Counter<isize> = const { Counter::new(0) };
}

struct Counting;

fn add(bytes: isize) {
    let _ = LIVE.try_with(|live| live.set(live.get() + bytes));
}

// SAFETY: every call goes to the system allocator with the same arguments.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        add(-(layout.size() as isize));
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        add(size as isize - layout.size() as isize);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Rows of `line` with a color for each word and a number of their own.
fn screen(line: &str, seed: usize) -> CellGrid {
    const COLUMNS: usize = 120;
    let mut cells = Vec::new();
    for row in 0..40 {
        let mut drawn = Vec::new();
        let text = format!("{seed}.{row} {}", line.repeat(20));
        for (word, part) in text.split_inclusive(' ').enumerate() {
            let color = Color::rgb((word * 53 % 200) as u8 + 40, 200, 90);
            for c in part.chars() {
                let mut cell = Cell::new(c, color, Color::TRANSPARENT);
                if c >= '\u{2E80}' {
                    cell.flags = CellFlags::WIDE;
                    drawn.push(cell);
                    drawn.push(Cell::EMPTY);
                } else {
                    drawn.push(cell);
                }
            }
        }
        drawn.resize(COLUMNS, Cell::EMPTY);
        cells.extend(drawn);
    }
    CellGrid::new(COLUMNS as u32, 40, cells).unwrap()
}

#[test]
fn the_count_of_the_row_cache_is_what_the_allocator_holds() {
    let mut text = TextSystem::default();
    // Digits are one run in the bundled face. Letters are one run each.
    for line in [
        "0123456789 ",
        "cargo build surface ",
        "中文 cargo 終端機 let ",
    ] {
        let grids: Vec<CellGrid> = (0..4).map(|seed| screen(line, seed)).collect();
        // The caches of the fonts are full after the first time.
        drop(cached_grid_rows(&mut text, &grids));
        check(&mut text, line, &grids);
    }
    // Thousands of characters that are all different: the shared pieces and
    // their table are a large share.
    let cells: Vec<Cell> = (0..4000)
        .flat_map(|at| {
            let character = char::from_u32(0x4e00 + at).unwrap();
            let color = Color::rgb((at % 256) as u8, (at / 256) as u8, 90);
            let wide = Cell::new(character, color, Color::TRANSPARENT).flags(CellFlags::WIDE);
            [wide, Cell::EMPTY]
        })
        .collect();
    let grids = [CellGrid::new(80, 100, cells).unwrap()];
    drop(cached_grid_rows(&mut text, &grids));
    check(&mut text, "distinct characters", &grids);
    // Many rows of one glyph each: the table of the cache is a large share.
    let cells: Vec<Cell> = (0..4000)
        .map(|row| {
            let color = Color::rgb((row % 256) as u8, (row / 256) as u8, 90);
            Cell::new('7', color, Color::TRANSPARENT)
        })
        .collect();
    check(
        &mut text,
        "short rows",
        &[CellGrid::new(1, 4000, cells).unwrap()],
    );
}

/// The count of the cache for `grids` against what dropping it gives back.
fn check(text: &mut TextSystem, name: &str, grids: &[CellGrid]) {
    let (counted, rows) = cached_grid_rows(text, grids);
    let before = LIVE.get();
    drop(rows);
    let held = (before - LIVE.get()) as f64;
    let difference = (counted as f64 - held).abs() / held;
    println!("{name:?}: counted {counted}, held {held}, difference {difference:.4}");
    assert!(
        difference <= ALLOWED_DIFFERENCE,
        "{name:?}: counted {counted}, held {held}"
    );
}
