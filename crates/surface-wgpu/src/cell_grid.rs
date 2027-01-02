//! Row shaping, the row cache and quad geometry for a character grid.
//!
//! Box-drawing and block characters are not shaped: `cell_shapes` turns them
//! into quads, and their columns are blank in the row's text.
//!
//! A row of cells is shaped as one run when its glyphs land on the cell
//! columns, as they do with a monospace face. Otherwise the row is split
//! and each part starts at its own column. Shaped rows are kept by content,
//! so a frame only shapes the rows that changed. The cache has a limit in
//! bytes: see "Shaped grid rows" in `docs/architecture.md`.

use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    hash::{Hash, Hasher},
    ops::Range,
    sync::Arc,
};

use glyphon::{
    cosmic_text::{BufferLine, LayoutLine, LineEnding, Wrap},
    Buffer, Metrics, TextArea, TextBounds,
};
use surface::{
    CellCursorShape, CellFlags, CellGrid, CellGridPaint, CellMetrics, Color, FontFamily,
    TextMeasurer, TextStyle,
};

use crate::{cell_shapes, TextSystem};

/// The farthest a glyph may sit from its column, in logical pixels.
const COLUMN_TOLERANCE: f32 = 0.25;
/// The bytes that the cached rows may hold. Over it, the rows that no grid
/// has drawn for the longest time go.
const CACHE_LIMIT_BYTES: usize = 64 << 20;

/// What one column contributes to the glyphs of its row.
#[derive(Clone, PartialEq)]
struct Ink {
    character: char,
    extra: Option<Arc<str>>,
    color: Color,
    bold: bool,
    italic: bool,
    wide: bool,
}

impl Ink {
    const BLANK: Self = Self {
        character: ' ',
        extra: None,
        color: Color::TRANSPARENT,
        bold: false,
        italic: false,
        wide: false,
    };

    fn has_glyph(&self) -> bool {
        self.character != ' '
    }
}

/// A shaped run that starts at a column of its row.
pub(crate) struct Segment {
    pub column: u32,
    pub buffer: Arc<Buffer>,
    /// `Some` for a shared piece.
    shared: Option<Shared>,
}

#[derive(Clone, Copy)]
struct Shared {
    /// The color of the cells: the glyphs of a shared piece carry none.
    color: Color,
    /// The key of the piece in `Pieces`.
    key: u64,
}

impl Segment {
    /// The color of glyphs that carry none of their own.
    pub(crate) fn color(&self) -> Option<Color> {
        self.shared.map(|shared| shared.color)
    }

    /// Where and in which color the renderer draws the segment of a row whose
    /// grid starts at `x` and whose top is `top`.
    pub(crate) fn text_area(
        &self,
        x: f32,
        top: f32,
        cell_width: f32,
        scale: f32,
        bounds: TextBounds,
    ) -> TextArea<'_> {
        let color = self.color().map_or(
            glyphon::Color::rgba(255, 255, 255, 255),
            |Color(r, g, b, a)| glyphon::Color::rgba(r, g, b, a),
        );
        TextArea {
            buffer: &self.buffer,
            left: ((x + self.column as f32 * cell_width) * scale).round(),
            top,
            scale,
            bounds,
            default_color: color,
            custom_glyphs: &[],
        }
    }

    fn own(column: u32, buffer: Buffer) -> Self {
        Self {
            column,
            buffer: Arc::new(buffer),
            shared: None,
        }
    }
}

/// What a buffer behind an `Arc` holds on the heap.
fn buffer_bytes(buffer: &Buffer) -> usize {
    // The `Arc` keeps two counts beside the buffer.
    2 * std::mem::size_of::<usize>() + std::mem::size_of::<Buffer>() + buffer.heap_bytes()
}

/// The bytes of a table with room for `capacity` entries of type `T`.
fn table_bytes<T>(capacity: usize) -> usize {
    // The table has 8 buckets for each 7 entries, and a byte for each bucket.
    capacity * 8 / 7 * (std::mem::size_of::<T>() + 1)
}

/// All that the shape of a piece depends on. The key of a piece is a hash of
/// it, so a hit compares it.
struct Content {
    /// The characters as `run` puts them in the string of the buffer.
    text: Box<str>,
    font_set: u64,
    family: FontFamily,
    font_size: u32,
    line_height: Option<u32>,
    weight: u16,
    /// Ligatures, bold and italic.
    flags: (bool, bool, bool),
}

/// The characters of `inks` as `run` puts them in its string: not the columns
/// that a wide cell covers.
fn characters(inks: &[Ink]) -> impl Iterator<Item = (char, &str)> {
    inks.iter()
        .enumerate()
        .filter(|(at, _)| *at == 0 || !inks[at - 1].wide)
        .map(|(_, ink)| (ink.character, ink.extra.as_deref().unwrap_or_default()))
}

impl Content {
    fn is(
        &self,
        font_set: u64,
        style: &TextStyle,
        flags: (bool, bool, bool),
        inks: &[Ink],
    ) -> bool {
        let text = characters(inks).try_fold(&*self.text, |rest, (character, extra)| {
            rest.strip_prefix(character)?.strip_prefix(extra)
        });
        text == Some("")
            && self.flags == flags
            && self.font_set == font_set
            && self.family == style.family
            && self.font_size == style.font_size.to_bits()
            && self.line_height == style.line_height.map(f32::to_bits)
            && self.weight == style.weight
    }

    fn heap_bytes(&self) -> usize {
        let family = match &self.family {
            FontFamily::Named(name) => name.capacity(),
            FontFamily::Default => 0,
        };
        self.text.len() + family
    }
}

struct Piece {
    content: Content,
    buffer: Arc<Buffer>,
    /// The last frame that shaped a row with the piece.
    used: u64,
    bytes: usize,
}

impl Piece {
    /// Whether the piece may go in this frame: no row holds it, and the
    /// frame did not need it.
    fn unused(&self, frame: u64) -> bool {
        self.used != frame && Arc::strong_count(&self.buffer) == 1
    }
}

/// Shaped characters and clusters that are not ASCII, by content and without
/// color. See "Shared pieces" in `docs/architecture.md`.
#[derive(Default)]
struct Pieces {
    pieces: HashMap<u64, Piece>,
    frame: u64,
    /// The sum of `Piece::bytes`.
    bytes: usize,
    /// The largest capacity `pieces` had.
    table: usize,
    /// Shape every piece for its row, as before pieces were shared.
    #[cfg(test)]
    off: bool,
    /// Give every piece the same key, as a hash collision does.
    #[cfg(test)]
    collide: bool,
}

impl Pieces {
    /// A cache that shares nothing.
    #[cfg(test)]
    fn unshared() -> Self {
        Self {
            off: true,
            ..Self::default()
        }
    }

    fn held_bytes(&self) -> usize {
        self.bytes + table_bytes::<(u64, Piece)>(self.table)
    }

    /// The segment at `column` for one piece.
    fn segment(
        &mut self,
        text: &mut TextSystem,
        style: &TextStyle,
        cell_width: f32,
        ligatures: bool,
        inks: &[Ink],
        column: u32,
    ) -> Segment {
        let look = |ink: &Ink| (ink.color, ink.bold, ink.italic);
        let first = &inks[0];
        let shared = inks
            .iter()
            .filter(|ink| ink.has_glyph())
            .all(|ink| look(ink) == look(first));
        #[cfg(test)]
        let shared = shared && !self.off;
        if !shared {
            let (buffer, _) = run(text, style, cell_width, ligatures, inks, true);
            return Segment::own(column, buffer);
        }
        let font_set = text.font_set;
        let flags = (ligatures, first.bold, first.italic);
        let mut hasher = DefaultHasher::new();
        font_set.hash(&mut hasher);
        style.family.hash(&mut hasher);
        style.font_size.to_bits().hash(&mut hasher);
        style.line_height.map(f32::to_bits).hash(&mut hasher);
        style.weight.hash(&mut hasher);
        flags.hash(&mut hasher);
        for character in characters(inks) {
            character.hash(&mut hasher);
        }
        let key = hasher.finish();
        #[cfg(test)]
        let key = if self.collide { 0 } else { key };
        let bytes = &mut self.bytes;
        let piece = self.pieces.entry(key).or_insert_with(|| {
            let (mut buffer, _) = run(text, style, cell_width, ligatures, inks, false);
            buffer.discard_shaping();
            let content = Content {
                text: characters(inks)
                    .flat_map(|(character, extra)| std::iter::once(character).chain(extra.chars()))
                    .collect::<String>()
                    .into_boxed_str(),
                font_set,
                family: style.family.clone(),
                font_size: style.font_size.to_bits(),
                line_height: style.line_height.map(f32::to_bits),
                weight: style.weight,
                flags,
            };
            let held = buffer_bytes(&buffer) + content.heap_bytes();
            *bytes += held;
            Piece {
                content,
                buffer: Arc::new(buffer),
                used: 0,
                bytes: held,
            }
        });
        if !piece.content.is(font_set, style, flags, inks) {
            // Another piece has the key, so this one is for its row only.
            let (buffer, _) = run(text, style, cell_width, ligatures, inks, true);
            return Segment::own(column, buffer);
        }
        piece.used = self.frame;
        let buffer = piece.buffer.clone();
        self.table = self.table.max(self.pieces.capacity());
        Segment {
            column,
            buffer,
            shared: Some(Shared {
                color: first.color,
                key,
            }),
        }
    }
}

/// The most rows and pieces that `trim` keeps listed as the next to go.
const LISTED: usize = 4096;

struct Row {
    segments: Vec<Segment>,
    /// The last frame that drew the row.
    used: u64,
    /// What the row holds on the heap.
    bytes: usize,
}

/// Per-frame character-grid row cache counters and timings (behind `frame-profile`).
#[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
#[derive(Clone, Debug, Default)]
pub(super) struct RowsProfile {
    pub(super) trim_ns: u64,
    pub(super) prepare_ns: u64,
    pub(super) rows_visible: u64,
    pub(super) rows_hit: u64,
    pub(super) rows_shaped: u64,
    pub(super) rows_evicted: u64,
}

/// Shaped rows by content, shared by every grid the renderer draws.
pub(crate) struct Rows {
    rows: HashMap<u64, Row>,
    frame: u64,
    shaped: u64,
    /// The sum of `Row::bytes`.
    bytes: usize,
    /// The largest capacity `rows` had. A removal can lower
    /// `HashMap::capacity`, and the table never shrinks.
    table: usize,
    limit: usize,
    /// The set of fonts that the rows and the pieces were shaped with.
    font_set: u64,
    pieces: Pieces,
    /// The next to go, the oldest last: when it was needed, whether it is a
    /// piece, and its key. What is not listed was needed later.
    oldest: Vec<(u64, bool, u64)>,
    /// The most entries that `oldest` is built with.
    listed: usize,
    /// The rows and pieces that `trim` has looked at.
    #[cfg(test)]
    looked: u64,
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    profile: RowsProfile,
}

impl Default for Rows {
    fn default() -> Self {
        Self {
            rows: HashMap::new(),
            frame: 0,
            shaped: 0,
            bytes: 0,
            table: 0,
            limit: CACHE_LIMIT_BYTES,
            font_set: 0,
            pieces: Pieces::default(),
            oldest: Vec::new(),
            listed: LISTED,
            #[cfg(test)]
            looked: 0,
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            profile: RowsProfile::default(),
        }
    }
}

impl Rows {
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    pub(super) fn take_profile(&mut self) -> RowsProfile {
        std::mem::take(&mut self.profile)
    }

    pub(crate) fn begin_frame(&mut self) {
        // A frame that failed did not reach `end_frame`.
        self.trim();
        self.frame += 1;
    }

    pub(crate) fn end_frame(&mut self) {
        self.trim();
    }

    /// Over the limit, drop the rows and the unused pieces that were not
    /// needed for the longest time, only as many as needed. A row of the
    /// current frame stays, and so does a piece that a row holds. A piece
    /// whose last row goes is next, before any row that was drawn later.
    fn trim(&mut self) {
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let start = std::time::Instant::now();
        let frame = self.frame;
        let mut excess = self.held_bytes().saturating_sub(self.limit);
        while excess > 0 {
            let Some((used, piece, key)) = self.oldest.pop() else {
                if self.list_oldest() {
                    continue;
                }
                break;
            };
            #[cfg(test)]
            {
                self.looked += 1;
            }
            // An entry that is gone, or was needed again since it was
            // listed, is passed over.
            let freed = if piece {
                let unused = self
                    .pieces
                    .pieces
                    .get(&key)
                    .is_some_and(|piece| piece.used <= used && piece.unused(frame));
                let freed = if unused {
                    self.pieces.pieces.remove(&key).map_or(0, |p| p.bytes)
                } else {
                    0
                };
                self.pieces.bytes -= freed;
                freed
            } else if used != frame && self.rows.get(&key).is_some_and(|row| row.used == used) {
                self.remove_row(key)
            } else {
                0
            };
            excess = excess.saturating_sub(freed);
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.trim_ns += start.elapsed().as_nanos() as u64;
        }
    }

    /// Remove a row and list the pieces that it was the last to hold as the
    /// next to go: they were needed when it was last drawn.
    fn remove_row(&mut self, key: u64) -> usize {
        let Some(row) = self.rows.remove(&key) else {
            return 0;
        };
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.rows_evicted += 1;
        }
        self.bytes -= row.bytes;
        let keys: Vec<u64> = row
            .segments
            .iter()
            .filter_map(|segment| Some(segment.shared?.key))
            .collect();
        drop(row.segments);
        for key in keys {
            let Some(piece) = self.pieces.pieces.get(&key) else {
                continue;
            };
            if piece.unused(self.frame) {
                self.oldest.push((row.used, true, key));
            }
        }
        row.bytes
    }

    /// List the oldest rows and unused pieces that are not of this frame.
    /// `false` when there is none.
    fn list_oldest(&mut self) -> bool {
        let frame = self.frame;
        let rows = self
            .rows
            .iter()
            .filter(|(_, row)| row.used != frame)
            .map(|(key, row)| (row.used, false, *key));
        let pieces = self
            .pieces
            .pieces
            .iter()
            .filter(|(_, piece)| piece.unused(frame))
            .map(|(key, piece)| (piece.used, true, *key));
        let mut all: Vec<_> = rows.chain(pieces).collect();
        #[cfg(test)]
        {
            self.looked += (self.rows.len() + self.pieces.pieces.len()) as u64;
        }
        if all.len() > self.listed {
            all.select_nth_unstable(self.listed);
            all.truncate(self.listed);
        }
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.shrink_to(self.listed);
        self.oldest = all;
        !self.oldest.is_empty()
    }

    /// The number of rows shaped since the renderer was created.
    pub(crate) fn shaped(&self) -> u64 {
        self.shaped
    }

    /// An empty cache with a limit of `limit` bytes.
    #[cfg(test)]
    pub(crate) fn with_limit(limit: usize) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// The bytes that the cached rows, the shared pieces and their tables
    /// hold.
    pub(crate) fn held_bytes(&self) -> usize {
        self.bytes + table_bytes::<(u64, Row)>(self.table) + self.pieces.held_bytes()
    }

    /// The fonts changed: drop the rows and the unused pieces that were shaped
    /// with the old ones, now, not at the limit. The rows of this frame stay,
    /// because keys that this frame has given out must still find them. Their
    /// keys hold the old set of fonts, so a new row never finds them.
    fn change_fonts(&mut self, font_set: u64) {
        let frame = self.frame;
        self.font_set = font_set;
        self.oldest.clear();
        let mut freed = 0;
        self.rows.retain(|_, row| {
            let keep = row.used == frame;
            if !keep {
                freed += row.bytes;
            }
            keep
        });
        self.bytes -= freed;
        let mut freed = 0;
        self.pieces.pieces.retain(|_, piece| {
            let keep = !piece.unused(frame);
            if !keep {
                freed += piece.bytes;
            }
            keep
        });
        self.pieces.bytes -= freed;
    }

    /// Shape one row if it is not cached. Returns its key, or `None` for a
    /// row without glyphs.
    pub(crate) fn prepare(
        &mut self,
        text: &mut TextSystem,
        style: &TextStyle,
        cell_width: f32,
        grid: &CellGrid,
        row: u32,
    ) -> Option<u64> {
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let start = std::time::Instant::now();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.rows_visible += 1;
        }
        let inks = inks(grid, row);
        let Some(last) = inks.iter().rposition(Ink::has_glyph) else {
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            {
                self.profile.prepare_ns += start.elapsed().as_nanos() as u64;
            }
            return None;
        };
        let inks = &inks[..=last];
        let ligatures = grid.ligatures_enabled();
        if self.font_set != text.font_set {
            self.change_fonts(text.font_set);
        }
        let key = key(inks, style, cell_width, ligatures, text.font_set);
        let frame = self.frame;
        self.pieces.frame = frame;
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let mut shaped_now = false;
        let entry = self.rows.entry(key).or_insert_with(|| {
            self.shaped += 1;
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            {
                shaped_now = true;
            }
            let mut segments = Vec::new();
            shape(
                text,
                &mut self.pieces,
                style,
                cell_width,
                ligatures,
                inks,
                0,
                &mut segments,
            );
            for segment in &mut segments {
                // A shared piece was made small when it was shaped, and the
                // cache of pieces holds it too.
                if let Some(buffer) = Arc::get_mut(&mut segment.buffer) {
                    buffer.discard_shaping();
                }
            }
            segments.shrink_to_fit();
            let bytes = segments.capacity() * std::mem::size_of::<Segment>()
                + segments
                    .iter()
                    .filter(|segment| segment.shared.is_none())
                    .map(|segment| buffer_bytes(&segment.buffer))
                    .sum::<usize>();
            self.bytes += bytes;
            Row {
                segments,
                used: 0,
                bytes,
            }
        });
        entry.used = frame;
        self.table = self.table.max(self.rows.capacity());
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            if shaped_now {
                self.profile.rows_shaped += 1;
            } else {
                self.profile.rows_hit += 1;
            }
            self.profile.prepare_ns += start.elapsed().as_nanos() as u64;
        }
        Some(key)
    }

    pub(crate) fn segments(&self, key: u64) -> &[Segment] {
        self.rows.get(&key).map_or(&[], |row| &row.segments)
    }
}

/// For `tests/grid_cache_bytes.rs`, not part of the API: draw each grid in a
/// frame of its own into one cache. Returns the bytes that the cache counts
/// and the cache.
#[doc(hidden)]
pub fn cached_grid_rows(
    text: &mut TextSystem,
    grids: &[CellGrid],
) -> (usize, Box<dyn std::any::Any>) {
    let mut rows = Rows::default();
    for grid in grids {
        let (style, cell) = metrics(text, grid);
        rows.begin_frame();
        for row in 0..grid.rows() {
            rows.prepare(text, &style, cell.width, grid, row);
        }
        rows.end_frame();
    }
    (rows.held_bytes(), Box::new(rows))
}

fn inks(grid: &CellGrid, row: u32) -> Vec<Ink> {
    let block = grid
        .cursor_state()
        .filter(|cursor| cursor.row == row && cursor.shape == CellCursorShape::Block);
    let mut covered = false;
    grid.row(row)
        .iter()
        .enumerate()
        .map(|(column, cell)| {
            if std::mem::take(&mut covered) {
                return Ink::BLANK;
            }
            // A wide cell covers the next column even when it draws nothing,
            // as `CellGrid::text` reads it.
            let wide = cell.flags.contains(CellFlags::WIDE);
            covered = wide;
            if !cell.has_glyph()
                || cell.character.is_control()
                || cell_shapes::is_shape(cell.character)
            {
                return Ink::BLANK;
            }
            let color = match block {
                Some(cursor) if cursor.column as usize == column => cursor.text_color,
                _ => cell.drawn_colors().0,
            };
            Ink {
                character: cell.character,
                extra: cell.extra().map(Arc::from),
                color,
                bold: cell.flags.contains(CellFlags::BOLD),
                italic: cell.flags.contains(CellFlags::ITALIC),
                wide,
            }
        })
        .collect()
}

fn key(inks: &[Ink], style: &TextStyle, cell_width: f32, ligatures: bool, font_set: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    font_set.hash(&mut hasher);
    style.family.hash(&mut hasher);
    style.font_size.to_bits().hash(&mut hasher);
    style.line_height.map(f32::to_bits).hash(&mut hasher);
    style.weight.hash(&mut hasher);
    cell_width.to_bits().hash(&mut hasher);
    ligatures.hash(&mut hasher);
    for ink in inks {
        ink.character.hash(&mut hasher);
        ink.extra.hash(&mut hasher);
        let Color(r, g, b, a) = ink.color;
        [r, g, b, a].hash(&mut hasher);
        (ink.bold, ink.italic, ink.wide).hash(&mut hasher);
    }
    hasher.finish()
}

/// Build a laid-out `Buffer` directly for a run of printable ASCII
/// (`0x20..=0x7E`) cells when every face it uses is a cached uniform-advance
/// face with no shaping table that can affect printable ASCII.
fn ascii_run(
    text: &mut TextSystem,
    style: &TextStyle,
    cell_width: f32,
    ligatures: bool,
    inks: &[Ink],
    colored: bool,
) -> Option<Buffer> {
    if inks.is_empty() {
        return None;
    }
    let style_idx = |bold: bool, italic: bool| (usize::from(bold) << 1) | usize::from(italic);
    let mut used = [false; 4];
    let mut cur_bold = inks[0].bold;
    let mut cur_italic = inks[0].italic;
    for ink in inks {
        if !ink.character.is_ascii()
            || !(0x20..=0x7E).contains(&(ink.character as u32))
            || ink.extra.is_some()
            || ink.wide
        {
            return None;
        }
        if ink.has_glyph() {
            cur_bold = ink.bold;
            cur_italic = ink.italic;
        }
        used[style_idx(cur_bold, cur_italic)] = true;
    }
    // Check alignment and gather owned copies of only the style faces used.
    let mut faces = [None, None, None, None];
    for (idx, is_used) in used.into_iter().enumerate() {
        if is_used {
            let bold = (idx & 2) != 0;
            let italic = (idx & 1) != 0;
            let (face, flags) = text.ascii_face(style, bold, italic, ligatures)?;
            faces[idx] = Some((face.clone(), flags));
        }
    }
    let font_size = style.font_size;
    let mut string = String::with_capacity(inks.len());
    let mut glyphs = Vec::with_capacity(inks.len());
    let mut x = 0.0_f32;
    let mut max_ascent = 0.0_f32;
    let mut max_descent = 0.0_f32;
    let mut cur_color = inks[0].color;
    let mut cur_bold = inks[0].bold;
    let mut cur_italic = inks[0].italic;
    for (column, ink) in inks.iter().enumerate() {
        if ink.has_glyph() {
            cur_color = ink.color;
            cur_bold = ink.bold;
            cur_italic = ink.italic;
        }
        if (x - column as f32 * cell_width).abs() > COLUMN_TOLERANCE {
            return None;
        }
        let Some((face, flags)) = &faces[style_idx(cur_bold, cur_italic)] else {
            return None;
        };
        let start = string.len();
        string.push(ink.character);
        let x_advance = font_size * face.x_advance;
        let mut glyph = face.template.clone();
        glyph.start = start;
        glyph.end = start + 1;
        glyph.font_size = font_size;
        glyph.glyph_id = face.glyph_ids[(ink.character as usize) - 0x20];
        glyph.x = x;
        glyph.w = x_advance;
        glyph.color_opt = colored.then_some(glyphon::Color::rgba(
            cur_color.0,
            cur_color.1,
            cur_color.2,
            cur_color.3,
        ));
        glyph.cache_key_flags = *flags;
        glyphs.push(glyph);
        x += x_advance;
        max_ascent = max_ascent.max(font_size * face.ascent);
        max_descent = max_descent.max(font_size * face.descent);
    }
    let line = BufferLine::new_laid_out(
        string,
        LineEnding::default(),
        false,
        None,
        vec![LayoutLine {
            w: x,
            max_ascent,
            max_descent,
            line_height_opt: None,
            glyphs,
        }],
    );
    Some(Buffer::from_laid_out_lines(
        Metrics::new(font_size, crate::text::usable_line_height(style)),
        None,
        Wrap::None,
        vec![line],
    ))
}

/// Shape `inks` as one run. The flag says whether every glyph starts at
/// its column.
fn run(
    text: &mut TextSystem,
    style: &TextStyle,
    cell_width: f32,
    ligatures: bool,
    inks: &[Ink],
    // Without color, the buffer takes the color it is drawn with.
    colored: bool,
) -> (Buffer, bool) {
    if let Some(buffer) = ascii_run(text, style, cell_width, ligatures, inks, colored) {
        return (buffer, true);
    }
    let mut string = String::new();
    // The byte offset and the column of each character.
    let mut columns = Vec::with_capacity(inks.len());
    let mut spans: Vec<(Range<usize>, Color, bool, bool)> = Vec::new();
    for (column, ink) in inks.iter().enumerate() {
        if column > 0 && inks[column - 1].wide {
            continue;
        }
        let start = string.len();
        columns.push((start, column));
        string.push(ink.character);
        if let Some(extra) = &ink.extra {
            string.push_str(extra);
        }
        match spans.last_mut() {
            // A blank has no ink of its own.
            Some((range, color, bold, italic))
                if !ink.has_glyph()
                    || (*color == ink.color && *bold == ink.bold && *italic == ink.italic) =>
            {
                range.end = string.len();
            }
            _ => spans.push((start..string.len(), ink.color, ink.bold, ink.italic)),
        }
    }
    let spans: Vec<(&str, Option<Color>, bool, bool)> = spans
        .iter()
        .map(|(range, color, bold, italic)| {
            let color = colored.then_some(*color);
            (&string[range.clone()], color, *bold, *italic)
        })
        .collect();
    let buffer = text.cell_run(style, ligatures, &spans);
    let mut lines = 0;
    let mut aligned = true;
    for line in buffer.layout_runs() {
        lines += 1;
        for glyph in line.glyphs {
            let Ok(index) = columns.binary_search_by_key(&glyph.start, |(start, _)| *start) else {
                continue;
            };
            let expected = columns[index].1 as f32 * cell_width;
            aligned &= (glyph.x - expected).abs() <= COLUMN_TOLERANCE;
        }
    }
    (buffer, aligned && lines <= 1)
}

#[allow(clippy::too_many_arguments)]
fn shape(
    text: &mut TextSystem,
    pieces: &mut Pieces,
    style: &TextStyle,
    cell_width: f32,
    ligatures: bool,
    inks: &[Ink],
    column: u32,
    out: &mut Vec<Segment>,
) {
    let Some(first) = inks.iter().position(Ink::has_glyph) else {
        return;
    };
    let last = inks.iter().rposition(Ink::has_glyph).unwrap_or(first);
    let inks = &inks[first..=last];
    let column = column + first as u32;
    if let Some(at) = probe_at(inks) {
        // The split takes the same piece from the cache.
        let end = (at + 2).min(inks.len());
        let at_column = column + at as u32;
        let probe = pieces.segment(
            text,
            style,
            cell_width,
            ligatures,
            &inks[at..end],
            at_column,
        );
        if misses_two_cells(&probe.buffer, cell_width) {
            split(
                text, pieces, style, cell_width, ligatures, inks, column, out,
            );
            return;
        }
    }
    let (buffer, aligned) = run(text, style, cell_width, ligatures, inks, true);
    if aligned || inks.len() == 1 {
        out.push(Segment::own(column, buffer));
        return;
    }
    split(
        text, pieces, style, cell_width, ligatures, inks, column, out,
    );
}

/// An ideograph of the two large Han blocks. In a row it is a word of its
/// own next to another one or next to an ASCII letter or digit.
fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}')
}

/// A character of a right-to-left script, or a control of the direction.
fn may_reorder(c: char) -> bool {
    matches!(c,
        '\u{0590}'..='\u{08FF}'
        | '\u{200E}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}'
        | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFF}'
        | '\u{10800}'..='\u{10FFF}'
        | '\u{1E800}'..='\u{1EFFF}')
}

/// The Han character whose width alone can prove that `inks` cannot be one
/// run. See "Splitting at once" in `docs/architecture.md`.
fn probe_at(inks: &[Ink]) -> Option<usize> {
    let reorders = |ink: &Ink| {
        may_reorder(ink.character)
            || ink
                .extra
                .as_deref()
                .is_some_and(|extra| extra.chars().any(may_reorder))
    };
    let at = (0..inks.len()).find(|&at| {
        let ink = &inks[at];
        if !(is_han(ink.character) && ink.wide && !ink.italic && ink.extra.is_none()) {
            return false;
        }
        // Each side is judged by its nearest glyph. A blank has no extra.
        let blank = |ink: &&Ink| !ink.has_glyph();
        let ends_a_word = |ink: &Ink| {
            ink.extra.is_none() && (is_han(ink.character) || ink.character.is_ascii_alphanumeric())
        };
        let left = inks[..at].iter().rev().find(|ink| !blank(ink));
        let right = inks[at + 1..].iter().find(|ink| !blank(ink));
        left.is_none_or(ends_a_word) && right.is_some_and(ends_a_word)
    })?;
    (!inks.iter().any(reorders)).then_some(at)
}

/// Whether the one wide character in `buffer` is so far from two cells wide
/// that whatever follows it in a row is off its column.
fn misses_two_cells(buffer: &Buffer, cell_width: f32) -> bool {
    let mut glyphs = buffer.layout_runs().flat_map(|line| line.glyphs).peekable();
    // Without a font nothing is drawn, and nothing is off its column.
    if glyphs.peek().is_none() {
        return false;
    }
    let width: f32 = glyphs.map(|glyph| glyph.w).sum();
    // The character may start off its column by up to the tolerance. The
    // last term is room for the rounding of the positions in a row.
    (width - 2. * cell_width).abs() > 2. * COLUMN_TOLERANCE + 0.01
}

/// Shape a row that cannot be one run: each part starts at its own column.
/// `inks` starts and ends with a glyph and starts at `column`.
#[allow(clippy::too_many_arguments)]
fn split(
    text: &mut TextSystem,
    pieces: &mut Pieces,
    style: &TextStyle,
    cell_width: f32,
    ligatures: bool,
    inks: &[Ink],
    column: u32,
    out: &mut Vec<Segment>,
) {
    let ascii = |ink: &Ink| ink.character.is_ascii() && ink.extra.is_none();
    if inks.iter().all(ascii) {
        // A proportional face: give every character its own cell.
        for (offset, ink) in inks.iter().enumerate().filter(|(_, ink)| ink.has_glyph()) {
            let (buffer, _) = run(
                text,
                style,
                cell_width,
                ligatures,
                std::slice::from_ref(ink),
                true,
            );
            out.push(Segment::own(column + offset as u32, buffer));
        }
        return;
    }
    // A fallback face drew some characters. Keep the runs that the grid's
    // own face can draw, and anchor every other character (or multi-cell
    // emoji cluster such as ZWJ sequences, regional-indicator flags, or
    // skin-tone modifiers) at its starting column.
    let mut start = 0;
    while start < inks.len() {
        if ascii(&inks[start]) {
            let end = inks[start..]
                .iter()
                .position(|ink| !ascii(ink))
                .map_or(inks.len(), |offset| start + offset);
            shape(
                text,
                pieces,
                style,
                cell_width,
                ligatures,
                &inks[start..end],
                column + start as u32,
                out,
            );
            start = end;
        } else {
            let mut end = (start + if inks[start].wide { 2 } else { 1 }).min(inks.len());
            let mut last_idx = start;
            // Keep Regional Indicator flag pairs (e.g. 🇹🇼) together in one run.
            if matches!(inks[start].character, '\u{1F1E6}'..='\u{1F1FF}')
                && end < inks.len()
                && matches!(inks[end].character, '\u{1F1E6}'..='\u{1F1FF}')
            {
                last_idx = end;
                end = (end + if inks[end].wide { 2 } else { 1 }).min(inks.len());
            }
            // Keep ZWJ chains (e.g. 👨‍💻) and trailing emoji skin-tone modifiers together.
            while end < inks.len() {
                let ends_with_zwj = inks[last_idx]
                    .extra
                    .as_deref()
                    .is_some_and(|extra| extra.ends_with('\u{200D}'));
                let next_is_skin_tone = matches!(inks[end].character, '\u{1F3FB}'..='\u{1F3FF}');
                if (ends_with_zwj || next_is_skin_tone) && inks[end].has_glyph() {
                    last_idx = end;
                    end = (end + if inks[end].wide { 2 } else { 1 }).min(inks.len());
                } else {
                    break;
                }
            }
            out.push(pieces.segment(
                text,
                style,
                cell_width,
                ligatures,
                &inks[start..end],
                column + start as u32,
            ));
            start = end;
        }
    }
}

/// The cell size the renderer draws `grid` with.
pub(crate) fn metrics(text: &mut TextSystem, grid: &CellGrid) -> (TextStyle, CellMetrics) {
    let style = grid.text_style();
    let cell = text.cell_metrics(&style);
    (style, cell)
}

/// The rows that intersect the visible part of the grid.
pub(crate) fn visible_rows(paint: &CellGridPaint, cell: CellMetrics) -> Range<u32> {
    let rows = paint.grid().rows();
    let clip = paint.clip();
    let top = paint.rect().y;
    if cell.height <= 0. || !cell.height.is_finite() {
        return 0..0;
    }
    let first = ((clip.y - top) / cell.height).floor().max(0.) as u32;
    let end = ((clip.y + clip.height - top) / cell.height).ceil().max(0.) as u32;
    first.min(rows)..end.min(rows)
}

/// A piece of paint with edges on physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Quad {
    /// Left, top, right and bottom in physical pixels.
    pub edges: [f32; 4],
    pub color: Color,
    pub kind: Kind,
}

/// How a quad covers its edges.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    /// Every pixel inside the edges, with no soft border.
    Fill,
    /// An outline of this width inside the edges.
    Outline(f32),
    /// The part inside the edges of a rounded outline around `frame`.
    Arc {
        frame: [f32; 4],
        radius: f32,
        width: f32,
    },
    /// A slanted line of `width`, cut to a convex polygon. Each point has
    /// its distance from one side of the line.
    Line {
        points: Vec<([f32; 2], f32)>,
        width: f32,
    },
}

/// Where a strikethrough runs, in logical pixels from the top of a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strike {
    /// The baseline of the grid's face.
    pub baseline: f32,
    /// How far the middle of a lowercase letter is above the baseline.
    pub rise: f32,
}

/// The rectangles under and over the glyphs of the visible rows.
/// Backgrounds, a block cursor and then the box and block shapes are under.
/// Underlines, strikethroughs and the other cursor shapes are over.
/// Neighboring cells with one color share a background or a line.
pub(crate) fn quads(
    paint: &CellGridPaint,
    cell: CellMetrics,
    scale: f32,
    rows: Range<u32>,
    strike: Strike,
) -> (Vec<Quad>, Vec<Quad>) {
    let grid = paint.grid();
    let rect = paint.rect();
    let x = |column: u32| ((rect.x + column as f32 * cell.width) * scale).round();
    let y = |row: u32| ((rect.y + row as f32 * cell.height) * scale).round();
    let thin = scale.round().max(1.);
    let mut under = Vec::new();
    let mut shapes = Vec::new();
    let mut over = Vec::new();
    let fill_quad = |edges, color| Quad {
        edges,
        color,
        kind: Kind::Fill,
    };
    for row in rows {
        let cells = grid.row(row);
        let (top, bottom) = (y(row), y(row + 1));
        let line = (top + (bottom - top) * 0.88).round().min(bottom - thin);
        let middle = top + (strike.baseline * scale).round() - strike.rise * scale;
        let struck = (middle - thin / 2.)
            .round()
            .clamp(top, (bottom - thin).max(top));
        let block = grid
            .cursor_state()
            .filter(|cursor| cursor.row == row && cursor.shape == CellCursorShape::Block);
        // The drawn foreground of a column, as `inks` picks it.
        let ink = |column: u32| match block {
            Some(cursor) if cursor.column == column => cursor.text_color,
            _ => cells[column as usize].drawn_colors().0,
        };
        let mut fill: Option<(u32, Color)> = None;
        let mut rule: Option<(u32, Color)> = None;
        let mut through: Option<(u32, Color)> = None;
        // The strikethrough color of a wide cell, for the column it covers.
        let mut covered: Option<Option<Color>> = None;
        for column in 0..=grid.columns() {
            let cell = cells.get(column as usize);
            let background = cell
                .map(|cell| cell.drawn_colors().1)
                .filter(|color| color.3 != 0);
            if fill.map(|(_, color)| color) != background {
                if let Some((start, color)) = fill {
                    under.push(fill_quad([x(start), top, x(column), bottom], color));
                }
                fill = background.map(|color| (column, color));
            }
            let underline = cell
                .filter(|cell| cell.flags.contains(CellFlags::UNDERLINE))
                .map(|cell| cell.drawn_colors().0);
            if rule.map(|(_, color)| color) != underline {
                if let Some((start, color)) = rule {
                    over.push(fill_quad([x(start), line, x(column), line + thin], color));
                }
                rule = underline.map(|color| (column, color));
            }
            let strikethrough = match (covered.take(), cell) {
                (Some(leader), Some(_)) => leader,
                (_, Some(cell)) => {
                    let wide = cell.flags.contains(CellFlags::WIDE);
                    let own = cell
                        .flags
                        .contains(CellFlags::STRIKETHROUGH)
                        .then(|| ink(column));
                    if wide {
                        covered = Some(own);
                    }
                    if cell_shapes::is_shape(cell.character) {
                        let end = (column + if wide { 2 } else { 1 }).min(grid.columns());
                        let color = ink(column);
                        if color.3 != 0 {
                            cell_shapes::push(
                                cell.character,
                                [x(column), top, x(end), bottom],
                                thin,
                                color,
                                &mut shapes,
                            );
                        }
                    }
                    own
                }
                (_, None) => None,
            };
            if through.map(|(_, color)| color) != strikethrough {
                if let Some((start, color)) = through {
                    over.push(fill_quad(
                        [x(start), struck, x(column), struck + thin],
                        color,
                    ));
                }
                through = strikethrough.map(|color| (column, color));
            }
        }
        let Some(cursor) = grid
            .cursor_state()
            .filter(|cursor| cursor.row == row && cursor.column < grid.columns())
        else {
            continue;
        };
        let wide = cells[cursor.column as usize]
            .flags
            .contains(CellFlags::WIDE);
        let left = x(cursor.column);
        let right = x((cursor.column + if wide { 2 } else { 1 }).min(grid.columns()));
        let bar = (2. * scale).round().max(1.);
        let (list, edges, kind) = match cursor.shape {
            CellCursorShape::Block => (&mut under, [left, top, right, bottom], Kind::Fill),
            CellCursorShape::HollowBlock => {
                (&mut over, [left, top, right, bottom], Kind::Outline(thin))
            }
            CellCursorShape::Bar => (
                &mut over,
                [left, top, (left + bar).min(right), bottom],
                Kind::Fill,
            ),
            CellCursorShape::Underline => (
                &mut over,
                [left, (bottom - bar).max(top), right, bottom],
                Kind::Fill,
            ),
        };
        list.push(Quad {
            edges,
            color: cursor.color,
            kind,
        });
    }
    // After every background and block cursor.
    under.append(&mut shapes);
    let visible = |quad: &Quad| quad.edges[2] > quad.edges[0] && quad.edges[3] > quad.edges[1];
    under.retain(visible);
    over.retain(visible);
    (under, over)
}

#[cfg(test)]
mod tests {
    use super::*;
    use surface::{Cell, CellCursor, FontFamily, Rect};

    const INK: Color = Color(220, 220, 220, 255);
    const STRIKE: Strike = Strike {
        baseline: 12.,
        rise: 4.,
    };

    /// The bundled sans with one advance for every glyph and a new family
    /// name. Surface bundles no monospace face.
    fn mono_font() -> Vec<u8> {
        let mut bytes = include_bytes!("../assets/Tuffy.ttf").to_vec();
        let table = |bytes: &[u8], tag: &[u8; 4]| -> (usize, usize) {
            let count = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
            let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
            (0..count)
                .map(|i| 12 + 16 * i)
                .find(|record| &bytes[*record..*record + 4] == tag)
                .map(|record| (word(record + 8) as usize, word(record + 12) as usize))
                .expect("font table")
        };
        let (head, _) = table(&bytes, b"head");
        let units = u16::from_be_bytes([bytes[head + 18], bytes[head + 19]]);
        let (hhea, _) = table(&bytes, b"hhea");
        let metrics = u16::from_be_bytes([bytes[hhea + 34], bytes[hhea + 35]]) as usize;
        let (hmtx, _) = table(&bytes, b"hmtx");
        for glyph in 0..metrics {
            let at = hmtx + 4 * glyph;
            bytes[at..at + 2].copy_from_slice(&(units * 6 / 10).to_be_bytes());
        }
        // The name table stores the family as single-byte and as UTF-16BE text.
        let (name, len) = table(&bytes, b"name");
        let wide: Vec<u8> = b"Tuffy".iter().flat_map(|b| [0, *b]).collect();
        let mut renamed = 0;
        for at in name..name + len {
            if bytes[at..].starts_with(b"Tuffy") {
                bytes[at + 4] = b'm';
                renamed += 1;
            } else if bytes[at..].starts_with(&wide) {
                bytes[at + 9] = b'm';
                renamed += 1;
            }
        }
        assert!(renamed > 0, "the font names its family");
        bytes
    }

    fn mono_text() -> (TextSystem, FontFamily) {
        let mut text = TextSystem::default();
        text.add_font(mono_font());
        (text, FontFamily::Named("Tuffm".into()))
    }

    fn grid(lines: &[&str], family: FontFamily) -> CellGrid {
        let columns = lines.iter().map(|line| line.chars().count()).max().unwrap();
        let mut cells = Vec::new();
        for line in lines {
            let mut row: Vec<Cell> = line
                .chars()
                .map(|c| Cell::new(c, INK, Color::TRANSPARENT))
                .collect();
            row.resize(columns, Cell::EMPTY);
            cells.extend(row);
        }
        CellGrid::new(columns as u32, lines.len() as u32, cells)
            .unwrap()
            .font_family(family)
            .font_size(20.)
    }

    fn prepare(rows: &mut Rows, text: &mut TextSystem, grid: &CellGrid) -> Vec<Option<u64>> {
        let (style, cell) = metrics(text, grid);
        rows.begin_frame();
        let keys = (0..grid.rows())
            .map(|row| rows.prepare(text, &style, cell.width, grid, row))
            .collect();
        rows.end_frame();
        keys
    }

    /// The column and the logical x of every glyph in a row.
    fn glyphs(rows: &Rows, key: u64, cell_width: f32) -> Vec<f32> {
        let mut xs = Vec::new();
        for segment in rows.segments(key) {
            for line in segment.buffer.layout_runs() {
                for glyph in line.glyphs {
                    if glyph.w > 0. && &line.text[glyph.start..glyph.end] != " " {
                        xs.push(segment.column as f32 * cell_width + glyph.x);
                    }
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        xs
    }

    #[test]
    fn the_cell_width_is_the_exact_advance_of_the_grid_face() {
        let (mut text, family) = mono_text();
        let (_, cell) = metrics(&mut text, &grid(&["0"], family));
        // 1228 of 2048 units at 20 pixels. `measure_text` would report 12.
        assert!((cell.width - 11.992).abs() < 1e-3, "{cell:?}");
        assert_eq!(cell.height, 25.);
    }

    #[test]
    fn a_monospace_row_is_one_run_on_the_cell_columns() {
        let (mut text, family) = mono_text();
        let grid = grid(&["  ls -la 0123", ""], family);
        let mut rows = Rows::default();
        let keys = prepare(&mut rows, &mut text, &grid);
        assert_eq!(keys[1], None, "a blank row has no glyphs");
        let key = keys[0].unwrap();
        assert_eq!(rows.segments(key).len(), 1);
        assert_eq!(rows.segments(key)[0].column, 2);
        let xs = glyphs(&rows, key, 12.);
        let expected: Vec<f32> = [2, 3, 5, 6, 7, 9, 10, 11, 12]
            .iter()
            .map(|column| *column as f32 * 12.)
            .collect();
        assert_eq!(xs.len(), expected.len());
        for (x, expected) in xs.iter().zip(&expected) {
            assert!((x - expected).abs() <= COLUMN_TOLERANCE, "{xs:?}");
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_proportional_face_still_puts_every_character_on_its_column() {
        let mut text = TextSystem::default();
        let grid = grid(&["Will it fit"], FontFamily::Default);
        let (_, cell) = metrics(&mut text, &grid);
        let mut rows = Rows::default();
        let key = prepare(&mut rows, &mut text, &grid)[0].unwrap();
        assert_eq!(rows.segments(key).len(), 9, "one segment for each letter");
        let xs = glyphs(&rows, key, cell.width);
        let expected = [0, 1, 2, 3, 5, 6, 8, 9, 10].map(|column| column as f32 * cell.width);
        for (x, expected) in xs.iter().zip(&expected) {
            assert!((x - expected).abs() <= COLUMN_TOLERANCE, "{xs:?}");
        }
    }

    #[test]
    fn a_fallback_character_does_not_move_the_rest_of_the_row() {
        let (mut text, family) = mono_text();
        let mut cells: Vec<Cell> = "ab中 cd"
            .chars()
            .map(|c| Cell::new(c, INK, Color::TRANSPARENT))
            .collect();
        cells[2].flags = CellFlags::WIDE;
        let grid = CellGrid::new(6, 1, cells)
            .unwrap()
            .font_family(family)
            .font_size(20.);
        let mut rows = Rows::default();
        let key = prepare(&mut rows, &mut text, &grid)[0].unwrap();
        let columns: Vec<u32> = rows
            .segments(key)
            .iter()
            .map(|segment| segment.column)
            .collect();
        assert_eq!(columns, [0, 2, 4]);
    }

    #[test]
    fn a_blank_wide_cell_still_covers_the_next_column() {
        let mut cells = vec![Cell::new('x', INK, Color::TRANSPARENT); 3];
        cells[0] = Cell::EMPTY.flags(CellFlags::WIDE);
        let grid = CellGrid::new(3, 1, cells).unwrap();
        let drawn: String = inks(&grid, 0).iter().map(|ink| ink.character).collect();
        assert_eq!(drawn, "  x");
        assert_eq!(grid.text(), " x");
    }

    #[test]
    fn only_a_changed_row_is_shaped_again() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let lines: Vec<String> = (0..24)
            .map(|row| format!("line {row} 0123456789"))
            .collect();
        let mut lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        prepare(&mut rows, &mut text, &grid(&lines, family.clone()));
        assert_eq!(rows.shaped(), 24);
        prepare(&mut rows, &mut text, &grid(&lines, family.clone()));
        assert_eq!(rows.shaped(), 24, "an equal screen shapes nothing");
        lines[7] = "changed";
        prepare(&mut rows, &mut text, &grid(&lines, family.clone()));
        assert_eq!(rows.shaped(), 25);
        // A scroll by one line moves rows. Their content is already shaped.
        lines.rotate_left(1);
        prepare(&mut rows, &mut text, &grid(&lines, family));
        assert_eq!(rows.shaped(), 25);
    }

    #[test]
    fn a_background_change_keeps_the_shaped_row() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let plain = grid(&["abc"], family.clone());
        prepare(&mut rows, &mut text, &plain);
        let mut cells = plain.cells().to_vec();
        cells[1].background = Color::rgb(90, 0, 0);
        let filled = CellGrid::new(3, 1, cells)
            .unwrap()
            .font_family(family)
            .font_size(20.);
        prepare(&mut rows, &mut text, &filled);
        assert_eq!(rows.shaped(), 1);
    }

    fn paint(grid: CellGrid) -> CellGridPaint {
        let rect = Rect::new(10., 20., 400., 300.);
        CellGridPaint::new(grid, rect, rect).unwrap()
    }

    #[test]
    fn neighboring_cells_with_one_background_share_a_quad() {
        let red = Color::rgb(200, 0, 0);
        let blue = Color::rgb(0, 0, 200);
        let mut cells = vec![Cell::EMPTY; 8];
        for (column, color) in [(1, red), (2, red), (3, blue)] {
            cells[column].background = color;
        }
        cells[5] = Cell::new('x', red, Color::TRANSPARENT).flags(CellFlags::INVERSE);
        let paint = paint(CellGrid::new(4, 2, cells).unwrap());
        let cell = CellMetrics {
            width: 8.,
            height: 16.,
        };
        let (under, over) = quads(&paint, cell, 2., 0..2, STRIKE);
        assert!(over.is_empty());
        let fill = |edges, color| Quad {
            edges,
            color,
            kind: Kind::Fill,
        };
        assert_eq!(
            under,
            [
                fill([36., 40., 68., 72.], red),
                fill([68., 40., 84., 72.], blue),
                fill([36., 72., 52., 104.], red),
            ]
        );
    }

    #[test]
    fn the_cursor_and_underlines_follow_their_cells() {
        let cyan = Color::rgb(0, 200, 200);
        let mut cells = vec![Cell::new('a', INK, Color::TRANSPARENT); 4];
        cells[2].flags = CellFlags::UNDERLINE;
        cells[3].flags = CellFlags::UNDERLINE;
        let cursor = |shape| CellCursor {
            column: 1,
            row: 0,
            shape,
            color: cyan,
            text_color: Color::rgb(0, 0, 0),
        };
        let cell = CellMetrics {
            width: 8.,
            height: 16.,
        };
        let grid = CellGrid::new(4, 1, cells).unwrap();
        let block = paint(grid.clone().cursor(Some(cursor(CellCursorShape::Block))));
        let (under, over) = quads(&block, cell, 1., 0..1, STRIKE);
        assert_eq!(under.len(), 1);
        assert_eq!(under[0].edges, [18., 20., 26., 36.]);
        assert_eq!(under[0].color, cyan);
        assert_eq!(over.len(), 1, "one underline for the two cells");
        assert_eq!(over[0].edges, [26., 34., 42., 35.]);
        assert_eq!(over[0].color, INK);
        // The character under a block cursor takes the cursor's text color.
        assert_eq!(inks(block.grid(), 0)[1].color, Color::rgb(0, 0, 0));

        let bar = paint(grid.clone().cursor(Some(cursor(CellCursorShape::Bar))));
        let (under, over) = quads(&bar, cell, 1., 0..1, STRIKE);
        assert!(under.is_empty());
        assert_eq!(over[1].edges, [18., 20., 20., 36.]);
        let hollow = paint(grid.cursor(Some(cursor(CellCursorShape::HollowBlock))));
        let (_, over) = quads(&hollow, cell, 1., 0..1, STRIKE);
        assert_eq!(over[1].kind, Kind::Outline(1.));
    }

    #[test]
    fn only_rows_inside_the_clip_are_visible() {
        let grid = CellGrid::new(2, 100, vec![Cell::EMPTY; 200]).unwrap();
        let rect = Rect::new(0., -160., 100., 1600.);
        let clip = Rect::new(0., 0., 100., 40.);
        let paint = CellGridPaint::new(grid, rect, clip).unwrap();
        let cell = CellMetrics {
            width: 8.,
            height: 16.,
        };
        assert_eq!(visible_rows(&paint, cell), 10..13);
    }

    const CELL_17: CellMetrics = CellMetrics {
        width: 7.8,
        height: 17.,
    };

    /// Every quad of a grid at this scale.
    fn all_quads(grid: CellGrid, cell: CellMetrics, scale: f32) -> (Vec<Quad>, Vec<Quad>) {
        let rows = 0..grid.rows();
        quads(&paint(grid), cell, scale, rows, STRIKE)
    }

    fn filled(columns: u32, rows: u32, character: char) -> CellGrid {
        let cell = Cell::new(character, INK, Color::TRANSPARENT);
        CellGrid::new(columns, rows, vec![cell; (columns * rows) as usize]).unwrap()
    }

    #[test]
    fn box_and_block_characters_are_not_shaped_and_keep_their_columns() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let only = grid(&["┌──┐█▒╳"], family.clone());
        assert_eq!(prepare(&mut rows, &mut text, &only), [None]);
        assert_eq!(rows.shaped(), 0);
        assert_eq!(only.text(), "┌──┐█▒╳", "the semantic text is unchanged");

        let mixed = grid(&["ab│cd█e"], family);
        let key = prepare(&mut rows, &mut text, &mixed)[0].unwrap();
        assert_eq!(rows.segments(key).len(), 1, "no fallback face is needed");
        let xs = glyphs(&rows, key, 12.);
        let expected = [0., 12., 36., 48., 72.];
        assert_eq!(xs.len(), expected.len(), "{xs:?}");
        for (x, expected) in xs.iter().zip(expected) {
            assert!((x - expected).abs() <= COLUMN_TOLERANCE, "{xs:?}");
        }
    }

    #[test]
    fn full_blocks_tile_the_grid_exactly_at_fractional_scales() {
        for scale in [1f32, 1.25, 1.5, 2.] {
            for height in [17., 20.] {
                let cell = CellMetrics { height, ..CELL_17 };
                let (under, over) = all_quads(filled(5, 4, '█'), cell, scale);
                assert!(over.is_empty());
                assert_eq!(under.len(), 20);
                let edge = |origin: f32, cells: f32, size: f32| {
                    ((origin + cells * size) * scale).round() as i32
                };
                // The paint helper puts the grid at 10,20.
                for y in edge(20., 0., height)..edge(20., 4., height) {
                    for x in edge(10., 0., cell.width)..edge(10., 5., cell.width) {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let covering = under
                            .iter()
                            .filter(|q| {
                                px > q.edges[0]
                                    && px < q.edges[2]
                                    && py > q.edges[1]
                                    && py < q.edges[3]
                            })
                            .count();
                        assert_eq!(covering, 1, "{x},{y} at scale {scale}, rows {height}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_vertical_line_runs_unbroken_down_the_rows() {
        for scale in [1f32, 1.25, 1.5, 2.] {
            for (character, lines) in [('│', 1), ('┃', 1), ('║', 2)] {
                for height in [17., 20.] {
                    let cell = CellMetrics { height, ..CELL_17 };
                    let (under, _) = all_quads(filled(1, 6, character), cell, scale);
                    assert_eq!(under.len(), 6 * lines);
                    for line in 0..lines {
                        let parts: Vec<&Quad> = under.iter().skip(line).step_by(lines).collect();
                        for pair in parts.windows(2) {
                            assert_eq!(pair[0].edges[0], pair[1].edges[0]);
                            assert_eq!(pair[0].edges[2], pair[1].edges[2]);
                            assert_eq!(pair[0].edges[3], pair[1].edges[1], "no gap, no overlap");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_shape_takes_the_cell_colors_and_both_columns_of_a_wide_cell() {
        let red = Color::rgb(200, 0, 0);
        let blue = Color::rgb(0, 0, 200);
        let mut cells = vec![Cell::new('█', red, blue); 4];
        cells[0].flags = CellFlags::INVERSE;
        cells[1].flags = CellFlags::WIDE;
        let cursor = CellCursor {
            column: 3,
            row: 0,
            shape: CellCursorShape::Block,
            color: INK,
            text_color: Color::rgb(0, 1, 0),
        };
        let cell = CellMetrics {
            width: 8.,
            height: 17.,
        };
        let grid = CellGrid::new(4, 1, cells).unwrap().cursor(Some(cursor));
        let (under, _) = all_quads(grid, cell, 1.);
        // One background, the cursor, then the shapes over both.
        let drawn: Vec<([f32; 4], Color)> = under.iter().map(|q| (q.edges, q.color)).collect();
        assert_eq!(
            drawn,
            [
                ([10., 20., 18., 37.], red),
                ([18., 20., 42., 37.], blue),
                ([34., 20., 42., 37.], INK),
                ([10., 20., 18., 37.], blue),
                ([18., 20., 34., 37.], red),
                ([34., 20., 42., 37.], Color::rgb(0, 1, 0)),
            ]
        );
    }

    #[test]
    fn a_strikethrough_crosses_whole_cells_at_the_middle_of_lowercase() {
        let red = Color::rgb(200, 0, 0);
        let mut cells = vec![Cell::new('a', INK, Color::TRANSPARENT); 6];
        cells[0].flags = CellFlags::STRIKETHROUGH;
        cells[1] = Cell::EMPTY.flags(CellFlags::STRIKETHROUGH);
        cells[1].foreground = INK;
        // A wide cell strikes the column it covers, whatever that one holds.
        cells[3] = Cell::new('中', red, Color::TRANSPARENT)
            .flags(CellFlags::STRIKETHROUGH | CellFlags::WIDE);
        let cell = CellMetrics {
            width: 8.,
            height: 20.,
        };
        let grid = CellGrid::new(6, 1, cells).unwrap();
        // The baseline is 12 pixels down and lowercase reaches 8 above it.
        let (under, over) = all_quads(grid.clone(), cell, 1.);
        assert!(under.is_empty());
        let lines: Vec<([f32; 4], Color)> = over.iter().map(|q| (q.edges, q.color)).collect();
        assert_eq!(
            lines,
            [([10., 28., 26., 29.], INK), ([34., 28., 50., 29.], red),]
        );
        let (_, over) = all_quads(grid.clone(), cell, 2.);
        assert_eq!(over[0].edges, [20., 55., 52., 57.]);
        // The line stays visible on a block cursor.
        let cursor = CellCursor {
            column: 0,
            row: 0,
            shape: CellCursorShape::Block,
            color: INK,
            text_color: Color::rgb(0, 0, 0),
        };
        let (_, over) = all_quads(grid.cursor(Some(cursor)), cell, 1.);
        assert_eq!(over[0].color, Color::rgb(0, 0, 0));
    }

    #[test]
    fn the_strike_height_comes_from_the_grid_face() {
        let (mut text, family) = mono_text();
        let style = grid(&["x"], family).text_style();
        let strike = text.strike(&style);
        assert!(strike.rise > 3. && strike.rise < 8., "{strike:?}");
        let middle = strike.baseline - strike.rise;
        assert!(middle > 6. && middle < strike.baseline, "{strike:?}");
    }

    #[test]
    fn a_changed_shape_redraws_without_shaping_again() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let base = grid(&["ab─"], family.clone());
        prepare(&mut rows, &mut text, &base);
        let draw = |grid: CellGrid, scale, height| {
            all_quads(grid, CellMetrics { height, ..CELL_17 }, scale)
        };
        let before = draw(base.clone(), 1., 17.);
        let change = |edit: &dyn Fn(&mut Cell)| {
            let mut cells = base.cells().to_vec();
            edit(&mut cells[2]);
            CellGrid::new(3, 1, cells)
                .unwrap()
                .font_family(family.clone())
                .font_size(20.)
        };
        for (name, next) in [
            ("character", change(&|cell| cell.character = '━')),
            (
                "color",
                change(&|cell| cell.foreground = Color::rgb(1, 2, 3)),
            ),
            (
                "flag",
                change(&|cell| cell.flags = CellFlags::STRIKETHROUGH),
            ),
        ] {
            assert_ne!(draw(next.clone(), 1., 17.), before, "{name}");
            prepare(&mut rows, &mut text, &next);
        }
        assert_eq!(rows.shaped(), 1, "the glyphs of the row did not change");
        assert_ne!(draw(base.clone(), 2., 17.), before, "scale");
        assert_ne!(draw(base, 1., 20.), before, "cell size");
    }

    /// Build a synthetic italic monospace face by flipping OS/2 fsSelection
    /// and head.macStyle italic bits on `mono_font()`.
    fn mono_italic_font() -> Vec<u8> {
        let mut bytes = mono_font();
        let table = |bytes: &[u8], tag: &[u8; 4]| -> (usize, usize) {
            let count = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
            let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
            (0..count)
                .map(|i| 12 + 16 * i)
                .find(|record| &bytes[*record..*record + 4] == tag)
                .map(|record| (word(record + 8) as usize, word(record + 12) as usize))
                .expect("font table")
        };
        let (head, _) = table(&bytes, b"head");
        let mac_style = u16::from_be_bytes([bytes[head + 44], bytes[head + 45]]) | 0x0002;
        bytes[head + 44..head + 46].copy_from_slice(&mac_style.to_be_bytes());
        let (os2, _) = table(&bytes, b"OS/2");
        let fs_sel = (u16::from_be_bytes([bytes[os2 + 62], bytes[os2 + 63]]) & !0x0040) | 0x0001;
        bytes[os2 + 62..os2 + 64].copy_from_slice(&fs_sel.to_be_bytes());
        bytes
    }

    #[test]
    fn italic_cells_synthesize_italic_without_italic_face_and_use_real_italic_when_loaded() {
        use glyphon::cosmic_text::CacheKeyFlags;
        use glyphon::fontdb::Style as FontStyle;

        // Without an italic face: italic cells get FAKE_ITALIC and a distinct cache key.
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let plain = grid(&["abc"], family.clone());
        let plain_key = prepare(&mut rows, &mut text, &plain)[0].unwrap();
        assert_eq!(rows.shaped(), 1);
        for segment in rows.segments(plain_key) {
            for run in segment.buffer.layout_runs() {
                for glyph in run.glyphs {
                    assert!(!glyph.cache_key_flags.contains(CacheKeyFlags::FAKE_ITALIC));
                }
            }
        }

        let mut italic_cells = plain.cells().to_vec();
        italic_cells[1].flags = CellFlags::ITALIC;
        let italic_grid = CellGrid::new(3, 1, italic_cells)
            .unwrap()
            .font_family(family.clone())
            .font_size(20.);
        let italic_key = prepare(&mut rows, &mut text, &italic_grid)[0].unwrap();
        assert_ne!(plain_key, italic_key);
        assert_eq!(rows.shaped(), 2);
        let flags: Vec<bool> = rows
            .segments(italic_key)
            .iter()
            .flat_map(|s| s.buffer.layout_runs())
            .flat_map(|r| r.glyphs.iter())
            .map(|g| g.cache_key_flags.contains(CacheKeyFlags::FAKE_ITALIC))
            .collect();
        assert_eq!(flags, vec![false, true, false]);

        // With a real italic face loaded: resolve_styled selects Style::Italic
        // with no FAKE_ITALIC, while upright resolution stays unchanged.
        text.add_font(mono_italic_font());
        let (_, _, upright_style, upright_flags) =
            text.resolve_styled(&family, TextStyle::WEIGHT_REGULAR, false);
        assert_eq!(upright_style, FontStyle::Normal);
        assert!(upright_flags.is_empty());

        let (_, _, italic_style, italic_flags) =
            text.resolve_styled(&family, TextStyle::WEIGHT_REGULAR, true);
        assert_eq!(italic_style, FontStyle::Italic);
        assert!(italic_flags.is_empty());

        let mut rows2 = Rows::default();
        let real_key = prepare(&mut rows2, &mut text, &italic_grid)[0].unwrap();
        let font_ids: Vec<_> = rows2
            .segments(real_key)
            .iter()
            .flat_map(|s| s.buffer.layout_runs())
            .flat_map(|r| r.glyphs.iter())
            .map(|g| (g.font_id, g.cache_key_flags))
            .collect();
        assert_eq!(font_ids.len(), 3);
        // Middle cell ('b') used the distinct italic face without FAKE_ITALIC.
        assert_ne!(font_ids[1].0, font_ids[0].0);
        assert_eq!(font_ids[0].0, font_ids[2].0);
        assert!(font_ids.iter().all(|(_, flags)| flags.is_empty()));
    }

    #[test]
    fn toggling_ligatures_uses_distinct_row_cache_entries_and_shapes_cleanly() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let with_lig = grid(&["-> != ==="], family.clone()).ligatures(true);
        let without_lig = with_lig.clone().ligatures(false);

        let k1 = prepare(&mut rows, &mut text, &with_lig)[0].unwrap();
        assert_eq!(rows.shaped(), 1);
        let k2 = prepare(&mut rows, &mut text, &without_lig)[0].unwrap();
        assert_ne!(k1, k2, "ligatures toggle must bust row cache");
        assert_eq!(rows.shaped(), 2);

        // Repeated prepare hits cache for both settings.
        assert_eq!(prepare(&mut rows, &mut text, &with_lig)[0], Some(k1));
        assert_eq!(prepare(&mut rows, &mut text, &without_lig)[0], Some(k2));
        assert_eq!(rows.shaped(), 2);
    }

    /// A screen of `columns` x `rows` cells, a color for each word. With
    /// `chinese`, half of the words are Chinese. `seed` changes every row.
    fn screen(columns: u32, rows: u32, chinese: bool, seed: u32, family: FontFamily) -> CellGrid {
        const LATIN: [&str; 6] = ["cargo", "build", "return", "let", "0x1f", "error:"];
        const HAN: [&str; 5] = ["中文", "終端機", "快取", "記憶體", "畫面"];
        let mut cells = Vec::new();
        for row in 0..rows {
            let mut line = vec![];
            let number = format!("{seed}.{row} ");
            line.extend(
                number
                    .chars()
                    .map(|c| Cell::new(c, INK, Color::TRANSPARENT)),
            );
            let mut word = (seed + row) as usize;
            while line.len() < columns as usize {
                word += 1;
                let color = Color::rgb((word * 53 % 200) as u8 + 40, (word * 97 % 200) as u8, 200);
                if chinese && word.is_multiple_of(2) {
                    for c in HAN[word / 2 % HAN.len()].chars() {
                        let cell = Cell::new(c, color, Color::TRANSPARENT).flags(CellFlags::WIDE);
                        line.push(cell);
                        line.push(Cell::EMPTY);
                    }
                } else {
                    let latin = LATIN[word % LATIN.len()].chars();
                    line.extend(latin.map(|c| Cell::new(c, color, Color::TRANSPARENT)));
                }
                line.push(Cell::EMPTY);
            }
            line.truncate(columns as usize);
            cells.extend(line);
        }
        CellGrid::new(columns, rows, cells)
            .unwrap()
            .font_family(family)
            .font_size(20.)
    }

    /// The face of `mono_text` without its kerning, so that a row of ASCII
    /// text is one run, as with a terminal font.
    fn terminal_text() -> (TextSystem, FontFamily) {
        let mut bytes = mono_font();
        let count = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        for record in (0..count).map(|i| 12 + 16 * i) {
            if [b"GPOS", b"GSUB", b"kern"]
                .iter()
                .any(|tag| &bytes[record..record + 4] == *tag)
            {
                bytes[record] = b'z';
            }
        }
        let mut text = TextSystem::default();
        text.add_font(bytes);
        (text, FontFamily::Named("Tuffm".into()))
    }

    fn held(rows: &Rows, key: Option<u64>) -> bool {
        !rows.segments(key.unwrap()).is_empty()
    }

    #[test]
    fn a_cached_row_is_drawn_as_it_was_shaped() {
        let (mut text, family) = terminal_text();
        for line in ["ls -la 0123", "abc אבג def", "אבג abc", "e\u{301} 中 -> !="] {
            let grid = grid(&[line], family.clone());
            let (style, cell) = metrics(&mut text, &grid);
            let mut shaped = Vec::new();
            let row = inks(&grid, 0);
            shape(
                &mut text,
                &mut Pieces::unshared(),
                &style,
                cell.width,
                true,
                &row,
                0,
                &mut shaped,
            );
            let mut rows = Rows::default();
            let key = prepare(&mut rows, &mut text, &grid)[0].unwrap();
            assert_eq!(picture(rows.segments(key)), picture(&shaped), "{line}");
        }
    }

    #[test]
    fn a_cached_row_holds_only_what_drawing_reads() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let grid = screen(100, 1, false, 1, family);
        let key = prepare(&mut rows, &mut text, &grid)[0].unwrap();
        assert_eq!(rows.segments(key).len(), 1);
        let line = &rows.segments(key)[0].buffer.lines[0];
        assert!(line.shape_opt().as_ref().unwrap().spans.is_empty());
        assert_eq!(line.attrs_list().spans().len(), 0);
        for layout in line.layout_opt().as_ref().unwrap() {
            assert_eq!(layout.glyphs.capacity(), layout.glyphs.len());
        }
        // About one layout glyph of 80 bytes for each column.
        let bytes = rows.held_bytes();
        assert!(bytes > 6_000 && bytes < 12_000, "{bytes}");
    }

    #[test]
    fn the_cache_stays_below_its_limit_with_ascii_and_chinese_rows() {
        const LIMIT: usize = 1 << 20;
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(LIMIT);
        for seed in 0..40 {
            let grid = screen(80, 20, seed % 2 == 1, seed, family.clone());
            let keys = prepare(&mut rows, &mut text, &grid);
            assert!(
                rows.held_bytes() <= LIMIT,
                "{} after {seed}",
                rows.held_bytes()
            );
            assert!(keys.iter().all(|key| held(&rows, *key)), "screen {seed}");
        }
        assert_eq!(rows.shaped(), 800);
        assert!(rows.rows.len() < 800);
        assert!(rows.held_bytes() > LIMIT / 2, "it keeps what fits");
    }

    /// Rows of a known size, without shaping: the default limit alone.
    #[test]
    fn the_default_cache_holds_64_mib() {
        const ROW: usize = 1 << 20;
        let mut rows = Rows::default();
        // One row of 1 MiB in each frame. The key is the frame.
        let mut draw = |frame: u64| {
            rows.begin_frame();
            rows.rows.insert(
                frame,
                Row {
                    segments: Vec::new(),
                    used: rows.frame,
                    bytes: ROW,
                },
            );
            rows.bytes += ROW;
            rows.table = rows.table.max(rows.rows.capacity());
            rows.end_frame();
            (rows.rows.len(), rows.rows.contains_key(&1))
        };
        for frame in 1..=63 {
            assert_eq!(draw(frame), (frame as usize, true), "frame {frame}");
        }
        // The table of the rows counts too, so 63 rows of 1 MiB fit.
        assert_eq!(draw(64), (63, false), "the oldest went");
    }

    #[test]
    fn rows_of_the_current_frame_stay_above_the_limit() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(1);
        let grid = screen(80, 20, true, 1, family);
        for _ in 0..3 {
            let keys = prepare(&mut rows, &mut text, &grid);
            assert!(keys.iter().all(|key| held(&rows, *key)));
            assert!(rows.held_bytes() > 1);
        }
        assert_eq!(rows.shaped(), 20);
    }

    #[test]
    fn the_row_unused_for_the_longest_time_goes_first() {
        let (mut text, family) = terminal_text();
        let row = |seed| screen(80, 1, false, seed, family.clone());
        let mut rows = Rows::default();
        let [a, b, c] = [1, 2, 3].map(|seed| prepare(&mut rows, &mut text, &row(seed))[0]);
        // Room for three rows and not for four.
        rows.limit = rows.held_bytes() + 2048;
        prepare(&mut rows, &mut text, &row(1));
        let d = prepare(&mut rows, &mut text, &row(4))[0];
        assert!(!held(&rows, b), "the oldest");
        assert!(held(&rows, a) && held(&rows, c) && held(&rows, d));
        let e = prepare(&mut rows, &mut text, &row(5))[0];
        assert!(!held(&rows, c), "then the next oldest");
        assert!(held(&rows, a) && held(&rows, d) && held(&rows, e));
        assert_eq!(rows.shaped(), 5);
    }

    #[test]
    fn a_frame_drops_only_about_what_it_added() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(256 << 10);
        for seed in 0..200 {
            let before = rows.rows.len();
            prepare(
                &mut rows,
                &mut text,
                &screen(80, 1, false, seed, family.clone()),
            );
            assert!(rows.rows.len() >= before.saturating_sub(1), "frame {seed}");
        }
        assert!(rows.rows.len() < 200);
    }

    #[test]
    fn frames_that_never_end_do_not_fill_the_cache() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(64 << 10);
        let (style, cell) = metrics(&mut text, &screen(80, 1, false, 0, family.clone()));
        for seed in 0..100 {
            // A render that fails does not reach `end_frame`.
            rows.begin_frame();
            rows.prepare(
                &mut text,
                &style,
                cell.width,
                &screen(80, 1, false, seed, family.clone()),
                0,
            );
        }
        assert!(rows.held_bytes() < 128 << 10, "{}", rows.held_bytes());
        assert!(rows.rows.len() < 100);
    }

    /// Going back and forth between three tabs shapes nothing again.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn three_large_screens_drawn_in_turn_shape_nothing_again() {
        let (mut text, family) = terminal_text();
        let screens: Vec<CellGrid> = (0..3)
            .map(|seed| screen(200, 60, true, seed * 1000, family.clone()))
            .collect();
        let mut rows = Rows::default();
        for _ in 0..4 {
            for grid in &screens {
                prepare(&mut rows, &mut text, grid);
                assert!(rows.shaped() <= 180, "{}", rows.shaped());
            }
        }
        assert_eq!(rows.shaped(), 180);
        // They are a small part of the limit.
        assert!(rows.held_bytes() < 12 << 20, "{}", rows.held_bytes());
    }

    // When a row is split without being shaped whole (issue 650). See
    // "Splitting at once" in `docs/architecture.md`.

    /// A row of cells. A character from U+2E80 on takes a wide cell, unless
    /// `edit` changes it.
    #[cfg(feature = "bundled-fonts")]
    fn wide_row(line: &str) -> Vec<Cell> {
        let mut cells = Vec::new();
        for c in line.chars() {
            let cell = Cell::new(c, INK, Color::TRANSPARENT);
            if c >= '\u{2E80}' {
                cells.push(cell.flags(CellFlags::WIDE));
                cells.push(Cell::EMPTY);
            } else {
                cells.push(cell);
            }
        }
        cells
    }

    #[cfg(feature = "bundled-fonts")]
    fn one_row(cells: Vec<Cell>, family: FontFamily) -> CellGrid {
        CellGrid::new(cells.len() as u32, 1, cells)
            .unwrap()
            .font_family(family)
            .font_size(20.)
    }

    /// The column and everything that is drawn of each segment.
    fn picture(segments: &[Segment]) -> Vec<String> {
        segments
            .iter()
            .flat_map(|segment| {
                segment.buffer.layout_runs().map(move |run| {
                    let glyphs: Vec<String> = run
                        .glyphs
                        .iter()
                        .map(|glyph| {
                            let mut glyph = glyph.clone();
                            let area = segment.text_area(0., 0., 1., 1., TextBounds::default());
                            glyph.color_opt = glyph.color_opt.or(Some(area.default_color));
                            format!("{glyph:?}")
                        })
                        .collect();
                    format!("{} {} {} {glyphs:?}", segment.column, run.text, run.line_y)
                })
            })
            .collect()
    }

    /// Shape the first row of `grid` as before issue 650, the whole run
    /// first, and as now. Both pictures must be equal. Returns the runs that
    /// were shaped before and now, and the number of segments.
    #[cfg(feature = "bundled-fonts")]
    fn before_and_now(
        text: &mut TextSystem,
        pieces: &mut Pieces,
        grid: &CellGrid,
    ) -> (u64, u64, usize) {
        let (style, cell) = metrics(text, grid);
        let inks = inks(grid, 0);
        let first = inks.iter().position(Ink::has_glyph).unwrap();
        let last = inks.iter().rposition(Ink::has_glyph).unwrap();
        let row = &inks[first..=last];
        let ligatures = grid.ligatures_enabled();

        let start = text.cell_runs;
        let mut before = Vec::new();
        let (buffer, aligned) = run(text, &style, cell.width, ligatures, row, true);
        let column = first as u32;
        if aligned || row.len() == 1 {
            before.push(Segment::own(column, buffer));
        } else {
            split(
                text,
                &mut Pieces::unshared(),
                &style,
                cell.width,
                ligatures,
                row,
                column,
                &mut before,
            );
        }
        let middle = text.cell_runs;
        let mut now = Vec::new();
        shape(
            text, pieces, &style, cell.width, ligatures, &inks, 0, &mut now,
        );
        let end = text.cell_runs;
        assert_eq!(picture(&now), picture(&before), "{:?}", grid.text());
        (middle - start, end - middle, now.len())
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_row_that_a_han_character_puts_off_its_columns_is_not_shaped_whole() {
        let (mut text, family) = terminal_text();
        for line in [
            "中文 abc 漢字",
            "中 a",
            "cargo 中文 build",
            "錯誤：找不到 file 0x1f",
            "中文 かな 한글 ＡＢ x",
            "abc 中  文  42",
            "龜 x 中👍 y",
            "㐀㐁 abc",
        ] {
            let grid = one_row(wide_row(line), family.clone());
            let (before, now, _) = before_and_now(&mut text, &mut Pieces::default(), &grid);
            assert_eq!(now, before - 1, "{line}");
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn colors_weights_and_a_block_cursor_do_not_stop_the_split_at_once() {
        let (mut text, family) = terminal_text();
        let mut cells = wide_row("中文 ab 字");
        cells[0].foreground = Color::rgb(200, 0, 0);
        cells[2].flags |= CellFlags::BOLD;
        cells[5].flags |= CellFlags::ITALIC;
        cells.extend(wide_row(" z"));
        let grid = one_row(cells, family).cursor(Some(CellCursor {
            column: 0,
            row: 0,
            shape: CellCursorShape::Block,
            color: INK,
            text_color: Color::rgb(0, 0, 0),
        }));
        let (before, now, _) = before_and_now(&mut text, &mut Pieces::default(), &grid);
        assert_eq!(now, before - 1);
    }

    /// Each row misses one condition, so it is shaped whole first, as before.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_row_without_proof_is_shaped_whole_first() {
        let (mut text, family) = terminal_text();
        let mut narrow = wide_row("中 ab");
        narrow[0].flags = Cell::EMPTY.flags;
        narrow.remove(1);
        let mut italic = wide_row("中 ab");
        italic[0].flags |= CellFlags::ITALIC;
        let mut marked = wide_row("中 ab");
        marked[0] = marked[0].clone().with_extra("\u{301}");
        let mut marked_neighbor = wide_row("中 ab");
        marked_neighbor[3] = marked_neighbor[3].clone().with_extra("\u{301}");
        let mut joined = wide_row("中 ab");
        joined[3] = joined[3].clone().with_extra("\u{2060}");
        for (name, cells) in [
            ("a narrow cell", narrow),
            ("italic", italic),
            ("a combining mark on the character", marked),
            ("a combining mark beside it", marked_neighbor),
            ("a joiner beside it", joined),
            ("the last glyph", wide_row("ab 中")),
            ("punctuation after", wide_row("中! ab")),
            ("punctuation before", wide_row("(中 ab")),
            ("punctuation after blanks", wide_row("中 ! ab")),
            ("full-width punctuation", wide_row("中，ab")),
            ("Kana beside it", wide_row("中か ab")),
            ("Kana", wide_row("かな ab")),
            ("Hangul", wide_row("한글 ab")),
            ("full-width forms", wide_row("ＡＢ ab")),
            ("ideographic punctuation", wide_row("「」 ab")),
            ("hexagrams", wide_row("䷀䷁ ab")),
            ("right to left", wide_row("中 ab אבג")),
            ("a direction control", wide_row("中 a\u{200F}b")),
        ] {
            let grid = one_row(cells, family.clone());
            let (before, now, _) = before_and_now(&mut text, &mut Pieces::default(), &grid);
            assert_eq!(now, before, "{name}");
        }
    }

    /// The face of `terminal_text` with an advance of `thousandths` of an em.
    /// With 500 the bundled Han characters are exactly two cells wide.
    #[cfg(feature = "bundled-fonts")]
    fn advance_text(thousandths: u32) -> (TextSystem, FontFamily) {
        let mut bytes = mono_font();
        let count = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        let records: Vec<usize> = (0..count).map(|i| 12 + 16 * i).collect();
        let word = |bytes: &[u8], at: usize| {
            u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
        };
        let table = |bytes: &[u8], tag: &[u8; 4]| {
            let record = records
                .iter()
                .find(|record| &bytes[**record..**record + 4] == tag)
                .expect("font table");
            word(bytes, record + 8)
        };
        let head = table(&bytes, b"head");
        let units = u16::from_be_bytes([bytes[head + 18], bytes[head + 19]]);
        let hhea = table(&bytes, b"hhea");
        let metrics = u16::from_be_bytes([bytes[hhea + 34], bytes[hhea + 35]]) as usize;
        let hmtx = table(&bytes, b"hmtx");
        for glyph in 0..metrics {
            let at = hmtx + 4 * glyph;
            bytes[at..at + 2]
                .copy_from_slice(&((u32::from(units) * thousandths / 1000) as u16).to_be_bytes());
        }
        for record in &records {
            if [b"GPOS", b"GSUB", b"kern"]
                .iter()
                .any(|tag| &bytes[*record..*record + 4] == *tag)
            {
                bytes[*record] = b'z';
            }
        }
        let mut text = TextSystem::default();
        text.add_font(bytes);
        (text, FontFamily::Named("Tuffm".into()))
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_face_with_han_of_two_cells_keeps_the_whole_run() {
        let (mut text, family) = advance_text(500);
        for line in ["中文 abc 中文", "中 a", "cargo 中文 build"] {
            let grid = one_row(wide_row(line), family.clone());
            let (before, now, segments) = before_and_now(&mut text, &mut Pieces::default(), &grid);
            assert_eq!((before, segments), (1, 1), "{line}");
            assert_eq!(now, 2, "the character and the whole run: {line}");
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_han_character_within_the_tolerance_keeps_the_whole_run() {
        // Two cells are 0.2 pixels wider than the character, so what follows
        // it is still on its column.
        let (mut text, family) = advance_text(505);
        let grid = one_row(wide_row("ab 中 cd"), family);
        let (_, cell) = metrics(&mut text, &grid);
        let off = 2. * cell.width - 20.;
        assert!(off > 0.1 && off < COLUMN_TOLERANCE, "{off}");
        let (before, now, segments) = before_and_now(&mut text, &mut Pieces::default(), &grid);
        assert_eq!((before, now, segments), (1, 2, 1));
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_character_that_may_reorder_stops_the_split_at_once_wherever_it_is() {
        let (_, family) = terminal_text();
        let row = |cells| inks(&one_row(cells, family.clone()), 0);
        assert_eq!(probe_at(&row(wide_row("中 ab x"))), Some(0));
        // The first and the last character of each range.
        for c in [
            '\u{590}',
            '\u{8FF}',
            '\u{200E}',
            '\u{200F}',
            '\u{202A}',
            '\u{202E}',
            '\u{2066}',
            '\u{2069}',
            '\u{FB1D}',
            '\u{FDFF}',
            '\u{FE70}',
            '\u{FEFF}',
            '\u{10800}',
            '\u{10FFF}',
            '\u{1E800}',
            '\u{1EFFF}',
        ] {
            let alone = wide_row(&format!("中 ab {c}"));
            assert_eq!(probe_at(&row(alone)), None, "{c:?}");
            let mut combined = wide_row("中 ab x");
            combined[6] = combined[6].clone().with_extra(c.to_string());
            assert_eq!(probe_at(&row(combined)), None, "{c:?} as combining text");
        }
    }

    #[test]
    fn a_character_that_is_not_drawn_proves_nothing() {
        let (mut text, _) = terminal_text();
        let empty = Buffer::new(&mut text.fonts, glyphon::Metrics::new(20., 25.));
        assert!(!misses_two_cells(&empty, 12.));
    }

    // Shaped pieces that rows and screens share (issue 650). See "Shared
    // pieces" in `docs/architecture.md`.

    /// The `cell_run` calls of one frame with this grid.
    #[cfg(feature = "bundled-fonts")]
    fn runs_of(rows: &mut Rows, text: &mut TextSystem, grid: &CellGrid) -> u64 {
        let before = text.cell_runs;
        prepare(rows, text, grid);
        text.cell_runs - before
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_character_is_shaped_once_for_all_rows_and_screens() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let grid = one_row(wide_row("中文 abc 中"), family.clone());
        assert_eq!(runs_of(&mut rows, &mut text, &grid), 3, "中, 文, abc");
        let mut cells = wide_row("文中 xyz");
        cells[0].foreground = Color::rgb(200, 0, 0);
        let grid = one_row(cells, family);
        assert_eq!(runs_of(&mut rows, &mut text, &grid), 1, "only xyz");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_shared_character_is_drawn_in_the_color_of_its_cells() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let red = Color::rgb(200, 0, 0);
        let mut cells = wide_row("中 a 中");
        cells[5].foreground = red;
        let key = prepare(&mut rows, &mut text, &one_row(cells, family))[0].unwrap();
        let picture = picture(rows.segments(key));
        let color = |Color(r, g, b, a)| format!("{:?}", Some(glyphon::Color::rgba(r, g, b, a)));
        assert!(picture[0].contains(&color(INK)), "{picture:?}");
        assert!(picture[2].contains(&color(red)), "{picture:?}");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_cluster_of_two_colors_is_not_shared() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let toned = |color| {
            let mut cells = wide_row("中 ab 👍🏽 cd");
            cells[8].foreground = color;
            one_row(cells, family.clone())
        };
        let first = runs_of(&mut rows, &mut text, &toned(Color::rgb(200, 0, 0)));
        let second = runs_of(&mut rows, &mut text, &toned(Color::rgb(0, 0, 200)));
        assert_eq!(first, 4, "中, ab, the cluster, cd");
        assert_eq!(second, 3, "ab, the cluster and cd");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn an_added_font_gives_new_rows_new_pieces() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let grid = one_row(wide_row("中 ab"), family.clone());
        assert_eq!(runs_of(&mut rows, &mut text, &grid), 2);
        text.add_font(mono_italic_font());
        let grid = one_row(wide_row("中 cd"), family);
        assert_eq!(runs_of(&mut rows, &mut text, &grid), 2);
    }

    /// Twenty rows of the same Chinese characters take little more than one.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn rows_with_the_same_characters_hold_them_once() {
        let (mut text, family) = terminal_text();
        let held = |text: &mut TextSystem, lines: u8| {
            // Each row has a color of its own, so no row is the same.
            let mut cells = Vec::new();
            for line in 0..lines {
                let mut row = wide_row("一二三四五六七八九十甲乙丙丁戊己庚辛壬癸");
                for cell in &mut row {
                    cell.foreground = Color::rgb(line, 90, 90);
                }
                cells.extend(row);
            }
            let grid = CellGrid::new(40, lines.into(), cells)
                .unwrap()
                .font_family(family.clone())
                .font_size(20.);
            let mut rows = Rows::default();
            prepare(&mut rows, text, &grid);
            assert_eq!(rows.shaped(), u64::from(lines));
            rows.held_bytes()
        };
        let one = held(&mut text, 1);
        let twenty = held(&mut text, 20);
        assert!(twenty < 4 * one, "{one} {twenty}");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_piece_goes_only_when_no_row_holds_it() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(1);
        let chinese = one_row(wide_row("中 ab 文"), family.clone());
        let key = prepare(&mut rows, &mut text, &chinese)[0].unwrap();
        // The row is of this frame, so it and its pieces stay over the limit.
        assert_eq!(rows.pieces.pieces.len(), 2);
        assert!(held(&rows, Some(key)));
        prepare(&mut rows, &mut text, &one_row(wide_row("ab"), family));
        assert_eq!(rows.pieces.pieces.len(), 0);
        assert_eq!(rows.pieces.bytes, 0);
        assert_eq!(rows.rows.len(), 1);
    }

    /// A row drawn again from the cache leaves its pieces at their old age.
    /// They stay, because the row holds them.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_piece_that_a_row_holds_stays_when_things_go() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(1);
        let grid = one_row(wide_row("中 a"), family);
        let key = prepare(&mut rows, &mut text, &grid)[0];
        prepare(&mut rows, &mut text, &grid);
        prepare(&mut rows, &mut text, &grid);
        assert!(held(&rows, key));
        assert_eq!(rows.pieces.pieces.len(), 1);
    }

    /// A piece for `中` that no row holds, needed by the frame that is open.
    #[cfg(feature = "bundled-fonts")]
    fn lone_piece(rows: &mut Rows, text: &mut TextSystem, family: FontFamily) {
        let grid = one_row(wide_row("中"), family);
        let (style, cell) = metrics(text, &grid);
        rows.pieces.frame = rows.frame;
        rows.pieces
            .segment(text, &style, cell.width, true, &inks(&grid, 0)[..1], 0);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_piece_of_the_current_frame_stays() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(1);
        rows.begin_frame();
        lone_piece(&mut rows, &mut text, family);
        rows.end_frame();
        assert_eq!(rows.pieces.pieces.len(), 1);
        rows.begin_frame();
        rows.end_frame();
        assert_eq!(rows.pieces.pieces.len(), 0);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_piece_is_as_old_as_the_last_frame_that_shaped_with_it() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let row = one_row(wide_row("ab"), family.clone());
        let key = prepare(&mut rows, &mut text, &row)[0];
        rows.begin_frame();
        lone_piece(&mut rows, &mut text, family);
        rows.end_frame();
        rows.limit = rows.held_bytes() - 1;
        rows.begin_frame();
        rows.end_frame();
        assert!(!held(&rows, key), "the older row goes");
        assert_eq!(rows.pieces.pieces.len(), 1);
    }

    /// One color is not enough to share a cluster: bold and italic shape it.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_cluster_of_two_styles_is_not_shared() {
        let (mut text, family) = terminal_text();
        for flag in [CellFlags::BOLD, CellFlags::ITALIC] {
            let mut rows = Rows::default();
            let styled = |line: &str| {
                let mut cells = wide_row(line);
                cells[8].flags |= flag;
                one_row(cells, family.clone())
            };
            runs_of(&mut rows, &mut text, &styled("中 ab 👍🏽 cd"));
            let second = runs_of(&mut rows, &mut text, &styled("中 ab 👍🏽 ef"));
            assert_eq!(second, 3, "ab, the cluster and ef: {flag:?}");
        }
    }

    /// A kept piece whose text goes on after that of the cells is another one.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_piece_with_more_text_is_not_the_one() {
        let (mut text, family) = terminal_text();
        let wide = |extra: bool| {
            let cell = Cell::new('中', INK, Color::TRANSPARENT).flags(CellFlags::WIDE);
            let cell = if extra {
                cell.with_extra("\u{301}")
            } else {
                cell
            };
            one_row(vec![cell, Cell::EMPTY], family.clone())
        };
        let long = wide(true);
        let (style, cell) = metrics(&mut text, &long);
        let mut pieces = Pieces::default();
        pieces.segment(&mut text, &style, cell.width, true, &inks(&long, 0)[..1], 0);
        let content = &pieces.pieces.values().next().unwrap().content;
        let short = inks(&wide(false), 0);
        let flags = (true, false, false);
        assert!(!content.is(text.font_set, &style, flags, &short[..1]));
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn two_pieces_with_one_key_keep_their_own_characters() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        rows.pieces.collide = true;
        let drawn = |rows: &mut Rows, text: &mut TextSystem, line: &str| {
            let grid = one_row(wide_row(line), family.clone());
            let key = prepare(rows, text, &grid)[0].unwrap();
            picture(rows.segments(key))
        };
        drawn(&mut rows, &mut text, "中 a");
        let second = drawn(&mut rows, &mut text, "文 a");
        assert_eq!(second, drawn(&mut Rows::default(), &mut text, "文 a"));
    }

    /// Random rows are drawn as before pieces were shared, with one cache for
    /// all of them. `SURFACE_RANDOM_ROWS` sets how many.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn random_rows_with_shared_pieces_are_drawn_as_before() {
        let rows = std::env::var("SURFACE_RANDOM_ROWS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(2000);
        let (mut text, family) = terminal_text();
        let mut pieces = Pieces::default();
        let mut next = random(650);
        for _ in 0..rows {
            let cells = random_row(&mut next);
            if cells.iter().all(|cell| cell.character == ' ') {
                continue;
            }
            let grid = one_row(cells, family.clone()).ligatures(next(2) == 0);
            before_and_now(&mut text, &mut pieces, &grid);
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn the_renderer_draws_a_shared_piece_in_the_color_of_its_cells() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let red = Color::rgb(200, 0, 0);
        let mut cells = wide_row("中 a");
        cells[0].foreground = red;
        let key = prepare(&mut rows, &mut text, &one_row(cells, family))[0].unwrap();
        let area = rows.segments(key)[0].text_area(0., 0., 10., 1., TextBounds::default());
        assert_eq!(area.default_color, glyphon::Color::rgba(200, 0, 0, 255));
    }

    /// A hit is only a hit when nothing that shapes the piece differs.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_piece_is_compared_in_all_that_shapes_it() {
        let (mut text, family) = terminal_text();
        let grid = one_row(wide_row("中"), family);
        let (style, cell) = metrics(&mut text, &grid);
        let row = inks(&grid, 0);
        let mut pieces = Pieces::default();
        pieces.segment(&mut text, &style, cell.width, true, &row[..1], 0);
        let content = &pieces.pieces.values().next().unwrap().content;
        let set = text.font_set;
        let flags = (true, false, false);
        assert!(content.is(set, &style, flags, &row[..1]));

        assert!(!content.is(set + 1, &style, flags, &row[..1]), "fonts");
        for flags in [
            (false, false, false),
            (true, true, false),
            (true, false, true),
        ] {
            assert!(!content.is(set, &style, flags, &row[..1]), "{flags:?}");
        }
        let changed = |change: fn(&mut TextStyle)| {
            let mut style = style.clone();
            change(&mut style);
            content.is(set, &style, flags, &row[..1])
        };
        assert!(!changed(|s| s.family = FontFamily::Default), "family");
        assert!(!changed(|s| s.font_size += 1.), "size");
        assert!(!changed(|s| s.line_height = Some(99.)), "line height");
        assert!(!changed(|s| s.weight = 700), "weight");
        for (character, extra) in [('文', None), ('中', Some("\u{301}"))] {
            let other = Cell::new(character, INK, Color::TRANSPARENT).flags(CellFlags::WIDE);
            let other = match extra {
                Some(extra) => other.with_extra(extra),
                None => other,
            };
            let other = inks(&one_row(vec![other, Cell::EMPTY], FontFamily::Default), 0);
            assert!(!content.is(set, &style, flags, &other[..1]), "{character}");
        }
    }

    /// The rows of the screen stay, and nothing of them is shaped again, while
    /// other rows fill a cache that is far over its limit.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_visible_row_is_not_shaped_again_while_other_rows_fill_the_cache() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::with_limit(1);
        let mut screen = |rows: &mut Rows, other: u32| {
            let mut cells = wide_row("中 a 文      ");
            let mut new = wide_row(&format!("字 {other:06}"));
            new.resize(cells.len(), Cell::EMPTY);
            cells.extend(new);
            let columns = cells.len() as u32 / 2;
            let grid = CellGrid::new(columns, 2, cells)
                .unwrap()
                .font_family(family.clone())
                .font_size(20.);
            prepare(rows, &mut text, &grid);
        };
        screen(&mut rows, 0);
        let first = rows.shaped();
        for other in 1..20 {
            screen(&mut rows, other);
        }
        assert_eq!(rows.shaped() - first, 19, "only the other row");
    }

    /// The pieces of a row that goes are as old as the row's last frame, and
    /// go before a row that was needed later.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn the_pieces_of_an_old_row_go_before_a_newer_row() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let old = one_row(wide_row("中 a"), family.clone());
        let new = one_row(wide_row("ab"), family.clone());
        let blank = one_row(wide_row(" "), family);
        let old = prepare(&mut rows, &mut text, &old)[0].unwrap();
        let new = prepare(&mut rows, &mut text, &new)[0].unwrap();
        prepare(&mut rows, &mut text, &blank);
        // One byte more than the old row: its piece has to go too.
        rows.limit = rows.held_bytes() - rows.rows[&old].bytes - 1;
        prepare(&mut rows, &mut text, &blank);
        assert!(!held(&rows, Some(old)));
        assert_eq!(rows.pieces.pieces.len(), 0);
        assert!(held(&rows, Some(new)), "the newer row stays");
    }

    /// A terminal that stays open fills its cache. A frame that adds a row
    /// then looks at a few rows on average, not at all of them.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_full_cache_looks_at_few_entries_for_a_new_row() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let row = |seed| screen(20, 1, false, seed, family.clone());
        for seed in 0..3000 {
            prepare(&mut rows, &mut text, &row(seed));
        }
        rows.limit = rows.held_bytes();
        rows.looked = 0;
        for seed in 3000..3400 {
            prepare(&mut rows, &mut text, &row(seed));
        }
        assert!(rows.rows.len() < 3100, "{}", rows.rows.len());
        let average = rows.looked / 400;
        assert!(average < 100, "{average} of {}", rows.rows.len());
    }

    /// A piece that is listed as the next to go and then shaped with again
    /// stays: the row that was needed later goes in its place.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_listed_piece_that_is_shaped_with_again_stays() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows::default();
        let trim_one_byte = |rows: &mut Rows| {
            rows.limit = rows.held_bytes() - 1;
            rows.begin_frame();
            rows.end_frame();
        };
        let first = prepare(
            &mut rows,
            &mut text,
            &one_row(wide_row("ab"), family.clone()),
        )[0];
        rows.begin_frame();
        lone_piece(&mut rows, &mut text, family.clone());
        rows.end_frame();
        let last = prepare(
            &mut rows,
            &mut text,
            &one_row(wide_row("cd"), family.clone()),
        )[0];
        // A frame goes by, so that the last row is not of the frame that lists.
        let pass = |rows: &mut Rows| {
            rows.begin_frame();
            rows.end_frame();
        };
        pass(&mut rows);
        // The first row goes, and the list keeps the piece and the last row.
        trim_one_byte(&mut rows);
        assert!(!held(&rows, first));
        rows.limit = CACHE_LIMIT_BYTES;
        rows.begin_frame();
        lone_piece(&mut rows, &mut text, family);
        rows.end_frame();
        pass(&mut rows);
        trim_one_byte(&mut rows);
        assert_eq!(rows.pieces.pieces.len(), 1);
        assert!(!held(&rows, last));
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_new_list_is_cut_to_its_size() {
        let (mut text, family) = terminal_text();
        let mut rows = Rows {
            listed: 2,
            ..Rows::default()
        };
        for seed in 0..10 {
            prepare(
                &mut rows,
                &mut text,
                &screen(20, 1, false, seed, family.clone()),
            );
        }
        rows.limit = rows.held_bytes() - 1;
        rows.begin_frame();
        // Two were listed and one of them went.
        assert_eq!(rows.oldest.len(), 1);
    }

    /// The bundled CJK face. Tuffy has no `中`.
    const CJK_BYTES: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Regular.otf");
    const CJK_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/NotoSansCJKtc-Regular.otf"
    );

    /// Tuffy and no other face, so `中` has no glyph.
    fn tuffy_only() -> (TextSystem, FontFamily) {
        let mut text = TextSystem::without_fonts();
        text.add_font(mono_font());
        (text, FontFamily::Named("Tuffm".into()))
    }

    /// The face and the glyph of each glyph of a row.
    fn faces(rows: &Rows, key: u64) -> Vec<(glyphon::fontdb::ID, u16)> {
        rows.segments(key)
            .iter()
            .flat_map(|segment| segment.buffer.layout_runs())
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| (glyph.font_id, glyph.glyph_id))
            .collect()
    }

    /// A row that was drawn before a face was added is drawn with that face.
    fn drawn_row_gets_the_added_face(add: impl FnOnce(&mut TextSystem)) {
        let (mut text, family) = tuffy_only();
        let mut rows = Rows::default();
        let only = grid(&["中"], family);
        let old = prepare(&mut rows, &mut text, &only)[0].unwrap();
        let before = faces(&rows, old);
        assert_eq!(before.len(), 1, "{before:?}");
        assert_eq!(before[0].1, 0, "no face has the character: glyph 0");

        add(&mut text);
        let new = prepare(&mut rows, &mut text, &only)[0].unwrap();
        let after = faces(&rows, new);
        assert_eq!(after.len(), 1, "{after:?}");
        assert_ne!(after[0].1, 0, "the added face has the character");
        assert_ne!(after[0].0, before[0].0, "and the glyph comes from it");
    }

    #[test]
    fn a_face_added_with_add_font_reaches_a_drawn_row() {
        drawn_row_gets_the_added_face(|text| text.add_font(CJK_BYTES.to_vec()));
    }

    #[test]
    fn a_face_added_with_add_shared_font_reaches_a_drawn_row() {
        drawn_row_gets_the_added_face(|text| text.add_shared_font(std::sync::Arc::new(CJK_BYTES)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_face_added_with_add_font_file_reaches_a_drawn_row() {
        drawn_row_gets_the_added_face(|text| text.add_font_file(CJK_PATH).unwrap());
    }

    /// Passes before the font change too: a row that is drawn again with the
    /// same fonts is found in the cache.
    #[test]
    fn a_frame_without_a_font_change_shapes_no_row_again() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let lines = grid(&["ab中", "cd"], family);
        prepare(&mut rows, &mut text, &lines);
        let shaped = rows.shaped();
        assert_eq!(shaped, 2);
        prepare(&mut rows, &mut text, &lines);
        assert_eq!(rows.shaped(), shaped);
    }

    /// The rows and the pieces of the old fonts go with the font change, not
    /// at the limit, and the counts are the sums of what is left.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_font_change_drops_the_rows_and_pieces_of_the_old_fonts_at_once() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let old = grid(&["ab中文", "cd中"], family.clone());
        prepare(&mut rows, &mut text, &old);
        assert_eq!(rows.rows.len(), 2);
        let held = rows.held_bytes();

        text.add_font(CJK_BYTES.to_vec());
        let same = grid(&["ab中文"], family);
        let key = prepare(&mut rows, &mut text, &same)[0].unwrap();
        assert_eq!(rows.rows.len(), 1, "the rows of the old fonts are gone");
        assert!(rows.rows.contains_key(&key));
        assert!(
            rows.pieces
                .pieces
                .values()
                .all(|piece| piece.content.font_set == text.font_set),
            "only the pieces of the new fonts are left"
        );
        assert!(rows.held_bytes() < held, "{} {held}", rows.held_bytes());
        recount(&rows);
    }

    /// A font that changes inside a frame keeps the rows of that frame, and
    /// the row that is prepared after it has the new fonts and another key.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn rows_of_the_frame_stay_when_the_fonts_change_in_it() {
        let (mut text, family) = mono_text();
        let mut rows = Rows::default();
        let lines = grid(&["ab中"], family);
        let (style, cell) = metrics(&mut text, &lines);
        rows.begin_frame();
        let old = rows
            .prepare(&mut text, &style, cell.width, &lines, 0)
            .unwrap();
        text.add_font(CJK_BYTES.to_vec());
        let new = rows
            .prepare(&mut text, &style, cell.width, &lines, 0)
            .unwrap();
        rows.end_frame();
        assert_ne!(old, new, "the key holds the set of fonts");
        assert!(!rows.segments(old).is_empty(), "a row of this frame stays");
        assert!(!rows.segments(new).is_empty());
        recount(&rows);
    }

    #[cfg(feature = "bundled-fonts")]
    fn random(mut x: u64) -> impl FnMut(usize) -> usize {
        move |below| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 33) as usize % below
        }
    }

    /// Up to eight words of several scripts, in two colors and three styles.
    #[cfg(feature = "bundled-fonts")]
    fn random_row(next: &mut impl FnMut(usize) -> usize) -> Vec<Cell> {
        const WORDS: [&str; 16] = [
            "中", "文", "漢字", "かな", "한글", "ＡＢ", "，", "abc", "0x1f", "é", "e\u{301}", "👍",
            "👍🏽", "א", "…", "->",
        ];
        let mut cells = Vec::new();
        for _ in 0..1 + next(8) {
            let color = [INK, Color::rgb(200, 0, 0)][next(2)];
            let flags = [CellFlags::default(), CellFlags::BOLD, CellFlags::ITALIC]
                [next(8).saturating_sub(5)];
            let mut word = wide_row(WORDS[next(WORDS.len())]);
            for cell in &mut word {
                cell.foreground = color;
                cell.flags |= flags;
            }
            // Sometimes one cell of a word differs.
            if next(10) == 0 {
                let at = next(word.len());
                word[at].foreground = Color::rgb(0, 0, 200);
            }
            cells.extend(word);
            if next(3) > 0 {
                cells.push(Cell::EMPTY);
            }
        }
        cells
    }

    /// The counts of the cache are the sums of what it holds.
    #[cfg(feature = "bundled-fonts")]
    fn recount(rows: &Rows) {
        let held: usize = rows
            .rows
            .values()
            .map(|row| {
                row.segments.capacity() * std::mem::size_of::<Segment>()
                    + row
                        .segments
                        .iter()
                        .filter(|segment| segment.shared.is_none())
                        .map(|segment| buffer_bytes(&segment.buffer))
                        .sum::<usize>()
            })
            .sum();
        assert_eq!(rows.bytes, held);
        let pieces: usize = rows.pieces.pieces.values().map(|piece| piece.bytes).sum();
        assert_eq!(rows.pieces.bytes, pieces);
        assert!(rows.oldest.len() <= rows.listed + 64);
    }

    /// Rows that come and go in a cache that is always full are drawn as
    /// without any cache, and the count stays right.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn random_rows_in_a_small_cache_are_drawn_as_without_it() {
        let frames = std::env::var("SURFACE_RANDOM_FRAMES")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(600);
        let (mut text, family) = terminal_text();
        let mut rows = Rows {
            listed: 8,
            ..Rows::with_limit(48 << 10)
        };
        let mut next = random(511);
        // Few different rows, so that many come back.
        let lines: Vec<Vec<Cell>> = (0..150)
            .map(|_| {
                let mut row = random_row(&mut next);
                row.resize(80, Cell::EMPTY);
                row
            })
            .collect();
        for frame in 0..frames {
            let count = 1 + next(4);
            let cells: Vec<Cell> = (0..count)
                .flat_map(|_| lines[next(lines.len())].clone())
                .collect();
            let grid = CellGrid::new(80, count as u32, cells)
                .unwrap()
                .font_family(family.clone())
                .font_size(20.);
            let keys = prepare(&mut rows, &mut text, &grid);
            let mut without = Rows {
                pieces: Pieces::unshared(),
                ..Rows::default()
            };
            let expected = prepare(&mut without, &mut text, &grid);
            for (key, other) in keys.iter().zip(&expected) {
                assert_eq!(key, other, "frame {frame}");
                if let Some(key) = key {
                    assert_eq!(
                        picture(rows.segments(*key)),
                        picture(without.segments(*key)),
                        "frame {frame}"
                    );
                }
            }
            recount(&rows);
        }
        assert!(rows.shaped() > frames, "rows went and came back");
    }

    /// With a list far shorter than the cache, the rows still go in the order
    /// in which they were last drawn.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn a_short_list_keeps_the_order_of_the_rows() {
        let (mut text, family) = terminal_text();
        let row = |seed| screen(20, 1, false, seed, family.clone());
        let mut rows = Rows {
            listed: 3,
            ..Rows::default()
        };
        let mut keys = Vec::new();
        for seed in 0..20 {
            keys.push(prepare(&mut rows, &mut text, &row(seed))[0].unwrap());
        }
        rows.limit = rows.held_bytes();
        // The oldest is drawn again after it was listed: it stays.
        prepare(&mut rows, &mut text, &row(20));
        assert!(!held(&rows, Some(keys[0])) && held(&rows, Some(keys[1])));
        prepare(&mut rows, &mut text, &row(1));
        for seed in 21..30 {
            prepare(&mut rows, &mut text, &row(seed));
        }
        assert!(held(&rows, Some(keys[1])), "drawn again");
        let gone = keys[2..]
            .iter()
            .take_while(|key| !held(&rows, Some(**key)))
            .count();
        assert!(gone >= 5, "{gone}");
        assert!(
            keys[2 + gone..].iter().all(|key| held(&rows, Some(*key))),
            "a newer row went before an older one"
        );
    }

    // Direct printable-ASCII monospace fast path (issue 696).

    /// `advance_text(600)` with `morx`/`feat` disabled too, so every platform
    /// has a pure `cmap` + uniform `hmtx` monospace font without shaping tables.
    #[cfg(feature = "bundled-fonts")]
    fn clean_mono_bytes() -> Vec<u8> {
        let mut bytes = mono_font();
        let count = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        for i in 0..count {
            let at = 12 + 16 * i;
            if [
                b"GPOS", b"GSUB", b"kern", b"kerx", b"morx", b"mort", b"feat",
            ]
            .iter()
            .any(|tag| &bytes[at..at + 4] == *tag)
            {
                bytes[at..at + 4].copy_from_slice(b"zzzz");
            }
        }
        bytes
    }

    #[cfg(feature = "bundled-fonts")]
    fn clean_mono_text() -> (TextSystem, FontFamily) {
        let mut text = TextSystem::default();
        text.add_font(clean_mono_bytes());
        text.add_font(include_bytes!("../assets/NotoSansCJKtc-Regular.otf").to_vec());
        (text, FontFamily::Named("Tuffm".into()))
    }

    /// Replace or append SFNT tables in a TTF byte slice.
    #[cfg(feature = "bundled-fonts")]
    fn font_with_tables(base: &[u8], overrides: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let count = u16::from_be_bytes([base[4], base[5]]) as usize;
        let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
        for i in 0..count {
            let at = 12 + 16 * i;
            let tag: [u8; 4] = base[at..at + 4].try_into().unwrap();
            if overrides.iter().any(|(ot, _)| *ot == &tag) {
                continue;
            }
            let off = u32::from_be_bytes(base[at + 8..at + 12].try_into().unwrap()) as usize;
            let len = u32::from_be_bytes(base[at + 12..at + 16].try_into().unwrap()) as usize;
            tables.push((tag, base[off..off + len].to_vec()));
        }
        for (tag, data) in overrides {
            tables.push((**tag, data.clone()));
        }
        tables.sort_by_key(|(tag, _)| *tag);
        let n = tables.len() as u16;
        let mut entry_selector = 0u16;
        let mut max_pow2 = 1u16;
        while max_pow2 * 2 <= n {
            max_pow2 *= 2;
            entry_selector += 1;
        }
        let search_range = max_pow2 * 16;
        let range_shift = n * 16 - search_range;
        let mut out = Vec::new();
        out.extend_from_slice(&base[0..4]);
        out.extend_from_slice(&n.to_be_bytes());
        out.extend_from_slice(&search_range.to_be_bytes());
        out.extend_from_slice(&entry_selector.to_be_bytes());
        out.extend_from_slice(&range_shift.to_be_bytes());
        let dir_start = out.len();
        out.resize(dir_start + tables.len() * 16, 0);
        for (i, (tag, data)) in tables.iter().enumerate() {
            while !out.len().is_multiple_of(4) {
                out.push(0);
            }
            let off = out.len() as u32;
            out.extend_from_slice(data);
            let mut sum = 0u32;
            let mut idx = 0;
            while idx < data.len() {
                let mut chunk = [0u8; 4];
                let end = (idx + 4).min(data.len());
                chunk[..end - idx].copy_from_slice(&data[idx..end]);
                sum = sum.wrapping_add(u32::from_be_bytes(chunk));
                idx += 4;
            }
            let rec = dir_start + i * 16;
            out[rec..rec + 4].copy_from_slice(tag);
            out[rec + 4..rec + 8].copy_from_slice(&sum.to_be_bytes());
            out[rec + 8..rec + 12].copy_from_slice(&off.to_be_bytes());
            out[rec + 12..rec + 16].copy_from_slice(&(data.len() as u32).to_be_bytes());
        }
        out
    }

    /// Reference glyph ID of an ASCII character in `clean_mono_bytes()`.
    #[cfg(feature = "bundled-fonts")]
    fn clean_mono_gid(ch: char) -> u16 {
        let (mut text, family) = clean_mono_text();
        let style = TextStyle {
            family,
            ..TextStyle::new(20.0)
        };
        let buf = text.cell_run(&style, false, &[(&ch.to_string(), None, false, false)]);
        buf.layout_runs().next().unwrap().glyphs[0].glyph_id
    }

    /// Build a `cmap` with Unicode BMP Format 4 (subtable 0) and Windows
    /// Unicode Full Format 12 (subtable 1) that match on every printable ASCII
    /// byte except `'A'`, which maps to `gid('B')` in Format 12.
    #[cfg(feature = "bundled-fonts")]
    fn cmap_with_mismatching_subtables() -> Vec<u8> {
        let gids: Vec<u16> = (0x20u8..=0x7Eu8)
            .map(|b| clean_mono_gid(char::from(b)))
            .collect();
        let gid_b = gids[(b'B' - 0x20) as usize];
        // Format 4 subtable for 0x20..=0x7E using explicit glyphIdArray.
        let mut fmt4 = Vec::new();
        let seg_count: u16 = 2;
        let len_fmt4 = 16 + seg_count as usize * 8 + gids.len() * 2;
        fmt4.extend_from_slice(&4u16.to_be_bytes()); // format
        fmt4.extend_from_slice(&(len_fmt4 as u16).to_be_bytes());
        fmt4.extend_from_slice(&0u16.to_be_bytes()); // language
        fmt4.extend_from_slice(&(seg_count * 2).to_be_bytes());
        fmt4.extend_from_slice(&4u16.to_be_bytes()); // searchRange
        fmt4.extend_from_slice(&1u16.to_be_bytes()); // entrySelector
        fmt4.extend_from_slice(&0u16.to_be_bytes()); // rangeShift
        fmt4.extend_from_slice(&0x007Eu16.to_be_bytes()); // endCode[0]
        fmt4.extend_from_slice(&0xFFFFu16.to_be_bytes()); // endCode[1]
        fmt4.extend_from_slice(&0u16.to_be_bytes()); // reservedPad
        fmt4.extend_from_slice(&0x0020u16.to_be_bytes()); // startCode[0]
        fmt4.extend_from_slice(&0xFFFFu16.to_be_bytes()); // startCode[1]
        fmt4.extend_from_slice(&0i16.to_be_bytes()); // idDelta[0]
        fmt4.extend_from_slice(&1i16.to_be_bytes()); // idDelta[1]
        fmt4.extend_from_slice(&4u16.to_be_bytes()); // idRangeOffset[0] -> jumps past [1]
        fmt4.extend_from_slice(&0u16.to_be_bytes()); // idRangeOffset[1]
        for &g in &gids {
            fmt4.extend_from_slice(&g.to_be_bytes());
        }
        // Format 12 subtable: one group per printable ASCII byte, except 'A' -> gid('B').
        let mut fmt12 = Vec::new();
        let num_groups = gids.len() as u32;
        let len_fmt12 = 16 + num_groups * 12;
        fmt12.extend_from_slice(&12u16.to_be_bytes()); // format
        fmt12.extend_from_slice(&0u16.to_be_bytes()); // reserved
        fmt12.extend_from_slice(&len_fmt12.to_be_bytes());
        fmt12.extend_from_slice(&0u32.to_be_bytes()); // language
        fmt12.extend_from_slice(&num_groups.to_be_bytes());
        for (i, &g) in gids.iter().enumerate() {
            let cp = 0x20u32 + i as u32;
            let mapped = if cp == u32::from(b'A') { gid_b } else { g };
            fmt12.extend_from_slice(&cp.to_be_bytes());
            fmt12.extend_from_slice(&cp.to_be_bytes());
            fmt12.extend_from_slice(&u32::from(mapped).to_be_bytes());
        }
        // Combine header + 2 encoding records.
        let fmt4_off = 4 + 2 * 8;
        let fmt12_off = fmt4_off + fmt4.len();
        let mut cmap = Vec::new();
        cmap.extend_from_slice(&0u16.to_be_bytes()); // version
        cmap.extend_from_slice(&2u16.to_be_bytes()); // numTables
                                                     // Subtable 0: Unicode BMP (found first by ttf-parser::Face::glyph_index).
        cmap.extend_from_slice(&0u16.to_be_bytes());
        cmap.extend_from_slice(&3u16.to_be_bytes());
        cmap.extend_from_slice(&(fmt4_off as u32).to_be_bytes());
        // Subtable 1: Windows Unicode Full (preferred by rustybuzz).
        cmap.extend_from_slice(&3u16.to_be_bytes());
        cmap.extend_from_slice(&10u16.to_be_bytes());
        cmap.extend_from_slice(&(fmt12_off as u32).to_be_bytes());
        cmap.extend_from_slice(&fmt4);
        cmap.extend_from_slice(&fmt12);
        cmap
    }

    /// Build a minimal GDEF v1.0 table that classifies `gid` as Mark (class 3).
    #[cfg(feature = "bundled-fonts")]
    fn gdef_marking_glyph(gid: u16) -> Vec<u8> {
        let mut gdef = Vec::new();
        gdef.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // major=1, minor=0
        gdef.extend_from_slice(&12u16.to_be_bytes()); // glyphClassDefOffset
        gdef.extend_from_slice(&0u16.to_be_bytes()); // attachListOffset
        gdef.extend_from_slice(&0u16.to_be_bytes()); // ligCaretListOffset
        gdef.extend_from_slice(&0u16.to_be_bytes()); // markAttachClassDefOffset
                                                     // ClassDefFormat1: 1 glyph = class 3 (Mark).
        gdef.extend_from_slice(&1u16.to_be_bytes()); // classFormat
        gdef.extend_from_slice(&gid.to_be_bytes()); // startGlyphID
        gdef.extend_from_slice(&1u16.to_be_bytes()); // glyphCount
        gdef.extend_from_slice(&3u16.to_be_bytes()); // classValueArray[0] = Mark
        gdef
    }

    /// Build `(feat, morx)` where a Ligature subtable is OFF by default
    /// (`default_flags = 0x1`, `subFeatureFlags = 0x2`) and is turned ON by the
    /// `enable_flags` of the `liga` OFF selector (`type = 1, setting = 3`),
    /// replacing `"ab"` with `'X'`.
    #[cfg(feature = "bundled-fonts")]
    fn feat_and_morx_enabled_by_liga_off() -> (Vec<u8>, Vec<u8>) {
        let gid_a = clean_mono_gid('a');
        let gid_b = clean_mono_gid('b');
        let gid_x = clean_mono_gid('X');
        assert_ne!(gid_a, gid_b);
        // `feat` v1.0 with feature type=1 (LIGATURES) and 2 settings.
        let mut feat = Vec::new();
        feat.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // version
        feat.extend_from_slice(&1u16.to_be_bytes()); // featureNameCount
        feat.extend_from_slice(&0u16.to_be_bytes()); // reserved1
        feat.extend_from_slice(&0u32.to_be_bytes()); // reserved2
                                                     // FeatureName 0
        feat.extend_from_slice(&1u16.to_be_bytes()); // feature = LIGATURES
        feat.extend_from_slice(&2u16.to_be_bytes()); // nSettings
        feat.extend_from_slice(&24u32.to_be_bytes()); // settingTableOffset
        feat.extend_from_slice(&0u16.to_be_bytes()); // featureFlags
        feat.extend_from_slice(&0u16.to_be_bytes()); // nameIndex
                                                     // SettingName 0 & 1
        feat.extend_from_slice(&2u16.to_be_bytes()); // COMMON_LIGATURES_ON
        feat.extend_from_slice(&0u16.to_be_bytes());
        feat.extend_from_slice(&3u16.to_be_bytes()); // COMMON_LIGATURES_OFF
        feat.extend_from_slice(&0u16.to_be_bytes());

        // `morx` v2 Ligature subtable:
        // Sorted glyph->class pairs (format 6 lookup).
        let mut pairs = [(gid_a, 4u16), (gid_b, 5u16)];
        pairs.sort_by_key(|(g, _)| *g);
        let mut class_table = Vec::new();
        class_table.extend_from_slice(&6u16.to_be_bytes()); // format 6
        class_table.extend_from_slice(&4u16.to_be_bytes()); // unitSize
        class_table.extend_from_slice(&3u16.to_be_bytes()); // nUnits (2 + sentinel)
        class_table.extend_from_slice(&8u16.to_be_bytes()); // searchRange
        class_table.extend_from_slice(&1u16.to_be_bytes()); // entrySelector
        class_table.extend_from_slice(&4u16.to_be_bytes()); // rangeShift
        for (g, cls) in pairs {
            class_table.extend_from_slice(&g.to_be_bytes());
            class_table.extend_from_slice(&cls.to_be_bytes());
        }
        class_table.extend_from_slice(&0xFFFFu16.to_be_bytes());
        class_table.extend_from_slice(&1u16.to_be_bytes());

        // State array: 3 states × 6 classes × u16.
        let n_classes: u32 = 6;
        let mut state_array = Vec::new();
        for st in 0..3u16 {
            for cls in 0..n_classes as u16 {
                let entry: u16 = match (st, cls) {
                    (2, 5) => 2, // seen 'a', got 'b' -> perform ligature
                    (_, 4) => 1, // got 'a' -> set component, go to state 2
                    _ => 0,
                };
                state_array.extend_from_slice(&entry.to_be_bytes());
            }
        }
        // Entry table: (newState: u16, flags: u16, ligActionIdx: u16).
        let mut entry_table = Vec::new();
        for (new_state, flags, extra) in [
            (0u16, 0x0000u16, 0u16), // 0: no-op
            (2u16, 0x8000u16, 0u16), // 1: SET_COMPONENT
            (0u16, 0xA000u16, 0u16), // 2: SET_COMPONENT | PERFORM_ACTION
        ] {
            entry_table.extend_from_slice(&new_state.to_be_bytes());
            entry_table.extend_from_slice(&flags.to_be_bytes());
            entry_table.extend_from_slice(&extra.to_be_bytes());
        }
        // Pad to 4 bytes before ligAction.
        while !(28 + class_table.len() + state_array.len() + entry_table.len()).is_multiple_of(4) {
            entry_table.push(0);
        }
        let mut lig_actions = Vec::new();
        let off_b = (-(i32::from(gid_b)) as u32) & 0x3FFF_FFFF;
        let off_a = (-(i32::from(gid_a)) as u32) & 0x3FFF_FFFF;
        lig_actions.extend_from_slice(&off_b.to_be_bytes());
        lig_actions.extend_from_slice(&(0xC000_0000u32 | off_a).to_be_bytes());
        let components = 0u16.to_be_bytes();
        let ligatures = gid_x.to_be_bytes();

        // STXHeader + Ligature offsets = 7 * 4 = 28 bytes (relative to subtable body start).
        let ct_off = 28u32;
        let sa_off = ct_off + class_table.len() as u32;
        let et_off = sa_off + state_array.len() as u32;
        let la_off = et_off + entry_table.len() as u32;
        let comp_off = la_off + lig_actions.len() as u32;
        let lig_off = comp_off + components.len() as u32;
        let mut sub_body = Vec::new();
        for v in [n_classes, ct_off, sa_off, et_off, la_off, comp_off, lig_off] {
            sub_body.extend_from_slice(&v.to_be_bytes());
        }
        sub_body.extend_from_slice(&class_table);
        sub_body.extend_from_slice(&state_array);
        sub_body.extend_from_slice(&entry_table);
        sub_body.extend_from_slice(&lig_actions);
        sub_body.extend_from_slice(&components);
        sub_body.extend_from_slice(&ligatures);
        while !sub_body.len().is_multiple_of(4) {
            sub_body.push(0);
        }
        let sub_len = (12 + sub_body.len()) as u32;
        let mut subtable = Vec::new();
        subtable.extend_from_slice(&sub_len.to_be_bytes());
        subtable.extend_from_slice(&0x0000_0002u32.to_be_bytes()); // Ligature, horizontal
        subtable.extend_from_slice(&0x0000_0002u32.to_be_bytes()); // subFeatureFlags (OFF by default)
        subtable.extend_from_slice(&sub_body);

        let chain_len = (16 + 12 + subtable.len()) as u32;
        let mut morx = Vec::new();
        morx.extend_from_slice(&2u16.to_be_bytes()); // version
        morx.extend_from_slice(&0u16.to_be_bytes()); // unused
        morx.extend_from_slice(&1u32.to_be_bytes()); // nChains
                                                     // Chain header
        morx.extend_from_slice(&0x0000_0001u32.to_be_bytes()); // defaultFlags
        morx.extend_from_slice(&chain_len.to_be_bytes());
        morx.extend_from_slice(&1u32.to_be_bytes()); // nFeatureEntries
        morx.extend_from_slice(&1u32.to_be_bytes()); // nSubtables
                                                     // Feature entry: type=1, setting=3 (liga OFF) enables 0x2.
        morx.extend_from_slice(&1u16.to_be_bytes()); // LIGATURES
        morx.extend_from_slice(&3u16.to_be_bytes()); // COMMON_LIGATURES_OFF
        morx.extend_from_slice(&0x0000_0002u32.to_be_bytes()); // enableFlags
        morx.extend_from_slice(&0xFFFF_FFFFu32.to_be_bytes()); // disableFlags
        morx.extend_from_slice(&subtable);
        (feat, morx)
    }

    /// Reference implementation of `shape`/`split` that always uses `shaped_run`
    /// (`cell_run`), never `ascii_run`.
    #[cfg(feature = "bundled-fonts")]
    #[allow(clippy::too_many_arguments)]
    fn shaped_shape(
        text: &mut TextSystem,
        pieces: &mut Pieces,
        style: &TextStyle,
        cell_width: f32,
        ligatures: bool,
        inks: &[Ink],
        column: u32,
        out: &mut Vec<Segment>,
    ) {
        let Some(first) = inks.iter().position(Ink::has_glyph) else {
            return;
        };
        let last = inks.iter().rposition(Ink::has_glyph).unwrap_or(first);
        let inks = &inks[first..=last];
        let column = column + first as u32;
        if let Some(at) = probe_at(inks) {
            let end = (at + 2).min(inks.len());
            let (probe_buf, _) =
                shaped_run(text, style, cell_width, ligatures, &inks[at..end], false);
            if misses_two_cells(&probe_buf, cell_width) {
                shaped_split(
                    text, pieces, style, cell_width, ligatures, inks, column, out,
                );
                return;
            }
        }
        let (buffer, aligned) = shaped_run(text, style, cell_width, ligatures, inks, true);
        if aligned || inks.len() == 1 {
            out.push(Segment::own(column, buffer));
            return;
        }
        shaped_split(
            text, pieces, style, cell_width, ligatures, inks, column, out,
        );
    }

    #[cfg(feature = "bundled-fonts")]
    #[allow(clippy::too_many_arguments)]
    fn shaped_split(
        text: &mut TextSystem,
        pieces: &mut Pieces,
        style: &TextStyle,
        cell_width: f32,
        ligatures: bool,
        inks: &[Ink],
        column: u32,
        out: &mut Vec<Segment>,
    ) {
        let ascii = |ink: &Ink| ink.character.is_ascii() && ink.extra.is_none();
        if inks.iter().all(ascii) {
            for (offset, ink) in inks.iter().enumerate().filter(|(_, ink)| ink.has_glyph()) {
                let (buffer, _) = shaped_run(
                    text,
                    style,
                    cell_width,
                    ligatures,
                    std::slice::from_ref(ink),
                    true,
                );
                out.push(Segment::own(column + offset as u32, buffer));
            }
            return;
        }
        let mut start = 0;
        while start < inks.len() {
            if ascii(&inks[start]) {
                let end = inks[start..]
                    .iter()
                    .position(|ink| !ascii(ink))
                    .map_or(inks.len(), |offset| start + offset);
                shaped_shape(
                    text,
                    pieces,
                    style,
                    cell_width,
                    ligatures,
                    &inks[start..end],
                    column + start as u32,
                    out,
                );
                start = end;
            } else {
                let mut end = (start + if inks[start].wide { 2 } else { 1 }).min(inks.len());
                let mut last_idx = start;
                if matches!(inks[start].character, '\u{1F1E6}'..='\u{1F1FF}')
                    && end < inks.len()
                    && matches!(inks[end].character, '\u{1F1E6}'..='\u{1F1FF}')
                {
                    last_idx = end;
                    end = (end + if inks[end].wide { 2 } else { 1 }).min(inks.len());
                }
                while end < inks.len() {
                    let ends_with_zwj = inks[last_idx]
                        .extra
                        .as_deref()
                        .is_some_and(|extra| extra.ends_with('\u{200D}'));
                    let next_is_skin_tone =
                        matches!(inks[end].character, '\u{1F3FB}'..='\u{1F3FF}');
                    if (ends_with_zwj || next_is_skin_tone) && inks[end].has_glyph() {
                        last_idx = end;
                        end = (end + if inks[end].wide { 2 } else { 1 }).min(inks.len());
                    } else {
                        break;
                    }
                }
                let (buffer, _) =
                    shaped_run(text, style, cell_width, ligatures, &inks[start..end], true);
                out.push(Segment::own(column + start as u32, buffer));
                start = end;
            }
        }
    }

    /// Reference implementation of `run` that always goes through `cell_run`.
    #[cfg(feature = "bundled-fonts")]
    fn shaped_run(
        text: &mut TextSystem,
        style: &TextStyle,
        cell_width: f32,
        ligatures: bool,
        inks: &[Ink],
        colored: bool,
    ) -> (Buffer, bool) {
        let mut string = String::new();
        let mut columns = Vec::with_capacity(inks.len());
        let mut spans: Vec<(Range<usize>, Color, bool, bool)> = Vec::new();
        for (column, ink) in inks.iter().enumerate() {
            if column > 0 && inks[column - 1].wide {
                continue;
            }
            let start = string.len();
            columns.push((start, column));
            string.push(ink.character);
            if let Some(extra) = &ink.extra {
                string.push_str(extra);
            }
            match spans.last_mut() {
                Some((range, color, bold, italic))
                    if !ink.has_glyph()
                        || (*color == ink.color && *bold == ink.bold && *italic == ink.italic) =>
                {
                    range.end = string.len();
                }
                _ => spans.push((start..string.len(), ink.color, ink.bold, ink.italic)),
            }
        }
        let spans: Vec<(&str, Option<Color>, bool, bool)> = spans
            .iter()
            .map(|(range, color, bold, italic)| {
                let color = colored.then_some(*color);
                (&string[range.clone()], color, *bold, *italic)
            })
            .collect();
        let buffer = text.cell_run(style, ligatures, &spans);
        let mut lines = 0;
        let mut aligned = true;
        for line in buffer.layout_runs() {
            lines += 1;
            for glyph in line.glyphs {
                let Ok(index) = columns.binary_search_by_key(&glyph.start, |(start, _)| *start)
                else {
                    continue;
                };
                let expected = columns[index].1 as f32 * cell_width;
                aligned &= (glyph.x - expected).abs() <= COLUMN_TOLERANCE;
            }
        }
        (buffer, aligned && lines <= 1)
    }

    #[cfg(feature = "bundled-fonts")]
    fn styled_ascii_row() -> Vec<Cell> {
        let mut cells = Vec::new();
        let palette = [
            Color::rgb(220, 220, 220),
            Color::rgb(120, 200, 255),
            Color::rgb(255, 160, 80),
            Color::rgb(160, 240, 140),
        ];
        // Leading blank, all printable ASCII (0x20..=0x7E) in mixed colors/styles,
        // and trailing blank.
        cells.push(Cell::new(' ', palette[0], Color::TRANSPARENT));
        for (i, byte) in (0x20u8..=0x7Eu8).enumerate() {
            let color = palette[(i / 5) % palette.len()];
            let mut flags = CellFlags::NONE;
            if (i / 10) % 2 == 1 {
                flags |= CellFlags::BOLD;
            }
            if (i / 7) % 3 == 1 {
                flags |= CellFlags::ITALIC;
            }
            cells.push(Cell::new(char::from(byte), color, Color::TRANSPARENT).flags(flags));
        }
        cells.push(Cell::new(' ', palette[0], Color::TRANSPARENT));
        cells
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn printable_ascii_in_a_clean_monospace_face_skips_cell_run() {
        let (mut text, family) = clean_mono_text();
        for ligatures in [false, true] {
            let grid = one_row(styled_ascii_row(), family.clone()).ligatures(ligatures);
            let mut rows = Rows::default();
            let runs = runs_of(&mut rows, &mut text, &grid);
            assert_eq!(runs, 0, "ligatures={ligatures}");
            // Verify bytes do not exceed the shaped buffer.
            let (style, cell) = metrics(&mut text, &grid);
            let inks = inks(&grid, 0);
            let first = inks.iter().position(Ink::has_glyph).unwrap();
            let last = inks.iter().rposition(Ink::has_glyph).unwrap();
            let row = &inks[first..=last];
            let (direct, direct_aligned) = run(&mut text, &style, cell.width, ligatures, row, true);
            let (mut old, old_aligned) =
                shaped_run(&mut text, &style, cell.width, ligatures, row, true);
            old.discard_shaping();
            assert_eq!(direct_aligned, old_aligned, "ligatures={ligatures}");
            assert!(
                buffer_bytes(&direct) <= buffer_bytes(&old),
                "direct {} > old {}",
                buffer_bytes(&direct),
                buffer_bytes(&old)
            );
        }
        // In a mixed ASCII + Chinese row, only the Han pieces call `cell_run`.
        let grid = one_row(wide_row("cargo 中文 build 漢字"), family);
        let mut rows = Rows::default();
        let runs = runs_of(&mut rows, &mut text, &grid);
        assert!(
            runs <= 5,
            "expected at most probe + 4 Han pieces, got {runs}"
        );
        #[cfg(target_os = "macos")]
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/Menlo.ttc") {
            let mut menlo = TextSystem::default();
            menlo.add_font(bytes);
            menlo.add_font(include_bytes!("../assets/NotoSansCJKtc-Regular.otf").to_vec());
            let family = FontFamily::Named("Menlo".into());
            for ligatures in [false, true] {
                let grid = one_row(styled_ascii_row(), family.clone()).ligatures(ligatures);
                let mut rows = Rows::default();
                let runs = runs_of(&mut rows, &mut menlo, &grid);
                assert_eq!(runs, 0, "menlo ligatures={ligatures}");
            }
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn direct_ascii_matches_shaper_across_scripts_styles_and_faces() {
        let (mut clean_text, clean_family) = clean_mono_text();
        let (mut mono_text, mono_family) = terminal_text();
        let mut prop_text = TextSystem::default();
        let prop_family = FontFamily::Default;

        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut cases: Vec<(String, &mut TextSystem, FontFamily)> = vec![
            ("clean-mono".into(), &mut clean_text, clean_family),
            ("tuffy-mono".into(), &mut mono_text, mono_family),
            ("proportional".into(), &mut prop_text, prop_family),
        ];
        #[cfg(target_os = "macos")]
        let mut menlo_text = TextSystem::default();
        #[cfg(target_os = "macos")]
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/Menlo.ttc") {
            menlo_text.add_font(bytes);
            menlo_text.add_font(include_bytes!("../assets/NotoSansCJKtc-Regular.otf").to_vec());
            cases.push((
                "menlo".into(),
                &mut menlo_text,
                FontFamily::Named("Menlo".into()),
            ));
        }

        let lines: Vec<(&str, Vec<Cell>)> = vec![
            ("all-ascii-styled", styled_ascii_row()),
            (
                "ascii-ligatures",
                wide_row("fi fl ffi === -> != <= >= foo bar"),
            ),
            (
                "ascii-single-color",
                wide_row("cargo build --release 0123456789"),
            ),
            ("chinese", wide_row("中文 cargo 終端機 let 漢字")),
            ("hebrew", wide_row("שלום ab שלום אבג")),
            ("combining", {
                let mut row = wide_row("e a x");
                row[0] = row[0].clone().with_extra("\u{301}");
                row[2] = row[2].clone().with_extra("\u{300}");
                row
            }),
            ("emoji", wide_row("👍 👨‍💻 🇹🇼 x")),
            ("bold-italic", {
                let mut row = wide_row("plain bold italic both");
                for cell in &mut row[6..10] {
                    cell.flags |= CellFlags::BOLD;
                }
                for cell in &mut row[11..17] {
                    cell.flags |= CellFlags::ITALIC;
                }
                for cell in &mut row[18..22] {
                    cell.flags |= CellFlags::BOLD | CellFlags::ITALIC;
                }
                row
            }),
        ];

        for (face_name, text, family) in cases {
            for ligatures in [false, true] {
                for (line_name, cells) in &lines {
                    let grid = one_row(cells.clone(), family.clone()).ligatures(ligatures);
                    let (style, cell) = metrics(text, &grid);
                    let inks = inks(&grid, 0);
                    let Some(first) = inks.iter().position(Ink::has_glyph) else {
                        continue;
                    };
                    let last = inks.iter().rposition(Ink::has_glyph).unwrap();
                    let row = &inks[first..=last];
                    for colored in [true, false] {
                        let (got, got_aligned) =
                            run(text, &style, cell.width, ligatures, row, colored);
                        let (exp, exp_aligned) =
                            shaped_run(text, &style, cell.width, ligatures, row, colored);
                        assert_eq!(
                            got_aligned, exp_aligned,
                            "{face_name} {line_name} lig={ligatures} colored={colored}"
                        );
                        let got_pic = picture(&[Segment::own(first as u32, got.clone())]);
                        let exp_pic = picture(&[Segment::own(first as u32, exp.clone())]);
                        assert_eq!(
                            got_pic, exp_pic,
                            "{face_name} {line_name} lig={ligatures} colored={colored}"
                        );
                        let got_w: Vec<f32> = got.layout_runs().map(|r| r.line_w).collect();
                        let exp_w: Vec<f32> = exp.layout_runs().map(|r| r.line_w).collect();
                        assert_eq!(
                            got_w, exp_w,
                            "{face_name} {line_name} lig={ligatures} colored={colored}"
                        );
                    }
                }
            }
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn two_cmap_subtables_mismatch_matches_shaper() {
        let font = font_with_tables(
            &clean_mono_bytes(),
            &[(b"cmap", cmap_with_mismatching_subtables())],
        );
        let mut text = TextSystem::default();
        text.add_font(font);
        let family = FontFamily::Named("Tuffm".into());
        let grid = one_row(wide_row(" 0 A B"), family);
        let (style, cell) = metrics(&mut text, &grid);
        let inks = inks(&grid, 0);
        let (got, got_aligned) = run(&mut text, &style, cell.width, false, &inks, true);
        let (exp, exp_aligned) = shaped_run(&mut text, &style, cell.width, false, &inks, true);
        let a_gid = exp.layout_runs().next().unwrap().glyphs[3].glyph_id;
        let b_gid = exp.layout_runs().next().unwrap().glyphs[5].glyph_id;
        assert_eq!(a_gid, b_gid, "Format 12 subtable should map 'A' to 'B'");
        assert_eq!(got_aligned, exp_aligned);
        assert_eq!(
            picture(&[Segment::own(0, got)]),
            picture(&[Segment::own(0, exp)])
        );
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn gdef_mark_ascii_matches_shaper() {
        let gid_a = clean_mono_gid('a');
        let font = font_with_tables(&clean_mono_bytes(), &[(b"GDEF", gdef_marking_glyph(gid_a))]);
        let mut text = TextSystem::default();
        text.add_font(font);
        let family = FontFamily::Named("Tuffm".into());
        let grid = one_row(wide_row("x a z"), family);
        let (style, cell) = metrics(&mut text, &grid);
        let inks = inks(&grid, 0);
        let (got, got_aligned) = run(&mut text, &style, cell.width, false, &inks, true);
        let (exp, exp_aligned) = shaped_run(&mut text, &style, cell.width, false, &inks, true);
        assert_eq!(
            exp.layout_runs().next().unwrap().glyphs[2].w,
            0.0,
            "GDEF Mark should zero 'a' advance"
        );
        assert_eq!(got_aligned, exp_aligned);
        assert_eq!(
            picture(&[Segment::own(0, got)]),
            picture(&[Segment::own(0, exp)])
        );
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn morx_enabled_by_liga_off_matches_shaper_on_same_text_system() {
        let (feat, morx) = feat_and_morx_enabled_by_liga_off();
        let font = font_with_tables(&clean_mono_bytes(), &[(b"feat", feat), (b"morx", morx)]);
        let mut text = TextSystem::default();
        text.add_font(font);
        let family = FontFamily::Named("Tuffm".into());
        let gid_x = clean_mono_gid('X');
        for ligatures in [true, false] {
            let grid = one_row(wide_row("ab c"), family.clone()).ligatures(ligatures);
            let (style, cell) = metrics(&mut text, &grid);
            let inks = inks(&grid, 0);
            let (got, got_aligned) = run(&mut text, &style, cell.width, ligatures, &inks, true);
            let (exp, exp_aligned) =
                shaped_run(&mut text, &style, cell.width, ligatures, &inks, true);
            let first_gid = exp.layout_runs().next().unwrap().glyphs[0].glyph_id;
            if ligatures {
                assert_ne!(first_gid, gid_x, "default flags leave subtable OFF");
            } else {
                assert_eq!(
                    first_gid, gid_x,
                    "liga OFF enable_flags turns subtable ON and replaces 'ab' with 'X'"
                );
            }
            assert_eq!(got_aligned, exp_aligned, "ligatures={ligatures}");
            assert_eq!(
                picture(&[Segment::own(0, got)]),
                picture(&[Segment::own(0, exp)]),
                "ligatures={ligatures}"
            );
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn direct_ascii_matches_shaper_after_full_shape_and_split() {
        let (mut clean_text, clean_family) = clean_mono_text();
        let (mut mono_text, mono_family) = terminal_text();
        let mut prop_text = TextSystem::default();
        let prop_family = FontFamily::Default;

        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut cases: Vec<(String, &mut TextSystem, FontFamily)> = vec![
            ("clean-mono".into(), &mut clean_text, clean_family),
            ("tuffy-mono".into(), &mut mono_text, mono_family),
            ("proportional".into(), &mut prop_text, prop_family),
        ];
        #[cfg(target_os = "macos")]
        let mut menlo_text = TextSystem::default();
        #[cfg(target_os = "macos")]
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/Menlo.ttc") {
            menlo_text.add_font(bytes);
            menlo_text.add_font(include_bytes!("../assets/NotoSansCJKtc-Regular.otf").to_vec());
            cases.push((
                "menlo".into(),
                &mut menlo_text,
                FontFamily::Named("Menlo".into()),
            ));
        }

        let lines: Vec<(&str, Vec<Cell>)> = vec![
            ("all-ascii-styled", styled_ascii_row()),
            (
                "ascii-ligatures",
                wide_row("fi fl ffi === -> != <= >= foo bar"),
            ),
            ("chinese-mixed", wide_row("cargo 中文 build 漢字 let")),
            ("hebrew-mixed", wide_row("שלום ab שלום אבג")),
            ("combining", {
                let mut row = wide_row("e a x");
                row[0] = row[0].clone().with_extra("\u{301}");
                row[2] = row[2].clone().with_extra("\u{300}");
                row
            }),
            ("emoji-mixed", wide_row("abc 👍 👨‍💻 🇹🇼 xyz")),
            ("bold-italic", {
                let mut row = wide_row("plain bold italic both");
                for cell in &mut row[6..10] {
                    cell.flags |= CellFlags::BOLD;
                }
                for cell in &mut row[11..17] {
                    cell.flags |= CellFlags::ITALIC;
                }
                for cell in &mut row[18..22] {
                    cell.flags |= CellFlags::BOLD | CellFlags::ITALIC;
                }
                row
            }),
        ];

        for (face_name, text, family) in cases {
            for ligatures in [false, true] {
                for (line_name, cells) in &lines {
                    let grid = one_row(cells.clone(), family.clone()).ligatures(ligatures);
                    let (style, cell) = metrics(text, &grid);
                    let inks = inks(&grid, 0);
                    let mut got = Vec::new();
                    let before_got = text.cell_runs;
                    shape(
                        text,
                        &mut Pieces::default(),
                        &style,
                        cell.width,
                        ligatures,
                        &inks,
                        0,
                        &mut got,
                    );
                    let got_runs = text.cell_runs - before_got;
                    let mut exp = Vec::new();
                    let before_exp = text.cell_runs;
                    shaped_shape(
                        text,
                        &mut Pieces::default(),
                        &style,
                        cell.width,
                        ligatures,
                        &inks,
                        0,
                        &mut exp,
                    );
                    let exp_runs = text.cell_runs - before_exp;
                    if face_name == "clean-mono" && *line_name == "chinese-mixed" {
                        assert!(
                            got_runs < exp_runs,
                            "expected ASCII stretches in mixed Chinese row to skip cell_run: got {got_runs}, exp {exp_runs}"
                        );
                    }
                    assert_eq!(
                        picture(&got),
                        picture(&exp),
                        "{face_name} {line_name} lig={ligatures}"
                    );
                }
            }
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn fractional_font_size_matches_glyph_positions() {
        let (mut text, family) = clean_mono_text();
        let grid = CellGrid::new(8, 1, wide_row("abcd efg"))
            .unwrap()
            .font_family(family)
            .font_size(13.3);
        let (style, cell) = metrics(&mut text, &grid);
        let inks = inks(&grid, 0);
        let (got, got_aligned) = run(&mut text, &style, cell.width, false, &inks, true);
        let (exp, exp_aligned) = shaped_run(&mut text, &style, cell.width, false, &inks, true);
        assert_eq!(got_aligned, exp_aligned);
        assert_eq!(
            picture(&[Segment::own(0, got)]),
            picture(&[Segment::own(0, exp)])
        );
    }
}
