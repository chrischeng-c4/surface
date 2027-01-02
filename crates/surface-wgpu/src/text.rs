use crate::cell_grid::Strike;
use crate::text_cache::{enforce_shared_large_budget, BoundedCache, CacheKey};
use glyphon::{
    cosmic_text::{
        ttf_parser::{feat, morx, GlyphId},
        Align, AttrsList, BufferLine, CacheKeyFlags, LayoutGlyph, LayoutLine, LineEnding, LineIter,
        ShapeBuffer, ShapeLine,
    },
    fontdb::{Stretch, Style},
};
use glyphon::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, Wrap};
use std::hash::{Hash, Hasher};

/// Fast non-cryptographic 64-bit word-wise hasher for internal cache lookups.
/// Every cache hit still verifies full key equality via `CacheKey::matches`.
struct FastHasher(u64);

impl FastHasher {
    const K: u64 = 0x517c_c1b7_2722_0a95;

    #[inline]
    fn new() -> Self {
        Self(0)
    }

    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(Self::K);
    }
}

impl Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            let chunk = u64::from_ne_bytes(bytes[..8].try_into().expect("8 bytes"));
            self.add(chunk);
            bytes = &bytes[8..];
        }
        if bytes.len() >= 4 {
            let chunk = u32::from_ne_bytes(bytes[..4].try_into().expect("4 bytes"));
            self.add(u64::from(chunk));
            bytes = &bytes[4..];
        }
        if bytes.len() >= 2 {
            let chunk = u16::from_ne_bytes(bytes[..2].try_into().expect("2 bytes"));
            self.add(u64::from(chunk));
            bytes = &bytes[2..];
        }
        if let Some(&b) = bytes.first() {
            self.add(u64::from(b));
        }
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(u64::from(i));
    }

    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.add(u64::from(i));
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(u64::from(i));
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
}
use std::mem::size_of;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
#[cfg(feature = "bundled-fonts")]
use std::sync::{Mutex, PoisonError};
use surface::{
    CellMetrics, Color, FontFamily, Rect, TextAlignment, TextCluster, TextLayout, TextMeasurer,
    TextStyle,
};
use unicode_segmentation::UnicodeSegmentation;

/// The bundled default family. The sans-serif alias names the default family:
/// `FontFamily::Default` shapes with it, and `add_font` only widens its
/// weights for faces that carry its name. Without `bundled-fonts` the first
/// face a caller adds names the default family.
#[cfg(feature = "bundled-fonts")]
const DEFAULT_FAMILY: &str = "Tuffy";
const CJK_FAMILY: &str = "Noto Sans CJK TC";
// This in-memory name is not an OpenType family name. It keeps the bundled
// face distinct from a caller's subsequently added same-family face.
const BUNDLED_MEDIUM_FAMILY: &str = "\0surface-bundled-cjk-medium";
#[cfg(feature = "bundled-fonts")]
#[cfg(target_arch = "wasm32")]
const CJK_FONT: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Subset.otf");
#[cfg(feature = "bundled-fonts")]
#[cfg(not(target_arch = "wasm32"))]
const CJK_FONT: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Regular.otf");
#[cfg(feature = "bundled-fonts")]
#[cfg(target_arch = "wasm32")]
const CJK_MEDIUM: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Medium-Subset.otf");
#[cfg(feature = "bundled-fonts")]
#[cfg(not(target_arch = "wasm32"))]
const CJK_MEDIUM: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Medium.otf");
#[cfg(feature = "bundled-fonts")]
#[cfg(target_arch = "wasm32")]
const CJK_BOLD: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Bold-Subset.otf");
#[cfg(feature = "bundled-fonts")]
#[cfg(not(target_arch = "wasm32"))]
const CJK_BOLD: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Bold.otf");

/// Shared deterministic fonts and shaping for layout and both renderer hosts.
///
/// System fonts are never loaded, on native or in the browser, so a frame does
/// not depend on the machine. To use an installed font, read its file and pass
/// the bytes to `add_font`.
///
/// # Without `bundled-fonts`
///
/// `TextSystem::default()` holds no font and embeds no font bytes.
///
/// * The first face added with normal style and stretch names the default
///   family, which `FontFamily::Default` and a missing `FontFamily::Named` use.
///   Add the font meant as the default first. Every later face of that family
///   adds its weight to the weights default text can request. Other faces are
///   reached by name and as glyph fallback, for example a CJK font.
/// * Until such a face is added, nothing panics and nothing is drawn. Each
///   hard line is one row of the line height and no width, without soft
///   wrapping. Each grapheme still has a caret stop, at the row's alignment
///   edge. `missing_glyphs` counts every grapheme except line breaks, and a
///   cell grid column is 0.6 of the font size.
/// * With fonts that lack a glyph, the shaper draws the fallback glyph of one
///   of them (usually an empty box) and `missing_glyphs` counts it.
///
/// The rest of this comment describes the bundled fonts.
///
/// Line height, weight and family reach the shaper. Letter spacing is part of
/// `TextStyle` but cosmic-text 0.12 cannot apply it, so it does not change
/// measurement or painting.
///
/// The default font database includes a CJK Bold face. How a request reaches
/// a face follows from how cosmic-text 0.12.1 matches faces.
/// `FontSystem::get_font_matches` keeps every face with
/// the right style and stretch and orders them by weight distance. Family
/// lookup then uses only faces at distance zero: `default_font_match_key`, the
/// script fallbacks and the common fallbacks all filter on
/// `font_weight_diff == 0`. Only the last resort, which ignores the family
/// name, takes a nearer weight. So a family is honored only when its face is
/// asked for by the exact weight the face declares. This type resolves the
/// weight itself, so that choice is explicit and deterministic.
///
/// * `FontFamily::Named(name)` takes the faces that carry `name` and asks for
///   the declared weight nearest to the request, preferring the lighter one on
///   a tie. `Named("Tuffy")` therefore shapes with Tuffy at any weight. Tuffy
///   declares weight 500, so a plain request for 400 would have missed it and
///   shaped with Noto Sans CJK TC. A name that no face carries shapes like the
///   default family.
/// * `FontFamily::Default` keeps the shaping that text had before text styles
///   existed.
///   - Regular text uses Noto Sans CJK TC for Latin and CJK alike, and Bold
///     requests use the same family's Bold face.
///   - Tuffy declares weight 500, but it is a separate typeface from Noto. An
///     upright face added with `add_font` under the name Tuffy joins the
///     default family, and a request for its weight selects it. An italic
///     face of that name serves italic text only.
///   - Without such a face, a request nearest 700 selects Noto Bold, an exact
///     500 request selects Noto Medium, and others take the nearest of the
///     weights that the default family has.
///   - A face added under another name does not replace Noto, also when its
///     name is in a fallback list of the platform (Menlo, Segoe UI, DejaVu
///     Sans). It draws characters that Noto Sans CJK TC does not have; a face
///     of the fallback list is tried before Tuffy, which has a few letters
///     that Noto lacks (`Ą ę Ł ő`, some Greek and Cyrillic).
///   - When the face given to `with_cjk_font` is not of weight 400, added
///     faces of weight 400 are tried for missing characters in the order they
///     were added, not in the order of the fallback list. When it is a
///     collection, its first regular face is the one named after an add, also
///     for scripts that another of its faces served before.
/// * A monospace `TextSpan` asks for the family `monospace`. While no face
///   has that name, its regular text comes from whatever the fallback lists
///   find, so it depends on the added faces (issue 671).
/// * Noto has no glyph for letters such as `ź Ć ż`. The shaper draws the
///   letter and a mark, and places the mark over the letter.
/// * With Noto, U+FE0F after some symbols gives an empty box (issue 677).
pub struct TextSystem {
    pub(crate) fonts: FontSystem,
    /// Sorted weights for the sans-serif alias, including the regular fallback.
    weights: Vec<u16>,
    bundled_bold: bool,
    bundled_medium: Option<glyphon::fontdb::ID>,
    /// The family and the weight of the face that draws regular default text
    /// of the bundled fonts. `None` without them.
    regular_face: Option<(&'static str, u16)>,
    /// Whether the default family has a face that the shaper takes for
    /// regular text.
    default_regular: bool,
    /// Whether `add_font` or one of its like has added a face. Until then no
    /// face can take the place of another, and text is asked for as before.
    added_faces: bool,
    /// `None` only without `bundled-fonts`, until a usable face is added.
    /// Nothing can be shaped while it is `None`.
    default_family: Option<String>,
    /// Lightweight cache of measured plain-text sizes (no shaped lines).
    size_cache: BoundedCache<PlainTextKey, SizeEntry>,
    /// Level-1 cache of shaped plain-text paragraphs (no width or alignment).
    shaped_cache: BoundedCache<PlainTextKey, ShapedText>,
    /// Level-2 cache of laid-out plain-text `Buffer`s for paint and `text_layout`.
    layout_cache: BoundedCache<PlainLayoutKey, Arc<Buffer>>,
    /// Lightweight cache of measured styled-span sizes (no shaped lines).
    span_size_cache: BoundedCache<SpanShapeKey, SizeEntry>,
    /// Level-1 cache of shaped styled-span paragraphs (no width or default color).
    span_shaped_cache: BoundedCache<SpanShapeKey, ShapedText>,
    /// Level-2 cache of laid-out styled-span `Buffer`s for painting `RichText`.
    span_layout_cache: BoundedCache<SpanLayoutKey, Arc<Buffer>>,
    /// Monotonic counter incremented on every `TextSystem` cache lookup.
    lookup_tick: u64,
    /// True when any cache's large pool currently holds an over-budget huge entry.
    pub(crate) has_huge_entry: bool,
    /// Reusable scratch buffer for shaping and layout.
    pub(crate) layout_scratch: ShapeBuffer,
    /// Reusable layout line buffer for size-only measurements.
    layout_lines: Vec<LayoutLine>,
    /// A number that no other set of fonts has. It is part of the key of a
    /// shared piece of a character grid.
    pub(crate) font_set: u64,
    /// Cached printable-ASCII fast-path metadata per `(font_id, ligatures)`
    /// (cleared when `font_set` changes).
    ascii_faces: std::collections::HashMap<(glyphon::fontdb::ID, bool), Option<AsciiFace>>,
    /// The lines of the texts that wrap at words.
    pub(crate) wrapped_cache: crate::wrapped_text::WrappedCache,
    #[cfg(all(test, feature = "bundled-fonts"))]
    size_cache_hits: u64,
    #[cfg(all(test, feature = "bundled-fonts"))]
    shaped_cache_hits: u64,
    #[cfg(all(test, feature = "bundled-fonts"))]
    shaped_cache_misses: u64,
    #[cfg(all(test, feature = "bundled-fonts"))]
    layout_cache_hits: u64,
    /// The calls of `cell_run`.
    #[cfg(test)]
    pub(crate) cell_runs: u64,
}

/// Maximum entries kept in the plain-text size cache main pool.
const SIZE_CACHE_CAPACITY: usize = 8_192;
/// Maximum heap bytes kept in the plain-text size cache main pool.
const SIZE_CACHE_MAX_BYTES: usize = 4 << 20;
/// Single-entry threshold above which a size entry goes to the large pool.
const SIZE_ENTRY_MAX_BYTES: usize = 256 << 10;
/// Large-pool byte budget for plain-text and styled-span size caches.
const SIZE_LARGE_MAX_BYTES: usize = 1 << 20;
/// Maximum entries kept in the Level-1 plain-text shaped-lines cache.
pub(crate) const SHAPED_CACHE_CAPACITY: usize = 4_096;
/// Maximum heap bytes kept in the Level-1 plain-text shaped-lines cache main pool.
const SHAPED_CACHE_MAX_BYTES: usize = 8 << 20;
/// Single-entry threshold above which a shaped text goes to the large pool.
const SHAPED_ENTRY_MAX_BYTES: usize = 512 << 10;
/// Maximum entries kept in the Level-2 plain-text laid-out `Buffer` cache.
const LAYOUT_CACHE_CAPACITY: usize = 2_048;
/// Maximum heap bytes kept in the Level-2 plain-text laid-out `Buffer` cache main pool.
const LAYOUT_CACHE_MAX_BYTES: usize = 4 << 20;
/// Single-entry threshold above which a laid-out buffer goes to the large pool.
const LAYOUT_ENTRY_MAX_BYTES: usize = 256 << 10;
/// Shared large-pool byte budget for each `(shaped, laid-out)` pair
/// (previously 24 MiB shaped + 16 MiB laid out = 40 MiB total).
const SHARED_LARGE_MAX_BYTES: usize = 40 << 20;
/// Idle-expiry thresholds so unused huge entries in the shared pool still drop
/// after `HUGE_ENTRY_IDLE_LOOKUPS` lookups without use.
const SHAPED_HUGE_EXPIRE_BYTES: usize = 24 << 20;
const LAYOUT_HUGE_EXPIRE_BYTES: usize = 16 << 20;
/// Maximum entries kept in the rich-span size cache main pool.
const SPAN_SIZE_CACHE_CAPACITY: usize = 2_048;
/// Maximum heap bytes kept in the rich-span size cache main pool.
const SPAN_SIZE_CACHE_MAX_BYTES: usize = 2 << 20;
/// Maximum entries kept in the Level-1 rich-span shaped-lines cache.
const SPAN_SHAPED_CACHE_CAPACITY: usize = 1_024;
/// Maximum heap bytes kept in the Level-1 rich-span shaped-lines cache main pool.
const SPAN_SHAPED_CACHE_MAX_BYTES: usize = 2 << 20;
/// Maximum entries kept in the Level-2 rich-span laid-out `Buffer` cache.
const SPAN_LAYOUT_CACHE_CAPACITY: usize = 1_024;
/// Maximum heap bytes kept in the Level-2 rich-span laid-out `Buffer` cache main pool.
const SPAN_LAYOUT_CACHE_MAX_BYTES: usize = 2 << 20;
/// Idle `TextSystem` lookups after which a single over-budget huge entry is dropped.
const HUGE_ENTRY_IDLE_LOOKUPS: u64 = 4_096;

/// Normalize letter spacing the same way `cosmic_text::Attrs::with_letter_spacing` does.
#[inline]
pub(crate) fn normalize_letter_spacing_bits(spacing: f32) -> u32 {
    if spacing.is_finite() && spacing != 0. {
        spacing.to_bits()
    } else {
        0
    }
}

#[inline]
pub(crate) fn alignment_tag(alignment: Option<TextAlignment>) -> Option<u8> {
    alignment.map(|a| match a {
        TextAlignment::Left => 0,
        TextAlignment::Center => 1,
        TextAlignment::Right => 2,
    })
}

#[inline]
fn to_cosmic_align(alignment: TextAlignment) -> Align {
    match alignment {
        TextAlignment::Left => Align::Left,
        TextAlignment::Center => Align::Center,
        TextAlignment::Right => Align::Right,
    }
}

/// Style key without width or alignment (used for Level-1 shaped lines).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PlainStyleKey {
    font_size_bits: u32,
    line_height_bits: u32,
    weight: u16,
    letter_spacing_bits: u32,
    family: Option<Box<str>>,
}

#[derive(Clone, Copy)]
pub(crate) struct PlainStyleRef<'a> {
    font_size_bits: u32,
    line_height_bits: u32,
    weight: u16,
    letter_spacing_bits: u32,
    family: Option<&'a str>,
}

impl<'a> PlainStyleRef<'a> {
    pub(crate) fn from_style(style: &'a TextStyle) -> Self {
        Self {
            font_size_bits: style.font_size.to_bits(),
            line_height_bits: usable_line_height(style).to_bits(),
            weight: style.weight,
            letter_spacing_bits: normalize_letter_spacing_bits(style.letter_spacing),
            family: match &style.family {
                FontFamily::Default => None,
                FontFamily::Named(name) => Some(name.as_str()),
            },
        }
    }

    pub(crate) fn to_owned(self) -> PlainStyleKey {
        PlainStyleKey {
            font_size_bits: self.font_size_bits,
            line_height_bits: self.line_height_bits,
            weight: self.weight,
            letter_spacing_bits: self.letter_spacing_bits,
            family: self.family.map(Box::from),
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut impl Hasher) {
        self.font_size_bits.hash(hasher);
        self.line_height_bits.hash(hasher);
        self.weight.hash(hasher);
        self.letter_spacing_bits.hash(hasher);
        self.family.hash(hasher);
    }
}

impl PlainStyleKey {
    pub(crate) fn matches(&self, query: &PlainStyleRef<'_>) -> bool {
        self.font_size_bits == query.font_size_bits
            && self.line_height_bits == query.line_height_bits
            && self.weight == query.weight
            && self.letter_spacing_bits == query.letter_spacing_bits
            && self.family.as_deref() == query.family
    }

    pub(crate) fn key_bytes(&self) -> usize {
        self.family.as_ref().map_or(0, |f| f.len())
    }
}

/// Level-1 key for plain text shaped lines (no width, no alignment).
pub(crate) struct PlainTextKey {
    text: Arc<str>,
    style: PlainStyleKey,
}

pub(crate) struct PlainTextQuery<'a> {
    pub(crate) text: &'a str,
    pub(crate) style: PlainStyleRef<'a>,
}

impl<'a> PlainTextQuery<'a> {
    pub(crate) fn new(text: &'a str, style: &'a TextStyle) -> Self {
        Self {
            text,
            style: PlainStyleRef::from_style(style),
        }
    }

    pub(crate) fn hash_u64(&self) -> u64 {
        let mut hasher = FastHasher::new();
        self.text.hash(&mut hasher);
        self.style.hash_into(&mut hasher);
        hasher.finish()
    }

    pub(crate) fn to_owned(&self) -> PlainTextKey {
        PlainTextKey {
            text: Arc::from(self.text),
            style: self.style.to_owned(),
        }
    }

    fn to_owned_with_text(&self, text: Arc<str>) -> PlainTextKey {
        PlainTextKey {
            text,
            style: self.style.to_owned(),
        }
    }
}

impl CacheKey<PlainTextQuery<'_>> for PlainTextKey {
    fn matches(&self, query: &PlainTextQuery<'_>) -> bool {
        self.text.as_ref() == query.text && self.style.matches(&query.style)
    }

    fn key_bytes(&self) -> usize {
        2 * size_of::<usize>() + self.text.len() + self.style.key_bytes()
    }
}

/// Level-2 key for plain text laid-out `Arc<Buffer>` (with width and alignment).
struct PlainLayoutKey {
    text: Arc<str>,
    style: PlainStyleKey,
    width_bits: Option<u32>,
    alignment: Option<u8>,
}

struct PlainLayoutQuery<'a> {
    text: &'a str,
    style: PlainStyleRef<'a>,
    width_bits: Option<u32>,
    alignment: Option<u8>,
}

#[inline]
fn layout_hash_from_shaped(
    shaped_hash: u64,
    width_bits: Option<u32>,
    alignment: Option<u8>,
) -> u64 {
    let mut hasher = FastHasher(shaped_hash);
    width_bits.hash(&mut hasher);
    alignment.hash(&mut hasher);
    hasher.finish()
}

impl<'a> PlainLayoutQuery<'a> {
    #[inline]
    fn from_style_ref(
        text: &'a str,
        style: PlainStyleRef<'a>,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Self {
        Self {
            text,
            style,
            width_bits: width.map(|w| w.max(0.01).to_bits()),
            alignment: alignment_tag(alignment),
        }
    }

    fn new(
        text: &'a str,
        style: &'a TextStyle,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Self {
        Self::from_style_ref(text, PlainStyleRef::from_style(style), width, alignment)
    }
}

impl CacheKey<PlainLayoutQuery<'_>> for PlainLayoutKey {
    fn matches(&self, query: &PlainLayoutQuery<'_>) -> bool {
        self.width_bits == query.width_bits
            && self.alignment == query.alignment
            && self.text.as_ref() == query.text
            && self.style.matches(&query.style)
    }

    fn key_bytes(&self) -> usize {
        2 * size_of::<usize>() + self.text.len() + self.style.key_bytes()
    }
}

#[derive(Clone, PartialEq)]
struct CachedSpan {
    text: Box<str>,
    weight: Option<u16>,
    italic: bool,
    monospace: bool,
    color: Option<Color>,
}

impl CachedSpan {
    fn from_span(span: &surface::TextSpan) -> Self {
        Self {
            text: Box::from(span.text.as_str()),
            weight: span.weight,
            italic: span.italic,
            monospace: span.monospace,
            color: span.color,
        }
    }

    fn matches(&self, span: &surface::TextSpan) -> bool {
        self.weight == span.weight
            && self.italic == span.italic
            && self.monospace == span.monospace
            && self.color == span.color
            && self.text.as_ref() == span.text.as_str()
    }
}

fn hash_color(color: Color, hasher: &mut impl Hasher) {
    (color.0, color.1, color.2, color.3).hash(hasher);
}

fn hash_spans(spans: &[surface::TextSpan], hasher: &mut impl Hasher) {
    spans.len().hash(hasher);
    for span in spans {
        span.text.hash(hasher);
        span.weight.hash(hasher);
        span.italic.hash(hasher);
        span.monospace.hash(hasher);
        span.color.map(|c| (c.0, c.1, c.2, c.3)).hash(hasher);
    }
}

struct SpanShapeKey {
    spans: Arc<[CachedSpan]>,
    style: PlainStyleKey,
}

struct SpanShapeQuery<'a> {
    spans: &'a [surface::TextSpan],
    style: PlainStyleRef<'a>,
}

impl<'a> SpanShapeQuery<'a> {
    fn new(spans: &'a [surface::TextSpan], style: &'a TextStyle) -> Self {
        Self {
            spans,
            style: PlainStyleRef::from_style(style),
        }
    }

    fn hash_u64(&self) -> u64 {
        let mut hasher = FastHasher::new();
        hash_spans(self.spans, &mut hasher);
        self.style.hash_into(&mut hasher);
        hasher.finish()
    }

    fn alloc_spans(&self) -> Arc<[CachedSpan]> {
        self.spans.iter().map(CachedSpan::from_span).collect()
    }

    fn to_owned_with_spans(&self, spans: Arc<[CachedSpan]>) -> SpanShapeKey {
        SpanShapeKey {
            spans,
            style: self.style.to_owned(),
        }
    }
}

impl CacheKey<SpanShapeQuery<'_>> for SpanShapeKey {
    fn matches(&self, query: &SpanShapeQuery<'_>) -> bool {
        self.spans.len() == query.spans.len()
            && self.style.matches(&query.style)
            && self
                .spans
                .iter()
                .zip(query.spans)
                .all(|(a, b)| a.matches(b))
    }

    fn key_bytes(&self) -> usize {
        2 * size_of::<usize>()
            + self.spans.len() * size_of::<CachedSpan>()
            + self.spans.iter().map(|s| s.text.len()).sum::<usize>()
            + self.style.key_bytes()
    }
}

struct SpanLayoutKey {
    spans: Arc<[CachedSpan]>,
    style: PlainStyleKey,
    default_color: Color,
    width_bits: Option<u32>,
}

struct SpanLayoutQuery<'a> {
    spans: &'a [surface::TextSpan],
    style: PlainStyleRef<'a>,
    default_color: Color,
    width_bits: Option<u32>,
}

impl<'a> SpanLayoutQuery<'a> {
    fn new(
        spans: &'a [surface::TextSpan],
        style: &'a TextStyle,
        default_color: Color,
        width: Option<f32>,
    ) -> Self {
        Self {
            spans,
            style: PlainStyleRef::from_style(style),
            default_color,
            width_bits: width.map(|w| w.max(0.01).to_bits()),
        }
    }

    fn hash_u64(&self) -> u64 {
        let mut hasher = FastHasher::new();
        hash_spans(self.spans, &mut hasher);
        self.style.hash_into(&mut hasher);
        hash_color(self.default_color, &mut hasher);
        self.width_bits.hash(&mut hasher);
        hasher.finish()
    }

    fn to_owned_with_spans(&self, spans: Arc<[CachedSpan]>) -> SpanLayoutKey {
        SpanLayoutKey {
            spans,
            style: self.style.to_owned(),
            default_color: self.default_color,
            width_bits: self.width_bits,
        }
    }
}

impl CacheKey<SpanLayoutQuery<'_>> for SpanLayoutKey {
    fn matches(&self, query: &SpanLayoutQuery<'_>) -> bool {
        self.width_bits == query.width_bits
            && self.default_color == query.default_color
            && self.spans.len() == query.spans.len()
            && self.style.matches(&query.style)
            && self
                .spans
                .iter()
                .zip(query.spans)
                .all(|(a, b)| a.matches(b))
    }

    fn key_bytes(&self) -> usize {
        2 * size_of::<usize>()
            + self.spans.len() * size_of::<CachedSpan>()
            + self.spans.iter().map(|s| s.text.len()).sum::<usize>()
            + self.style.key_bytes()
    }
}

/// Lightweight cached measured sizes kept apart from heavy shaped lines.
struct SizeEntry {
    unbounded_size: (f32, f32),
    no_wrap_width: f32,
    width_sizes: [(u32, (f32, f32)); 8],
    width_sizes_len: u8,
    width_sizes_next: u8,
    /// True when any paragraph is RTL; RTL lines align relative to `width`
    /// even when `alignment` is `None`, so they cannot reuse a `width = None`
    /// laid-out buffer.
    has_rtl: bool,
}

impl SizeEntry {
    fn new(unbounded_size: (f32, f32), no_wrap_width: f32, has_rtl: bool) -> Self {
        Self {
            unbounded_size,
            no_wrap_width,
            width_sizes: [(0, (0., 0.)); 8],
            width_sizes_len: 0,
            width_sizes_next: 0,
            has_rtl,
        }
    }

    fn lookup_width_size(&self, width_bits: u32) -> Option<(f32, f32)> {
        self.width_sizes[..usize::from(self.width_sizes_len)]
            .iter()
            .find(|(bits, _)| *bits == width_bits)
            .map(|(_, size)| *size)
    }

    fn try_answer(&self, clamped_width: Option<f32>) -> Option<(f32, f32)> {
        match clamped_width {
            None => Some(self.unbounded_size),
            Some(w) if w >= self.no_wrap_width => Some(self.unbounded_size),
            Some(w) => self.lookup_width_size(w.to_bits()),
        }
    }

    fn record_width_size(&mut self, width_bits: u32, size: (f32, f32)) {
        let len = usize::from(self.width_sizes_len);
        if let Some((_, existing)) = self.width_sizes[..len]
            .iter_mut()
            .find(|(bits, _)| *bits == width_bits)
        {
            *existing = size;
            return;
        }
        if len < self.width_sizes.len() {
            self.width_sizes[len] = (width_bits, size);
            self.width_sizes_len += 1;
        } else {
            let slot = usize::from(self.width_sizes_next);
            self.width_sizes[slot] = (width_bits, size);
            self.width_sizes_next = (self.width_sizes_next + 1) % (self.width_sizes.len() as u8);
        }
    }
}

/// One shaped paragraph stored in Level-1 caches.
struct ShapedLine {
    text: Arc<str>,
    ending: LineEnding,
    shape: Arc<ShapeLine>,
}

/// Cached shaped paragraphs and unbounded natural size metadata.
struct ShapedText {
    lines: Box<[ShapedLine]>,
    unbounded_size: (f32, f32),
    no_wrap_width: f32,
    /// True when every paragraph can be measured at narrow widths via
    /// `ShapeLine::measure_wrapped_lines` (Phase 1 only, no `LayoutGlyph`s).
    fast_measure: bool,
    /// True when any paragraph is RTL.
    has_rtl: bool,
}

impl ShapedText {
    fn new(
        lines: Box<[ShapedLine]>,
        unbounded_size: (f32, f32),
        no_wrap_width: f32,
        fast_measure: bool,
    ) -> Self {
        let has_rtl = lines.iter().any(|l| l.shape.rtl);
        Self {
            lines,
            unbounded_size,
            no_wrap_width,
            fast_measure,
            has_rtl,
        }
    }

    fn heap_bytes(&self) -> usize {
        self.lines.len() * size_of::<ShapedLine>()
            + self
                .lines
                .iter()
                .map(|line| {
                    // Single-line plain texts share `Arc<str>` with the key;
                    // count text bytes here only when not shared.
                    let text_bytes = if Arc::strong_count(&line.text) == 1 {
                        2 * size_of::<usize>() + line.text.len()
                    } else {
                        0
                    };
                    text_bytes
                        + 2 * size_of::<usize>()
                        + size_of::<ShapeLine>()
                        + line.shape.heap_bytes()
                })
                .sum::<usize>()
    }
}

fn buffer_heap_bytes(buffer: &Buffer) -> usize {
    2 * size_of::<usize>() + size_of::<Buffer>() + buffer.heap_bytes()
}

#[allow(clippy::too_many_arguments)]
fn measure_unbounded_and_width(
    lines: &[ShapedLine],
    scratch: &mut ShapeBuffer,
    layout_lines: &mut Vec<LayoutLine>,
    font_size: f32,
    line_height: f32,
    letter_spacing: f32,
    clamped_width: Option<f32>,
) -> ((f32, f32), f32, bool, (f32, f32)) {
    let mut widest = 0.0_f32;
    let mut height = 0.0_f32;
    let mut y = 0.0_f32;
    let mut no_wrap_width = 0.0_f32;
    let mut fast_measure = true;

    let mut wrap_widest = 0.0_f32;
    let mut wrap_y = 0.0_f32;
    let mut wrap_height = 0.0_f32;

    for line in lines {
        let ((line_w, max_ascent, max_descent, line_height_opt, line_no_wrap, line_fast), wrapped) =
            line.shape.measure_unbounded_and_wrapped(
                scratch,
                font_size,
                if fast_measure { clamped_width } else { None },
                Wrap::WordOrGlyph,
                &line.text,
                letter_spacing,
            );
        no_wrap_width = no_wrap_width.max(line_no_wrap);
        fast_measure &=
            line_fast && line_height >= max_descent && (max_ascent + max_descent).is_finite();
        let lh = line_height_opt.unwrap_or(line_height);
        let line_top = y;
        let glyph_height = max_ascent + max_descent;
        let centering_offset = (lh - glyph_height) / 2.0;
        let line_y = line_top + centering_offset + max_ascent;
        y += lh;
        if line_y >= 0.0 {
            widest = widest.max(line_w);
            height = height.max(line_top + lh);
        }
        if fast_measure {
            if let Some((w_line, count)) = wrapped {
                wrap_widest = wrap_widest.max(w_line);
                for _ in 0..count {
                    let top = wrap_y;
                    wrap_y += line_height;
                    wrap_height = wrap_height.max(top + line_height);
                }
            }
        }
    }
    let unbounded_size = (widest.ceil(), height.ceil());
    let measured = match clamped_width {
        None => unbounded_size,
        Some(w) if w >= no_wrap_width => unbounded_size,
        Some(_) if fast_measure => (wrap_widest.ceil(), wrap_height.ceil()),
        Some(w) => measure_lines_at_width(
            lines,
            false,
            scratch,
            layout_lines,
            font_size,
            line_height,
            letter_spacing,
            Some(w),
        ),
    };
    (unbounded_size, no_wrap_width, fast_measure, measured)
}

#[allow(clippy::too_many_arguments)]
fn measure_lines_at_width(
    lines: &[ShapedLine],
    fast_measure: bool,
    scratch: &mut ShapeBuffer,
    layout_lines: &mut Vec<LayoutLine>,
    font_size: f32,
    line_height: f32,
    letter_spacing: f32,
    width: Option<f32>,
) -> (f32, f32) {
    if fast_measure {
        let mut widest = 0.0_f32;
        let mut y = 0.0_f32;
        let mut height = 0.0_f32;
        for line in lines {
            let (line_w, count) = line.shape.measure_wrapped_lines(
                scratch,
                font_size,
                width,
                Wrap::WordOrGlyph,
                &line.text,
                letter_spacing,
            );
            widest = widest.max(line_w);
            for _ in 0..count {
                let line_top = y;
                y += line_height;
                height = height.max(line_top + line_height);
            }
        }
        return (widest.ceil(), height.ceil());
    }
    let mut widest = 0.0_f32;
    let mut height = 0.0_f32;
    let mut y = 0.0_f32;
    for line in lines {
        layout_lines.clear();
        line.shape.layout_tracked_text(
            scratch,
            font_size,
            width,
            Wrap::WordOrGlyph,
            None,
            layout_lines,
            None,
            &line.text,
            letter_spacing,
        );
        for layout_line in layout_lines.iter() {
            let lh = layout_line.line_height_opt.unwrap_or(line_height);
            let line_top = y;
            let glyph_height = layout_line.max_ascent + layout_line.max_descent;
            let centering_offset = (lh - glyph_height) / 2.0;
            let line_y = line_top + centering_offset + layout_line.max_ascent;
            y += lh;
            if line_y < 0.0 {
                continue;
            }
            widest = widest.max(layout_line.w);
            height = height.max(line_top + lh);
        }
    }
    (widest.ceil(), height.ceil())
}

#[allow(clippy::too_many_arguments)]
fn build_laid_out_buffer(
    lines: &[ShapedLine],
    scratch: &mut ShapeBuffer,
    font_size: f32,
    line_height: f32,
    letter_spacing: f32,
    width: Option<f32>,
    alignment: Option<TextAlignment>,
    default_color: Option<glyphon::Color>,
) -> Buffer {
    let align = alignment.map(to_cosmic_align);
    let mut buffer_lines = Vec::with_capacity(lines.len());
    for line in lines {
        let mut layout = Vec::new();
        line.shape.layout_tracked_text(
            scratch,
            font_size,
            width,
            Wrap::WordOrGlyph,
            align,
            &mut layout,
            None,
            &line.text,
            letter_spacing,
        );
        if let Some(default_ink) = default_color {
            for layout_line in &mut layout {
                for glyph in &mut layout_line.glyphs {
                    glyph.color_opt.get_or_insert(default_ink);
                }
            }
        }
        buffer_lines.push(BufferLine::new_laid_out(
            line.text.as_ref(),
            line.ending,
            line.shape.rtl,
            line.shape.metrics_opt,
            layout,
        ));
    }
    Buffer::from_laid_out_lines(
        Metrics::new(font_size, line_height),
        width,
        Wrap::WordOrGlyph,
        buffer_lines,
    )
}

fn new_font_set() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl TextSystem {
    fn from_database(
        db: glyphon::fontdb::Database,
        weights: Vec<u16>,
        default_family: Option<String>,
    ) -> Self {
        Self {
            fonts: FontSystem::new_with_locale_and_db("zh-TW".to_owned(), db),
            weights,
            bundled_bold: false,
            bundled_medium: None,
            regular_face: None,
            default_regular: false,
            added_faces: false,
            default_family,
            size_cache: BoundedCache::new(
                SIZE_CACHE_CAPACITY,
                SIZE_CACHE_MAX_BYTES,
                SIZE_ENTRY_MAX_BYTES,
                SIZE_LARGE_MAX_BYTES,
            ),
            shaped_cache: BoundedCache::new(
                SHAPED_CACHE_CAPACITY,
                SHAPED_CACHE_MAX_BYTES,
                SHAPED_ENTRY_MAX_BYTES,
                SHARED_LARGE_MAX_BYTES,
            ),
            layout_cache: BoundedCache::new(
                LAYOUT_CACHE_CAPACITY,
                LAYOUT_CACHE_MAX_BYTES,
                LAYOUT_ENTRY_MAX_BYTES,
                SHARED_LARGE_MAX_BYTES,
            ),
            span_size_cache: BoundedCache::new(
                SPAN_SIZE_CACHE_CAPACITY,
                SPAN_SIZE_CACHE_MAX_BYTES,
                SIZE_ENTRY_MAX_BYTES,
                SIZE_LARGE_MAX_BYTES,
            ),
            span_shaped_cache: BoundedCache::new(
                SPAN_SHAPED_CACHE_CAPACITY,
                SPAN_SHAPED_CACHE_MAX_BYTES,
                SHAPED_ENTRY_MAX_BYTES,
                SHARED_LARGE_MAX_BYTES,
            ),
            span_layout_cache: BoundedCache::new(
                SPAN_LAYOUT_CACHE_CAPACITY,
                SPAN_LAYOUT_CACHE_MAX_BYTES,
                LAYOUT_ENTRY_MAX_BYTES,
                SHARED_LARGE_MAX_BYTES,
            ),
            lookup_tick: 0,
            has_huge_entry: false,
            layout_scratch: ShapeBuffer::default(),
            layout_lines: Vec::new(),
            font_set: new_font_set(),
            ascii_faces: std::collections::HashMap::new(),
            wrapped_cache: Default::default(),
            #[cfg(all(test, feature = "bundled-fonts"))]
            size_cache_hits: 0,
            #[cfg(all(test, feature = "bundled-fonts"))]
            shaped_cache_hits: 0,
            #[cfg(all(test, feature = "bundled-fonts"))]
            shaped_cache_misses: 0,
            #[cfg(all(test, feature = "bundled-fonts"))]
            layout_cache_hits: 0,
            #[cfg(test)]
            cell_runs: 0,
        }
    }
    /// Build the default font database with `cjk` as the CJK face, without
    /// copying it. Without `bundled-fonts`, `cjk` is the only face.
    #[cfg(feature = "bundled-fonts")]
    pub fn with_cjk_font(cjk: &'static [u8]) -> Self {
        let mut db = glyphon::fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/Tuffy.ttf").to_vec());
        db.load_font_source(glyphon::fontdb::Source::Binary(Arc::new(cjk)));
        db.set_sans_serif_family(DEFAULT_FAMILY);
        // With no face added, the alias finds nothing at 400 and the shaper
        // takes the normal face of the nearest weight, the lighter and then
        // the earlier one of equals. Regular text names that face.
        let regular = db
            .faces()
            .filter(|face| matches_normal(face))
            .min_by_key(|face| {
                let asked = TextStyle::WEIGHT_REGULAR;
                (face.weight.0.abs_diff(asked), face.weight.0)
            })
            .and_then(|face| Some((interned(&face.families.first()?.0), face.weight.0)));
        let mut system = Self::from_database(
            db,
            vec![TextStyle::WEIGHT_REGULAR],
            Some(DEFAULT_FAMILY.to_owned()),
        );
        system.regular_face = regular;
        system
    }
    /// Build the default font database with `cjk` as the CJK face, without
    /// copying it. Without `bundled-fonts`, `cjk` is the only face.
    #[cfg(not(feature = "bundled-fonts"))]
    pub fn with_cjk_font(cjk: &'static [u8]) -> Self {
        let mut system = Self::default();
        system.add_shared_font(Arc::new(cjk));
        system
    }
}
#[cfg(test)]
impl TextSystem {
    /// No face at all, for a test that adds the faces one at a time.
    pub(crate) fn without_fonts() -> Self {
        Self::from_database(glyphon::fontdb::Database::new(), Vec::new(), None)
    }
}
#[cfg(not(feature = "bundled-fonts"))]
impl Default for TextSystem {
    fn default() -> Self {
        Self::from_database(glyphon::fontdb::Database::new(), Vec::new(), None)
    }
}
#[cfg(feature = "bundled-fonts")]
impl Default for TextSystem {
    fn default() -> Self {
        let mut system = Self::with_cjk_font(CJK_FONT);
        system
            .fonts
            .db_mut()
            .load_font_source(glyphon::fontdb::Source::Binary(Arc::new(CJK_BOLD)));
        system.bundled_bold = true;
        let db = system.fonts.db_mut();
        let ids = db.load_font_source(glyphon::fontdb::Source::Binary(Arc::new(CJK_MEDIUM)));
        let medium = ids.into_iter().find(|id| {
            db.face(*id).is_some_and(|face| {
                face.weight.0 == TextStyle::WEIGHT_MEDIUM
                    && face.families.iter().any(|(name, _)| name == CJK_FAMILY)
            })
        });
        if let Some(id) = medium {
            let mut face = db.face(id).expect("loaded Medium face").clone();
            let language = face.families[0].1;
            db.remove_face(id);
            face.families = vec![(BUNDLED_MEDIUM_FAMILY.to_owned(), language)];
            db.push_face_info(face);
            system.bundled_medium = db
                .faces()
                .find(|face| {
                    face.families
                        .iter()
                        .any(|(name, _)| name == BUNDLED_MEDIUM_FAMILY)
                })
                .map(|face| face.id);
        }
        system
    }
}
/// cosmic-text rejects a zero line height. Layout validation already refuses
/// one, but direct callers get the default instead of a panic.
pub(crate) fn usable_line_height(style: &TextStyle) -> f32 {
    let line_height = style.line_height_px();
    if line_height.is_finite() && line_height > 0. {
        line_height
    } else {
        style.font_size * 1.5
    }
}
/// `name` for the rest of the process. The names are those of the faces that
/// callers give at construction, so there are few.
#[cfg(feature = "bundled-fonts")]
fn interned(name: &str) -> &'static str {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    if name == CJK_FAMILY {
        return CJK_FAMILY;
    }
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = names.iter().find(|known| **known == name) {
        return known;
    }
    let name: &'static str = Box::leak(name.into());
    names.push(name);
    name
}
/// Whether cosmic-text can select `face` for text of normal style and stretch.
fn matches_normal(face: &glyphon::fontdb::FaceInfo) -> bool {
    face.post_script_name.contains("Emoji")
        || (face.style == Style::Normal && face.stretch == Stretch::Normal)
}
/// The layout of text that has no font: one row per hard line, and a
/// caret stop of no width for each grapheme.
fn blank_layout(text: &str, line_height: f32, x: f32) -> TextLayout {
    let mut rows: Vec<_> = LineIter::new(text).map(|(range, _)| range).collect();
    if text.is_empty() || text.ends_with(['\n', '\r']) {
        rows.push(text.len()..text.len());
    }
    let mut clusters = Vec::new();
    for (row, range) in rows.iter().enumerate() {
        let bounds = Rect::new(x, row as f32 * line_height, 0., line_height);
        let cluster = |bytes| TextCluster {
            bytes,
            bounds,
            rtl: false,
        };
        if range.is_empty() {
            clusters.push(cluster(range.clone()));
        }
        clusters.extend(
            text[range.clone()]
                .grapheme_indices(true)
                .map(|(at, g)| cluster(range.start + at..range.start + at + g.len())),
        );
    }
    TextLayout {
        clusters,
        line_height,
        text_len: text.len(),
        height: rows.len() as f32 * line_height,
    }
}
/// The weight nearest to `requested`. A tie goes to the lighter weight.
fn nearest(weights: impl Iterator<Item = u16>, requested: u16) -> Option<u16> {
    weights.min_by_key(|weight| (weight.abs_diff(requested), *weight))
}
impl TextSystem {
    /// Add font bytes for scripts outside the bundled font's coverage, or a
    /// heavier face. A face reaches text by name with `FontFamily::Named`, and
    /// as glyph fallback. A face that carries the default family's name also
    /// adds the weight it declares to the weights that default text can
    /// request. Without `bundled-fonts` the first usable face added names the
    /// default family; see the type documentation.
    pub fn add_font(&mut self, bytes: Vec<u8>) {
        self.add_shared_font(Arc::new(bytes));
    }
    /// Like `add_font`, but the font database shares `bytes` with the caller
    /// and does not copy them. A host uses this to give the same application
    /// font to every text system it builds.
    pub fn add_shared_font(&mut self, bytes: Arc<dyn AsRef<[u8]> + Send + Sync>) {
        let ids = self
            .fonts
            .db_mut()
            .load_font_source(glyphon::fontdb::Source::Binary(bytes));
        self.register_loaded_faces(&ids);
    }
    /// Load a font file or collection from disk without copying its contents
    /// into memory (using `fontdb`'s memory-mapped file loader).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn add_font_file(&mut self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
        let before = self.fonts.db().len();
        self.fonts.db_mut().load_font_file(path.as_ref())?;
        let ids: Vec<_> = self
            .fonts
            .db()
            .faces()
            .skip(before)
            .map(|face| face.id)
            .collect();
        self.register_loaded_faces(&ids);
        Ok(())
    }
    fn register_loaded_faces(&mut self, ids: &[glyphon::fontdb::ID]) {
        self.size_cache.clear();
        self.shaped_cache.clear();
        self.layout_cache.clear();
        self.span_size_cache.clear();
        self.span_shaped_cache.clear();
        self.span_layout_cache.clear();
        self.font_set = new_font_set();
        self.ascii_faces.clear();
        self.wrapped_cache.clear();
        self.has_huge_entry = false;
        self.added_faces |= !ids.is_empty();
        if self.default_family.is_none() {
            self.default_family = ids.iter().find_map(|id| self.usable_family(*id));
            if let Some(name) = self.default_family.clone() {
                self.fonts.db_mut().set_sans_serif_family(name);
            }
        }
        let Some(default) = &self.default_family else {
            return;
        };
        let db = self.fonts.db();
        let added: Vec<u16> = ids
            .iter()
            .filter_map(|id| db.face(*id))
            .filter(|face| face.families.iter().any(|(name, _)| name == default))
            // A weight counts only when the shaper can use its face for
            // upright text. Italic faces are looked up by name.
            .filter(|face| matches_normal(face))
            .map(|face| face.weight.0)
            .collect();
        self.default_regular |= added.contains(&TextStyle::WEIGHT_REGULAR);
        self.weights.extend(added);
        self.weights.sort_unstable();
        self.weights.dedup();
    }
    /// The family name of a face that plain text can be shaped with.
    fn usable_family(&mut self, id: glyphon::fontdb::ID) -> Option<String> {
        let face = self
            .fonts
            .db()
            .face(id)
            .filter(|face| matches_normal(face))?;
        let name = face.families.first()?.0.clone();
        self.fonts.get_font(id).map(|_| name)
    }
    pub fn missing_glyphs(&mut self, text: &str) -> usize {
        self.missing_glyphs_styled(text, &TextStyle::new(16.))
    }
    /// Count glyphs that shaped to `.notdef` (`glyph_id == 0`) under `style`.
    pub fn missing_glyphs_styled(&mut self, text: &str, style: &TextStyle) -> usize {
        if self.default_family.is_none() {
            return text
                .graphemes(true)
                .filter(|g| !matches!(*g, "\n" | "\r" | "\r\n"))
                .count();
        }
        self.buffer(text, style, None)
            .layout_runs()
            .flat_map(|r| r.glyphs)
            .filter(|g| g.glyph_id == 0)
            .count()
    }
    /// Count glyphs that shaped to `.notdef` (`glyph_id == 0`) across every
    /// row of a `CellGrid` using the exact same row-shaping path as the renderer.
    pub fn missing_cell_grid_glyphs(&mut self, grid: &surface::CellGrid) -> usize {
        if self.default_family.is_none() {
            return grid
                .cells()
                .iter()
                .filter(|cell| cell.has_glyph() && !cell.character.is_control())
                .count();
        }
        let (style, cell) = crate::cell_grid::metrics(self, grid);
        let mut rows = crate::cell_grid::Rows::default();
        rows.begin_frame();
        let mut missing = 0;
        for row in 0..grid.rows() {
            if let Some(key) = rows.prepare(self, &style, cell.width, grid, row) {
                for segment in rows.segments(key) {
                    missing += segment
                        .buffer
                        .layout_runs()
                        .flat_map(|r| r.glyphs)
                        .filter(|g| g.glyph_id == 0)
                        .count();
                }
            }
        }
        missing
    }
    /// Count glyphs across every row of a `CellGrid` that rasterize to a
    /// non-empty color RGBA bitmap (`SwashContent::Color`).
    pub fn color_cell_grid_glyphs(&mut self, grid: &surface::CellGrid) -> usize {
        if self.default_family.is_none() {
            return 0;
        }
        let (style, cell) = crate::cell_grid::metrics(self, grid);
        let mut rows = crate::cell_grid::Rows::default();
        rows.begin_frame();
        let mut keys = Vec::new();
        for row in 0..grid.rows() {
            if let Some(key) = rows.prepare(self, &style, cell.width, grid, row) {
                keys.push(key);
            }
        }
        let mut swash = glyphon::SwashCache::new();
        let mut color_count = 0;
        for key in keys {
            for segment in rows.segments(key) {
                for run in segment.buffer.layout_runs() {
                    for glyph in run.glyphs {
                        let physical = glyph.physical((0., 0.), 2.0);
                        if let Some(image) =
                            swash.get_image_uncached(&mut self.fonts, physical.cache_key)
                        {
                            if image.content == glyphon::SwashContent::Color
                                && image.placement.width > 0
                                && image.placement.height > 0
                                && image.data.iter().any(|&b| b != 0)
                            {
                                color_count += 1;
                            }
                        }
                    }
                }
            }
        }
        color_count
    }
    /// The family and the exact face weight to hand to the shaper. See the
    /// type documentation for why the weight is resolved here.
    pub(crate) fn resolve<'a>(&self, family: &'a FontFamily, requested: u16) -> (Family<'a>, u16) {
        self.resolve_family(family, requested, true)
    }
    /// [`Self::resolve`]. Without `name_regular`, regular default text asks
    /// for the sans-serif alias, so the fallback lists choose an added face.
    fn resolve_family<'a>(
        &self,
        family: &'a FontFamily,
        requested: u16,
        name_regular: bool,
    ) -> (Family<'a>, u16) {
        let default_face = || {
            if requested == TextStyle::WEIGHT_MEDIUM
                && self.bundled_medium.is_some()
                && !self.weights.contains(&requested)
            {
                return (Family::Name(BUNDLED_MEDIUM_FAMILY), requested);
            }
            let weight = nearest(
                self.weights
                    .iter()
                    .copied()
                    .chain(self.bundled_bold.then_some(TextStyle::WEIGHT_BOLD)),
                requested,
            )
            .unwrap_or(TextStyle::WEIGHT_REGULAR);
            if self.bundled_bold
                && weight == TextStyle::WEIGHT_BOLD
                && !self.weights.contains(&weight)
            {
                (Family::Name(CJK_FAMILY), weight)
            } else if let Some((name, own)) = self.regular_face.filter(|_| {
                name_regular
                    && self.added_faces
                    && weight == TextStyle::WEIGHT_REGULAR
                    && !self.default_regular
            }) {
                // The alias would find no face, and then the fallback lists
                // would choose one of the added faces.
                (Family::Name(name), own)
            } else {
                (Family::SansSerif, weight)
            }
        };
        match family {
            FontFamily::Default => default_face(),
            FontFamily::Named(name) => {
                // cosmic-text only matches faces of normal style and stretch.
                // The bundled Medium face serves the default alias only.
                let own = self
                    .fonts
                    .db()
                    .faces()
                    .filter(|face| Some(face.id) != self.bundled_medium)
                    .filter(|face| face.style == Style::Normal && face.stretch == Stretch::Normal)
                    .filter(|face| face.families.iter().any(|(family, _)| family == name))
                    .map(|face| face.weight.0);
                nearest(own, requested)
                    .map_or_else(default_face, |weight| (Family::Name(name), weight))
            }
        }
    }
    /// Like [`Self::resolve`], also resolving italic style. When `italic` is
    /// false this matches [`Self::resolve`] identically. When `italic` is true,
    /// selects a real italic or oblique face of the target family if loaded;
    /// otherwise keeps the upright face and requests synthesized skew via
    /// `CacheKeyFlags::FAKE_ITALIC`.
    pub(crate) fn resolve_styled<'a>(
        &self,
        family: &'a FontFamily,
        requested: u16,
        italic: bool,
    ) -> (Family<'a>, u16, Style, CacheKeyFlags) {
        if !italic {
            let (family, weight) = self.resolve(family, requested);
            return (family, weight, Style::Normal, CacheKeyFlags::empty());
        }
        let find_slanted = |target_name: &str| {
            for candidate_style in [Style::Italic, Style::Oblique] {
                let weights = self
                    .fonts
                    .db()
                    .faces()
                    .filter(|face| Some(face.id) != self.bundled_medium)
                    .filter(|face| face.style == candidate_style && face.stretch == Stretch::Normal)
                    .filter(|face| face.families.iter().any(|(name, _)| name == target_name))
                    .map(|face| face.weight.0);
                if let Some(weight) = nearest(weights, requested) {
                    return Some((weight, candidate_style));
                }
            }
            None
        };
        match family {
            FontFamily::Named(name) => {
                if let Some((weight, style)) = find_slanted(name) {
                    return (Family::Name(name), weight, style, CacheKeyFlags::empty());
                }
                let has_upright = self.fonts.db().faces().any(|face| {
                    Some(face.id) != self.bundled_medium
                        && face.style == Style::Normal
                        && face.stretch == Stretch::Normal
                        && face.families.iter().any(|(f, _)| f == name)
                });
                if has_upright {
                    let (family, weight) = self.resolve(family, requested);
                    return (family, weight, Style::Normal, CacheKeyFlags::FAKE_ITALIC);
                }
            }
            FontFamily::Default => {}
        }
        if let Some(default) = self.default_family.as_deref() {
            if let Some((weight, style)) = find_slanted(default) {
                return (Family::SansSerif, weight, style, CacheKeyFlags::empty());
            }
        }
        let (family, weight) = self.resolve(family, requested);
        (family, weight, Style::Normal, CacheKeyFlags::FAKE_ITALIC)
    }

    /// Without a face nothing has a width, and nothing may be shaped.
    pub(crate) fn has_font(&self) -> bool {
        self.default_family.is_some()
    }

    /// Shape `text` with the size, line height, weight and family of `style`.
    pub(crate) fn buffer(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
    ) -> Arc<Buffer> {
        self.buffer_with_alignment(text, style, width, None)
    }

    /// Advance the shared lookup counter and expire any over-budget huge entry
    /// that has not been used for `HUGE_ENTRY_IDLE_LOOKUPS` lookups.
    #[inline]
    pub(crate) fn next_lookup_tick(&mut self) -> u64 {
        self.lookup_tick = self.lookup_tick.wrapping_add(1);
        let now = self.lookup_tick;
        if self.has_huge_entry {
            self.expire_huge_entries(now);
        }
        now
    }

    fn expire_huge_entries(&mut self, now: u64) {
        self.size_cache
            .expire_over_budget(now, HUGE_ENTRY_IDLE_LOOKUPS);
        self.shaped_cache.expire_large_above(
            now,
            HUGE_ENTRY_IDLE_LOOKUPS,
            SHAPED_HUGE_EXPIRE_BYTES,
        );
        self.layout_cache.expire_large_above(
            now,
            HUGE_ENTRY_IDLE_LOOKUPS,
            LAYOUT_HUGE_EXPIRE_BYTES,
        );
        self.span_size_cache
            .expire_over_budget(now, HUGE_ENTRY_IDLE_LOOKUPS);
        self.span_shaped_cache.expire_large_above(
            now,
            HUGE_ENTRY_IDLE_LOOKUPS,
            SHAPED_HUGE_EXPIRE_BYTES,
        );
        self.span_layout_cache.expire_large_above(
            now,
            HUGE_ENTRY_IDLE_LOOKUPS,
            LAYOUT_HUGE_EXPIRE_BYTES,
        );
        self.wrapped_cache
            .expire_advances_over_budget(now, HUGE_ENTRY_IDLE_LOOKUPS);
        self.has_huge_entry = self.size_cache.has_over_budget()
            || self.shaped_cache.has_large_above(SHAPED_HUGE_EXPIRE_BYTES)
            || self.layout_cache.has_large_above(LAYOUT_HUGE_EXPIRE_BYTES)
            || self.span_size_cache.has_over_budget()
            || self
                .span_shaped_cache
                .has_large_above(SHAPED_HUGE_EXPIRE_BYTES)
            || self
                .span_layout_cache
                .has_large_above(LAYOUT_HUGE_EXPIRE_BYTES)
            || self.wrapped_cache.advances_has_over_budget();
    }

    pub(crate) fn buffer_with_alignment(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Arc<Buffer> {
        if self.default_family.is_none() {
            return Arc::new(self.shape_buffer(text, style, width, alignment));
        }
        let now = self.next_lookup_tick();
        let clamped_width = width.map(|w| w.max(0.01));
        let shaped_query = PlainTextQuery::new(text, style);
        let shaped_hash = shaped_query.hash_u64();
        let raw_layout_query =
            PlainLayoutQuery::from_style_ref(text, shaped_query.style, width, alignment);
        let raw_layout_hash = layout_hash_from_shaped(
            shaped_hash,
            raw_layout_query.width_bits,
            raw_layout_query.alignment,
        );
        if let Some(buffer) = self
            .layout_cache
            .get_mut(raw_layout_hash, &raw_layout_query, now)
        {
            #[cfg(all(test, feature = "bundled-fonts"))]
            {
                self.layout_cache_hits += 1;
            }
            return Arc::clone(buffer);
        }

        // On miss, check whether a plain LTR wide paint can reuse the `width = None`
        // buffer populated by a cold `measure_text`.
        let effective_width = if let Some(w) = clamped_width.filter(|_| alignment.is_none()) {
            if self
                .size_cache
                .get_entry_mut(shaped_hash, &shaped_query, now)
                .is_some_and(|(_, entry)| !entry.has_rtl && w >= entry.no_wrap_width)
            {
                let unbounded_query =
                    PlainLayoutQuery::from_style_ref(text, shaped_query.style, None, None);
                let unbounded_hash = layout_hash_from_shaped(shaped_hash, None, None);
                if let Some(buffer) =
                    self.layout_cache
                        .get_mut(unbounded_hash, &unbounded_query, now)
                {
                    #[cfg(all(test, feature = "bundled-fonts"))]
                    {
                        self.layout_cache_hits += 1;
                    }
                    return Arc::clone(buffer);
                }
                None
            } else {
                width
            }
        } else {
            width
        };

        let effective_clamped_width = effective_width.map(|w| w.max(0.01));
        let line_height = usable_line_height(style);
        let letter_spacing = f32::from_bits(normalize_letter_spacing_bits(style.letter_spacing));

        let (buffer, shared_text, store_width) = if let Some((key, entry)) = self
            .shaped_cache
            .get_entry_mut(shaped_hash, &shaped_query, now)
        {
            #[cfg(all(test, feature = "bundled-fonts"))]
            {
                self.shaped_cache_hits += 1;
            }
            let shared = Arc::clone(&key.text);
            let sw = if alignment.is_none()
                && !entry.has_rtl
                && effective_clamped_width.is_some_and(|w| w >= entry.no_wrap_width)
            {
                None
            } else {
                effective_width
            };
            (
                build_laid_out_buffer(
                    &entry.lines,
                    &mut self.layout_scratch,
                    style.font_size,
                    line_height,
                    letter_spacing,
                    sw.map(|w| w.max(0.01)),
                    alignment,
                    None,
                ),
                shared,
                sw,
            )
        } else {
            #[cfg(all(test, feature = "bundled-fonts"))]
            {
                self.shaped_cache_misses += 1;
            }
            let shared = self
                .size_cache
                .get_entry_mut(shaped_hash, &shaped_query, now)
                .map(|(k, _)| Arc::clone(&k.text))
                .unwrap_or_else(|| Arc::from(text));
            let (shaped, _) = self.shape_plain_text(&shared, style, None);
            let sw = if alignment.is_none()
                && !shaped.has_rtl
                && effective_clamped_width.is_some_and(|w| w >= shaped.no_wrap_width)
            {
                None
            } else {
                effective_width
            };
            let value_bytes = shaped.heap_bytes();
            let key = shaped_query.to_owned_with_text(Arc::clone(&shared));
            let entry = self
                .shaped_cache
                .insert(shaped_hash, key, shaped, value_bytes, now);
            let built = build_laid_out_buffer(
                &entry.lines,
                &mut self.layout_scratch,
                style.font_size,
                line_height,
                letter_spacing,
                sw.map(|w| w.max(0.01)),
                alignment,
                None,
            );
            self.has_huge_entry |= self.shaped_cache.has_large_above(SHAPED_HUGE_EXPIRE_BYTES);
            (built, shared, sw)
        };
        let buffer = Arc::new(buffer);
        let bytes = buffer_heap_bytes(&buffer);
        let layout_query =
            PlainLayoutQuery::from_style_ref(text, shaped_query.style, store_width, alignment);
        let layout_hash =
            layout_hash_from_shaped(shaped_hash, layout_query.width_bits, layout_query.alignment);
        let layout_key = PlainLayoutKey {
            text: shared_text,
            style: layout_query.style.to_owned(),
            width_bits: layout_query.width_bits,
            alignment: layout_query.alignment,
        };
        self.layout_cache
            .insert(layout_hash, layout_key, Arc::clone(&buffer), bytes, now);
        enforce_shared_large_budget(
            &mut self.layout_cache,
            &mut self.shaped_cache,
            SHARED_LARGE_MAX_BYTES,
        );
        self.has_huge_entry |= self.layout_cache.has_large_above(LAYOUT_HUGE_EXPIRE_BYTES);
        buffer
    }

    fn shape_plain_text(
        &mut self,
        text: &Arc<str>,
        style: &TextStyle,
        clamped_width: Option<f32>,
    ) -> (ShapedText, (f32, f32)) {
        let text_str = text.as_ref();
        let (family, weight) = self.resolve(&style.family, style.weight);
        let attrs = Attrs::new()
            .family(family)
            .weight(Weight(weight))
            .with_letter_spacing(style.letter_spacing);
        let attrs_list = AttrsList::new(attrs);
        let mut raw_lines: Vec<(&str, LineEnding)> = LineIter::new(text_str)
            .map(|(range, ending)| (&text_str[range], ending))
            .collect();
        if raw_lines.is_empty() {
            raw_lines.push(("", LineEnding::default()));
        }
        // cosmic-text keeps the terminator on the previous line and omits
        // the final empty row. Give measure, paint and caret geometry that row.
        if text_str.ends_with(['\n', '\r']) {
            raw_lines.push(("", LineEnding::None));
        }
        let single_full = raw_lines.len() == 1 && raw_lines[0].0.len() == text_str.len();
        let mut lines = Vec::with_capacity(raw_lines.len());
        for (line_text, ending) in raw_lines {
            let mut shape = ShapeLine::new_in_buffer(
                &mut self.layout_scratch,
                &mut self.fonts,
                line_text,
                &attrs_list,
                Shaping::Advanced,
                8,
            );
            shape.shrink_to_fit();
            let owned_text = if single_full {
                Arc::clone(text)
            } else {
                Arc::from(line_text)
            };
            lines.push(ShapedLine {
                text: owned_text,
                ending,
                shape: Arc::new(shape),
            });
        }
        #[cfg(test)]
        {
            self.wrapped_cache.shapings += 1;
        }
        let letter_spacing = f32::from_bits(normalize_letter_spacing_bits(style.letter_spacing));
        let line_height = usable_line_height(style);
        let (unbounded_size, no_wrap_width, fast_measure, measured) = measure_unbounded_and_width(
            &lines,
            &mut self.layout_scratch,
            &mut self.layout_lines,
            style.font_size,
            line_height,
            letter_spacing,
            clamped_width,
        );
        (
            ShapedText::new(
                lines.into_boxed_slice(),
                unbounded_size,
                no_wrap_width,
                fast_measure,
            ),
            measured,
        )
    }

    /// Shape one single paragraph without caching in `shaped_cache` (used by
    /// `wrapped_text` so wrapping does not take room from plain text).
    pub(crate) fn shape_paragraph_line(
        &mut self,
        paragraph: &str,
        style: &TextStyle,
    ) -> Arc<ShapeLine> {
        let (family, weight) = self.resolve(&style.family, style.weight);
        let attrs = Attrs::new()
            .family(family)
            .weight(Weight(weight))
            .with_letter_spacing(style.letter_spacing);
        let attrs_list = AttrsList::new(attrs);
        let mut shape = ShapeLine::new_in_buffer(
            &mut self.layout_scratch,
            &mut self.fonts,
            paragraph,
            &attrs_list,
            Shaping::Advanced,
            8,
        );
        shape.shrink_to_fit();
        #[cfg(test)]
        {
            self.wrapped_cache.shapings += 1;
        }
        Arc::new(shape)
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    fn size_cache_hits(&self) -> u64 {
        self.size_cache_hits
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    fn shaped_cache_hits(&self) -> u64 {
        self.shaped_cache_hits
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    fn shaped_cache_misses(&self) -> u64 {
        self.shaped_cache_misses
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn layout_cache_hits(&self) -> u64 {
        self.layout_cache_hits
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn size_cache_len(&self) -> usize {
        self.size_cache.len()
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn shaped_cache_len(&self) -> usize {
        self.shaped_cache.len()
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn layout_cache_len(&self) -> usize {
        self.layout_cache.len()
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn span_layout_cache_len(&self) -> usize {
        self.span_layout_cache.len()
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn wrapped_advances_len(&self) -> usize {
        self.wrapped_cache.advances_len()
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn cache_held_bytes(&self) -> usize {
        self.size_cache.held_bytes()
            + self.shaped_cache.held_bytes()
            + self.layout_cache.held_bytes()
            + self.span_size_cache.held_bytes()
            + self.span_shaped_cache.held_bytes()
            + self.span_layout_cache.held_bytes()
            + self.wrapped_cache.held_bytes()
    }

    pub(crate) fn shape_buffer(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Buffer {
        let (family, weight) = self.resolve(&style.family, style.weight);
        let mut buffer = Buffer::new(
            &mut self.fonts,
            Metrics::new(style.font_size, usable_line_height(style)),
        );
        // cosmic-text panics when it shapes without a font.
        if self.default_family.is_none() {
            return buffer;
        }
        buffer.set_size(&mut self.fonts, width.map(|w| w.max(0.01)), None);
        buffer.set_wrap(&mut self.fonts, Wrap::WordOrGlyph);
        let attrs = Attrs::new()
            .family(family)
            .weight(Weight(weight))
            .with_letter_spacing(style.letter_spacing);
        buffer.set_text(&mut self.fonts, text, attrs, Shaping::Advanced);
        // cosmic-text keeps the terminator on the previous line and omits
        // the final empty row. Give measure, paint and caret geometry that row.
        if text.ends_with(['\n', '\r']) {
            buffer.lines.push(BufferLine::new(
                "",
                LineEnding::None,
                AttrsList::new(attrs),
                Shaping::Advanced,
            ));
        }
        if let Some(alignment) = alignment {
            let align = to_cosmic_align(alignment);
            for line in &mut buffer.lines {
                line.set_align(Some(align));
            }
        }
        buffer.shape_until_scroll(&mut self.fonts, false);
        #[cfg(test)]
        {
            self.wrapped_cache.shapings += 1;
        }
        buffer
    }
    /// Shape inline styled text spans with per-span weight, italic, monospace,
    /// and color attributes (#106).
    pub(crate) fn rich_buffer(
        &mut self,
        spans: &[surface::TextSpan],
        style: &TextStyle,
        default_color: Color,
        width: Option<f32>,
    ) -> Arc<Buffer> {
        if self.default_family.is_none() {
            return Arc::new(Buffer::new(
                &mut self.fonts,
                Metrics::new(style.font_size, usable_line_height(style)),
            ));
        }
        let now = self.next_lookup_tick();
        let layout_query = SpanLayoutQuery::new(spans, style, default_color, width);
        let layout_hash = layout_query.hash_u64();
        if let Some(buffer) = self
            .span_layout_cache
            .get_mut(layout_hash, &layout_query, now)
        {
            return Arc::clone(buffer);
        }

        let clamped_width = width.map(|w| w.max(0.01));
        let line_height = usable_line_height(style);
        let letter_spacing = f32::from_bits(normalize_letter_spacing_bits(style.letter_spacing));
        let default_ink = glyphon::Color::rgba(
            default_color.0,
            default_color.1,
            default_color.2,
            default_color.3,
        );

        let shape_query = SpanShapeQuery::new(spans, style);
        let shape_hash = shape_query.hash_u64();
        let (buffer, shared_spans) = if let Some((key, entry)) = self
            .span_shaped_cache
            .get_entry_mut(shape_hash, &shape_query, now)
        {
            let shared = Arc::clone(&key.spans);
            (
                build_laid_out_buffer(
                    &entry.lines,
                    &mut self.layout_scratch,
                    style.font_size,
                    line_height,
                    letter_spacing,
                    clamped_width,
                    None,
                    Some(default_ink),
                ),
                shared,
            )
        } else {
            let shared = self
                .span_size_cache
                .get_entry_mut(shape_hash, &shape_query, now)
                .map(|(k, _)| Arc::clone(&k.spans))
                .unwrap_or_else(|| shape_query.alloc_spans());
            let (shaped, _) = self.shape_span_text(spans, style, None);
            let value_bytes = shaped.heap_bytes();
            let entry = self.span_shaped_cache.insert(
                shape_hash,
                shape_query.to_owned_with_spans(Arc::clone(&shared)),
                shaped,
                value_bytes,
                now,
            );
            let built = build_laid_out_buffer(
                &entry.lines,
                &mut self.layout_scratch,
                style.font_size,
                line_height,
                letter_spacing,
                clamped_width,
                None,
                Some(default_ink),
            );
            self.has_huge_entry |= self
                .span_shaped_cache
                .has_large_above(SHAPED_HUGE_EXPIRE_BYTES);
            (built, shared)
        };
        let buffer = Arc::new(buffer);
        let bytes = buffer_heap_bytes(&buffer);
        self.span_layout_cache.insert(
            layout_hash,
            layout_query.to_owned_with_spans(shared_spans),
            Arc::clone(&buffer),
            bytes,
            now,
        );
        enforce_shared_large_budget(
            &mut self.span_layout_cache,
            &mut self.span_shaped_cache,
            SHARED_LARGE_MAX_BYTES,
        );
        self.has_huge_entry |= self
            .span_layout_cache
            .has_large_above(LAYOUT_HUGE_EXPIRE_BYTES);
        buffer
    }

    fn shape_span_text(
        &mut self,
        spans: &[surface::TextSpan],
        style: &TextStyle,
        clamped_width: Option<f32>,
    ) -> (ShapedText, (f32, f32)) {
        let (base_family, base_weight) = self.resolve(&style.family, style.weight);
        let line_height = usable_line_height(style);
        let mut buffer = Buffer::new_empty(Metrics::new(style.font_size, line_height));
        let default_attrs = Attrs::new()
            .family(base_family)
            .weight(Weight(base_weight))
            .with_letter_spacing(style.letter_spacing);
        let has_italic = self
            .fonts
            .db()
            .faces()
            .any(|face| face.style == Style::Italic);
        let mono_family = FontFamily::Named("monospace".to_owned());
        let resolved: Vec<(&str, Attrs<'_>)> = spans
            .iter()
            .map(|span| {
                let req_weight = span.weight.unwrap_or(style.weight);
                let (family, weight) = if span.monospace {
                    // No face may have the name, and a span cannot name
                    // another one.
                    self.resolve_family(&mono_family, req_weight, false)
                } else {
                    self.resolve(&style.family, req_weight)
                };
                // An italic face of the default family is reached by name.
                let asked = if span.monospace {
                    &mono_family
                } else {
                    &style.family
                };
                let slanted = (span.italic && self.regular_face.is_some())
                    .then(|| self.resolve_styled(asked, req_weight, true));
                let (family, weight) = match slanted {
                    Some((Family::SansSerif, own, Style::Italic, _)) => (Family::SansSerif, own),
                    _ => (family, weight),
                };
                let mut attrs = Attrs::new()
                    .family(family)
                    .weight(Weight(weight))
                    .with_letter_spacing(style.letter_spacing);
                if let Some(ink) = span.color {
                    attrs = attrs.color(glyphon::Color::rgba(ink.0, ink.1, ink.2, ink.3));
                }
                if span.italic && has_italic {
                    attrs = attrs.style(Style::Italic);
                }
                (span.text.as_str(), attrs)
            })
            .collect();
        buffer.set_rich_text_unshaped(resolved, default_attrs, Shaping::Advanced);
        let mut lines = Vec::with_capacity(buffer.lines.len());
        for mut bl in buffer.lines {
            bl.shape_in_buffer(&mut self.layout_scratch, &mut self.fonts, 8);
            let mut shape = bl
                .shape_opt()
                .clone()
                .expect("shape_in_buffer shaped every line");
            bl.reset_shaping();
            if let Some(inner) = Arc::get_mut(&mut shape) {
                inner.shrink_to_fit();
            }
            let ending = bl.ending();
            let text = Arc::from(bl.into_text());
            lines.push(ShapedLine {
                text,
                ending,
                shape,
            });
        }
        let letter_spacing = f32::from_bits(normalize_letter_spacing_bits(style.letter_spacing));
        let (unbounded_size, no_wrap_width, fast_measure, measured) = measure_unbounded_and_width(
            &lines,
            &mut self.layout_scratch,
            &mut self.layout_lines,
            style.font_size,
            line_height,
            letter_spacing,
            clamped_width,
        );
        (
            ShapedText::new(
                lines.into_boxed_slice(),
                unbounded_size,
                no_wrap_width,
                fast_measure,
            ),
            measured,
        )
    }
}
/// Cached printable-ASCII (`0x20..=0x7E`) metrics and glyph IDs for one font
/// face whose shaping tables provably leave printable ASCII untouched.
#[derive(Clone, Debug)]
pub(crate) struct AsciiFace {
    pub(crate) glyph_ids: [u16; 95],
    pub(crate) x_advance: f32,
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
    /// Pre-built LTR glyph template cloned per character so every field
    /// (including `unicode_bidi::Level`) matches `cosmic-text`.
    pub(crate) template: LayoutGlyph,
}

fn morx_chain_flags(
    chain: &morx::Chain<'_>,
    feat: Option<&feat::Table<'_>>,
    ligatures: bool,
) -> u32 {
    let mut flags = chain.default_flags;
    if ligatures {
        return flags;
    }
    let Some(feat) = feat else {
        return flags;
    };
    // Matches `ShapePlanCache`'s `no_all_ligatures` (`liga`, `clig`, `dlig`,
    // `hlig`, `calt` = 0) mapped through `rustybuzz`'s `feature_mappings`.
    const DISABLED: [(u16, u16); 5] = [
        (1, 3),  // liga -> COMMON_LIGATURES_OFF
        (1, 19), // clig -> CONTEXTUAL_LIGATURES_OFF
        (1, 5),  // dlig -> RARE_LIGATURES_OFF
        (1, 21), // hlig -> HISTORICAL_LIGATURES_OFF
        (36, 1), // calt -> CONTEXTUAL_ALTERNATES_OFF
    ];
    let mut active = [false; DISABLED.len()];
    for (slot, &(kind, _)) in active.iter_mut().zip(&DISABLED) {
        *slot = feat
            .names
            .find(kind)
            .is_some_and(|feature| !feature.setting_names.is_empty());
    }
    for feature in chain.features {
        if DISABLED
            .iter()
            .zip(&active)
            .any(|(&(kind, setting), &enabled)| {
                enabled && feature.kind == kind && feature.setting == setting
            })
        {
            flags &= feature.disable_flags;
            flags |= feature.enable_flags;
        }
    }
    flags
}

fn morx_safe_for_ascii(
    table: &morx::Table<'_>,
    feat: Option<&feat::Table<'_>>,
    glyph_ids: &[u16; 95],
    ligatures: bool,
) -> bool {
    const START_OF_TEXT: u16 = 0;
    const START_OF_LINE: u16 = 1;
    const PERFORM_ACTION: u16 = 0x2000;
    const MAX_VISITED: usize = 4096;

    for chain in table.chains {
        let flags = morx_chain_flags(&chain, feat, ligatures);
        for subtable in chain.subtables {
            if subtable.feature_flags & flags == 0 {
                continue;
            }
            if !subtable.coverage.is_all_directions() && subtable.coverage.is_vertical() {
                continue;
            }
            let morx::SubtableKind::Ligature(ref lig) = subtable.kind else {
                return false;
            };
            let machine = &lig.state;
            let mut classes = vec![0u16, 1u16, 2u16, 3u16];
            for &gid in glyph_ids {
                if let Some(cls) = machine.class(GlyphId(gid)) {
                    if !classes.contains(&cls) {
                        classes.push(cls);
                    }
                }
            }
            let mut visited = std::collections::HashSet::new();
            let mut queue = vec![START_OF_TEXT, START_OF_LINE];
            visited.insert(START_OF_TEXT);
            visited.insert(START_OF_LINE);
            while let Some(state) = queue.pop() {
                for &cls in &classes {
                    let Some(entry) = machine.entry(state, cls) else {
                        return false;
                    };
                    if entry.flags & PERFORM_ACTION != 0 {
                        return false;
                    }
                    if visited.insert(entry.new_state) {
                        if visited.len() > MAX_VISITED {
                            return false;
                        }
                        queue.push(entry.new_state);
                    }
                }
            }
        }
    }
    true
}

fn build_ascii_face(
    fonts: &mut FontSystem,
    id: glyphon::fontdb::ID,
    family: Family<'_>,
    weight: u16,
    font_style: Style,
    flags: CacheKeyFlags,
    ligatures: bool,
) -> Option<AsciiFace> {
    let font = fonts.get_font(id)?;
    let face = font.rustybuzz();
    let tables = face.tables();
    if tables.gsub.is_some()
        || tables.gpos.is_some()
        || tables.gdef.is_some()
        || tables.kern.is_some()
        || tables.kerx.is_some()
        || tables.sbix.is_some()
        || tables.cbdt.is_some()
        || tables.colr.is_some()
        || tables.svg.is_some()
    {
        return None;
    }
    let units_per_em = face.units_per_em();
    if units_per_em == 0 {
        return None;
    }
    let font_scale = units_per_em as f32;
    let ascent = face.ascender() as f32 / font_scale;
    let descent = -face.descender() as f32 / font_scale;
    // Shape every printable ASCII character individually via cosmic-text so
    // `glyph_id` (including rustybuzz cmap subtable selection), advance,
    // offsets, and `unicode_bidi::Level` match the normal shaping path.
    let attrs = Attrs::new()
        .family(family)
        .weight(Weight(weight))
        .style(font_style)
        .cache_key_flags(flags)
        .with_ligatures(ligatures);
    let mut probe = Buffer::new(fonts, Metrics::new(16.0, 20.0));
    probe.set_size(fonts, None, None);
    probe.set_wrap(fonts, Wrap::None);
    let mut glyph_ids = [0u16; 95];
    let mut uniform_w = None;
    let mut uniform_adv = None;
    let mut template = None;
    let mut ch_buf = [0u8; 1];
    for (idx, byte) in (0x20u8..=0x7Eu8).enumerate() {
        ch_buf[0] = byte;
        let s = std::str::from_utf8(&ch_buf).ok()?;
        probe.set_text(fonts, s, attrs, Shaping::Advanced);
        probe.shape_until_scroll(fonts, false);
        let mut runs = probe.layout_runs();
        let run = runs.next()?;
        if runs.next().is_some() || run.glyphs.len() != 1 {
            return None;
        }
        let glyph = &run.glyphs[0];
        if glyph.font_id != id
            || glyph.glyph_id == 0
            || glyph.x != 0.0
            || glyph.y != 0.0
            || glyph.x_offset != 0.0
            || glyph.y_offset != 0.0
            || glyph.line_height_opt.is_some()
            || glyph.metadata != 0
        {
            return None;
        }
        if *uniform_w.get_or_insert(glyph.w) != glyph.w {
            return None;
        }
        glyph_ids[idx] = glyph.glyph_id;
        if template.is_none() {
            template = Some(glyph.clone());
        }
    }
    let font = fonts.get_font(id)?;
    let face = font.rustybuzz();
    for &gid in &glyph_ids {
        let adv = face.glyph_hor_advance(GlyphId(gid))?;
        if *uniform_adv.get_or_insert(adv) != adv {
            return None;
        }
    }
    let x_advance = uniform_adv? as f32 / font_scale;
    let tables = face.tables();
    if let Some(ref morx) = tables.morx {
        if !morx_safe_for_ascii(morx, tables.feat.as_ref(), &glyph_ids, ligatures) {
            return None;
        }
    }
    Some(AsciiFace {
        glyph_ids,
        x_advance,
        ascent,
        descent,
        template: template?,
    })
}

impl TextSystem {
    /// Return cached printable-ASCII fast-path metadata for the resolved face
    /// of `(style, bold, italic, ligatures)`, or `None` when the face must be
    /// shaped by `cosmic-text`.
    pub(crate) fn ascii_face(
        &mut self,
        style: &TextStyle,
        bold: bool,
        italic: bool,
        ligatures: bool,
    ) -> Option<(&AsciiFace, CacheKeyFlags)> {
        self.default_family.as_ref()?;
        let requested = if bold {
            TextStyle::WEIGHT_BOLD
        } else {
            style.weight
        };
        let (family, weight, font_style, flags) =
            self.resolve_styled(&style.family, requested, italic);
        let db = self.fonts.db();
        let default_family_name = db.family_name(&family);
        let id = db
            .faces()
            .filter(|face| {
                face.style == font_style
                    && face.stretch == Stretch::Normal
                    && face.weight.0 == weight
                    && face
                        .families
                        .iter()
                        .any(|(name, _)| name == default_family_name)
            })
            .min_by_key(|face| face.id)?
            .id;
        let entry = self.ascii_faces.entry((id, ligatures)).or_insert_with(|| {
            build_ascii_face(
                &mut self.fonts,
                id,
                family,
                weight,
                font_style,
                flags,
                ligatures,
            )
        });
        entry.as_ref().map(|face| (face, flags))
    }

    /// Shape one unwrapped run of grid cells. Each span has its own ink and
    /// may use bold and/or italic variants of the style's family.
    pub(crate) fn cell_run(
        &mut self,
        style: &TextStyle,
        ligatures: bool,
        // A span without a color takes the color it is drawn with.
        spans: &[(&str, Option<Color>, bool, bool)],
    ) -> Buffer {
        #[cfg(test)]
        {
            self.cell_runs += 1;
        }
        let regular = self.resolve_styled(&style.family, style.weight, false);
        let bold = self.resolve_styled(&style.family, TextStyle::WEIGHT_BOLD, false);
        let italic = self.resolve_styled(&style.family, style.weight, true);
        let bold_italic = self.resolve_styled(&style.family, TextStyle::WEIGHT_BOLD, true);
        fn make_attrs<'a>(
            (family, weight, font_style, flags): (Family<'a>, u16, Style, CacheKeyFlags),
            ligatures: bool,
        ) -> Attrs<'a> {
            Attrs::new()
                .family(family)
                .weight(Weight(weight))
                .style(font_style)
                .cache_key_flags(flags)
                .with_ligatures(ligatures)
        }
        let attrs = |is_bold: bool, is_italic: bool, synthesize_italic: bool| match (
            is_bold,
            is_italic,
            synthesize_italic,
        ) {
            (false, false, _) => make_attrs(regular, ligatures),
            (true, false, _) => make_attrs(bold, ligatures),
            (false, true, false) => make_attrs(italic, ligatures),
            (true, true, false) => make_attrs(bold_italic, ligatures),
            (false, true, true) => make_attrs(
                (
                    regular.0,
                    regular.1,
                    Style::Normal,
                    CacheKeyFlags::FAKE_ITALIC,
                ),
                ligatures,
            ),
            (true, true, true) => make_attrs(
                (bold.0, bold.1, Style::Normal, CacheKeyFlags::FAKE_ITALIC),
                ligatures,
            ),
        };
        let mut buffer = Buffer::new(
            &mut self.fonts,
            Metrics::new(style.font_size, usable_line_height(style)),
        );
        if self.default_family.is_none() {
            return buffer;
        }
        buffer.set_size(&mut self.fonts, None, None);
        buffer.set_wrap(&mut self.fonts, Wrap::None);
        buffer.set_rich_text(
            &mut self.fonts,
            spans.iter().map(|(text, color, is_bold, is_italic)| {
                (*text, colored(attrs(*is_bold, *is_italic, false), *color))
            }),
            attrs(false, false, false),
            Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut self.fonts, false);
        let used_real_italic = spans.iter().any(|(_, _, is_bold, is_italic)| {
            *is_italic && if *is_bold { bold_italic.2 } else { italic.2 } != Style::Normal
        });
        if used_real_italic
            && buffer
                .layout_runs()
                .any(|run| run.glyphs.iter().any(|glyph| glyph.glyph_id == 0))
        {
            // A real italic face lacked a glyph (e.g. CJK where only an upright
            // fallback face exists); re-shape italic spans with upright fallback +
            // synthesized slant so fallback glyphs remain visible and slanted.
            buffer.set_rich_text(
                &mut self.fonts,
                spans.iter().map(|(text, color, is_bold, is_italic)| {
                    (*text, colored(attrs(*is_bold, *is_italic, true), *color))
                }),
                attrs(false, false, false),
                Shaping::Advanced,
            );
            buffer.shape_until_scroll(&mut self.fonts, false);
        }
        buffer
    }
}
fn colored(attrs: Attrs<'_>, color: Option<Color>) -> Attrs<'_> {
    match color {
        Some(c) => attrs.color(glyphon::Color::rgba(c.0, c.1, c.2, c.3)),
        None => attrs,
    }
}
impl TextSystem {
    /// Where to strike through a row of a character grid: the baseline of
    /// its face and half the x-height above it.
    pub(crate) fn strike(&mut self, style: &TextStyle) -> Strike {
        let line = usable_line_height(style);
        let buffer = self.buffer("x", style, None);
        let shaped = buffer
            .layout_runs()
            .next()
            .and_then(|run| run.glyphs.first().map(|glyph| (run.line_y, glyph.font_id)));
        let (baseline, x_height) = match shaped {
            Some((baseline, id)) => {
                let x_height = self.fonts.get_font(id).and_then(|font| {
                    let metrics = font.as_swash().metrics(&[]);
                    let units = f32::from(metrics.units_per_em);
                    (units > 0. && metrics.x_height > 0.).then(|| metrics.x_height / units)
                });
                (baseline, x_height.unwrap_or(0.5))
            }
            // No font: the middle of the row.
            None => (line / 2. + style.font_size / 4., 0.5),
        };
        Strike {
            baseline,
            rise: x_height * style.font_size / 2.,
        }
    }
}

impl TextMeasurer for TextSystem {
    fn measure(&mut self, text: &str, size: f32, width: Option<f32>) -> (f32, f32) {
        self.measure_text(text, &TextStyle::new(size), width)
    }
    /// The exact advance of "0". `measure_text` rounds a width up, which
    /// would drift over the columns of a grid.
    fn cell_metrics(&mut self, style: &TextStyle) -> CellMetrics {
        let buffer = self.buffer("0", style, None);
        let width = buffer.layout_runs().fold(0f32, |w, run| w.max(run.line_w));
        CellMetrics {
            width: if width > 0. {
                width
            } else {
                style.font_size * 0.6
            },
            height: usable_line_height(style),
        }
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> (f32, f32) {
        if self.default_family.is_none() {
            return (
                0.,
                blank_layout(text, usable_line_height(style), 0.)
                    .height
                    .ceil(),
            );
        }
        let now = self.next_lookup_tick();
        let clamped_width = width.map(|w| w.max(0.01));
        let query = PlainTextQuery::new(text, style);
        let hash = query.hash_u64();
        let existing_shared =
            if let Some((key, entry)) = self.size_cache.get_entry_mut(hash, &query, now) {
                if let Some(size) = entry.try_answer(clamped_width) {
                    #[cfg(all(test, feature = "bundled-fonts"))]
                    {
                        self.size_cache_hits += 1;
                    }
                    return size;
                }
                Some(Arc::clone(&key.text))
            } else {
                None
            };

        let line_height = usable_line_height(style);
        let letter_spacing = f32::from_bits(normalize_letter_spacing_bits(style.letter_spacing));
        if let Some((shaped_key, shaped)) = self.shaped_cache.get_entry_mut(hash, &query, now) {
            #[cfg(all(test, feature = "bundled-fonts"))]
            {
                self.shaped_cache_hits += 1;
            }
            let shared = existing_shared.unwrap_or_else(|| Arc::clone(&shaped_key.text));
            let unbounded = shaped.unbounded_size;
            let no_wrap_width = shaped.no_wrap_width;
            let has_rtl = shaped.has_rtl;
            let size = match clamped_width {
                None => unbounded,
                Some(w) if w >= no_wrap_width => unbounded,
                Some(w) => measure_lines_at_width(
                    &shaped.lines,
                    shaped.fast_measure,
                    &mut self.layout_scratch,
                    &mut self.layout_lines,
                    style.font_size,
                    line_height,
                    letter_spacing,
                    Some(w),
                ),
            };
            if let Some(entry) = self.size_cache.get_mut(hash, &query, now) {
                if let Some(w) = clamped_width {
                    if w < entry.no_wrap_width {
                        entry.record_width_size(w.to_bits(), size);
                    }
                }
            } else {
                let mut size_entry = SizeEntry::new(unbounded, no_wrap_width, has_rtl);
                if let Some(w) = clamped_width {
                    if w < no_wrap_width {
                        size_entry.record_width_size(w.to_bits(), size);
                    }
                }
                self.size_cache
                    .insert(hash, query.to_owned_with_text(shared), size_entry, 0, now);
                self.has_huge_entry |= self.size_cache.has_over_budget();
            }
            return size;
        }

        #[cfg(all(test, feature = "bundled-fonts"))]
        {
            self.shaped_cache_misses += 1;
        }
        let shared = existing_shared.unwrap_or_else(|| Arc::from(text));
        let (shaped, size) = self.shape_plain_text(&shared, style, clamped_width);
        let unbounded = shaped.unbounded_size;
        let no_wrap_width = shaped.no_wrap_width;
        let has_rtl = shaped.has_rtl;
        let store_width = if !has_rtl && clamped_width.is_some_and(|w| w >= no_wrap_width) {
            None
        } else {
            width
        };
        let built = Arc::new(build_laid_out_buffer(
            &shaped.lines,
            &mut self.layout_scratch,
            style.font_size,
            line_height,
            letter_spacing,
            store_width.map(|w| w.max(0.01)),
            None,
            None,
        ));
        let value_bytes = shaped.heap_bytes();
        self.shaped_cache.insert(
            hash,
            query.to_owned_with_text(Arc::clone(&shared)),
            shaped,
            value_bytes,
            now,
        );
        enforce_shared_large_budget(
            &mut self.shaped_cache,
            &mut self.layout_cache,
            SHARED_LARGE_MAX_BYTES,
        );
        self.has_huge_entry |= self.shaped_cache.has_large_above(SHAPED_HUGE_EXPIRE_BYTES);

        let layout_query = PlainLayoutQuery::new(text, style, store_width, None);
        let layout_hash =
            layout_hash_from_shaped(hash, layout_query.width_bits, layout_query.alignment);
        let layout_bytes = buffer_heap_bytes(&built);
        let layout_key = PlainLayoutKey {
            text: Arc::clone(&shared),
            style: layout_query.style.to_owned(),
            width_bits: layout_query.width_bits,
            alignment: layout_query.alignment,
        };
        self.layout_cache
            .insert(layout_hash, layout_key, built, layout_bytes, now);
        enforce_shared_large_budget(
            &mut self.layout_cache,
            &mut self.shaped_cache,
            SHARED_LARGE_MAX_BYTES,
        );
        self.has_huge_entry |= self.layout_cache.has_large_above(LAYOUT_HUGE_EXPIRE_BYTES);

        if let Some(entry) = self.size_cache.get_mut(hash, &query, now) {
            if let Some(w) = clamped_width {
                if w < entry.no_wrap_width {
                    entry.record_width_size(w.to_bits(), size);
                }
            }
        } else {
            let mut size_entry = SizeEntry::new(unbounded, no_wrap_width, has_rtl);
            if let Some(w) = clamped_width {
                if w < no_wrap_width {
                    size_entry.record_width_size(w.to_bits(), size);
                }
            }
            self.size_cache
                .insert(hash, query.to_owned_with_text(shared), size_entry, 0, now);
            self.has_huge_entry |= self.size_cache.has_over_budget();
        }
        size
    }
    fn measure_wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: surface::TextWrap,
        width: Option<f32>,
    ) -> surface::WrappedMeasure {
        self.wrapped_measure(text, style, wrap, width)
    }
    fn measure_spans(
        &mut self,
        spans: &[surface::TextSpan],
        style: &TextStyle,
        width: Option<f32>,
    ) -> (f32, f32) {
        if self.default_family.is_none() {
            let joined: String = spans.iter().map(|s| s.text.as_str()).collect();
            return (
                0.,
                blank_layout(&joined, usable_line_height(style), 0.)
                    .height
                    .ceil(),
            );
        }
        let now = self.next_lookup_tick();
        let clamped_width = width.map(|w| w.max(0.01));
        let query = SpanShapeQuery::new(spans, style);
        let hash = query.hash_u64();
        let existing_shared =
            if let Some((key, entry)) = self.span_size_cache.get_entry_mut(hash, &query, now) {
                if let Some(size) = entry.try_answer(clamped_width) {
                    return size;
                }
                Some(Arc::clone(&key.spans))
            } else {
                None
            };

        let line_height = usable_line_height(style);
        let letter_spacing = f32::from_bits(normalize_letter_spacing_bits(style.letter_spacing));
        if let Some((shaped_key, shaped)) = self.span_shaped_cache.get_entry_mut(hash, &query, now)
        {
            let shared = existing_shared.unwrap_or_else(|| Arc::clone(&shaped_key.spans));
            let unbounded = shaped.unbounded_size;
            let no_wrap_width = shaped.no_wrap_width;
            let has_rtl = shaped.has_rtl;
            let size = match clamped_width {
                None => unbounded,
                Some(w) if w >= no_wrap_width => unbounded,
                Some(w) => measure_lines_at_width(
                    &shaped.lines,
                    shaped.fast_measure,
                    &mut self.layout_scratch,
                    &mut self.layout_lines,
                    style.font_size,
                    line_height,
                    letter_spacing,
                    Some(w),
                ),
            };
            if let Some(entry) = self.span_size_cache.get_mut(hash, &query, now) {
                if let Some(w) = clamped_width {
                    if w < entry.no_wrap_width {
                        entry.record_width_size(w.to_bits(), size);
                    }
                }
            } else {
                let mut size_entry = SizeEntry::new(unbounded, no_wrap_width, has_rtl);
                if let Some(w) = clamped_width {
                    if w < no_wrap_width {
                        size_entry.record_width_size(w.to_bits(), size);
                    }
                }
                self.span_size_cache.insert(
                    hash,
                    query.to_owned_with_spans(shared),
                    size_entry,
                    0,
                    now,
                );
                self.has_huge_entry |= self.span_size_cache.has_over_budget();
            }
            return size;
        }

        let shared = existing_shared.unwrap_or_else(|| query.alloc_spans());
        let (shaped, size) = self.shape_span_text(spans, style, clamped_width);
        let unbounded = shaped.unbounded_size;
        let no_wrap_width = shaped.no_wrap_width;
        let has_rtl = shaped.has_rtl;
        let value_bytes = shaped.heap_bytes();
        self.span_shaped_cache.insert(
            hash,
            query.to_owned_with_spans(Arc::clone(&shared)),
            shaped,
            value_bytes,
            now,
        );
        enforce_shared_large_budget(
            &mut self.span_shaped_cache,
            &mut self.span_layout_cache,
            SHARED_LARGE_MAX_BYTES,
        );
        self.has_huge_entry |= self
            .span_shaped_cache
            .has_large_above(SHAPED_HUGE_EXPIRE_BYTES);

        if let Some(entry) = self.span_size_cache.get_mut(hash, &query, now) {
            if let Some(w) = clamped_width {
                if w < entry.no_wrap_width {
                    entry.record_width_size(w.to_bits(), size);
                }
            }
        } else {
            let mut size_entry = SizeEntry::new(unbounded, no_wrap_width, has_rtl);
            if let Some(w) = clamped_width {
                if w < no_wrap_width {
                    size_entry.record_width_size(w.to_bits(), size);
                }
            }
            self.span_size_cache.insert(
                hash,
                query.to_owned_with_spans(shared),
                size_entry,
                0,
                now,
            );
            self.has_huge_entry |= self.span_size_cache.has_over_budget();
        }
        size
    }
    fn text_layout(&mut self, text: &str, size: f32, width: Option<f32>) -> TextLayout {
        self.text_layout_styled(text, &TextStyle::new(size), width)
    }
    fn text_layout_styled(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
    ) -> TextLayout {
        self.shaped_text_layout(text, style, width, None)
    }

    fn text_layout_aligned_styled(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: f32,
        alignment: TextAlignment,
    ) -> TextLayout {
        self.shaped_text_layout(text, style, Some(width), Some(alignment))
    }
}

impl TextSystem {
    fn shaped_text_layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> TextLayout {
        let empty_line_space = (width.unwrap_or_default() - 1.).max(0.);
        let empty_line_x = match alignment {
            Some(TextAlignment::Right) => empty_line_space,
            Some(TextAlignment::Center) => empty_line_space / 2.,
            _ => 0.,
        };
        if self.default_family.is_none() {
            return blank_layout(text, usable_line_height(style), empty_line_x);
        }
        let buffer = self.buffer_with_alignment(text, style, width, alignment);
        // Glyph ranges are local to the original paragraph, even on a soft
        // wrapped row. Count each original terminator's bytes once.
        let starts: Vec<_> = buffer
            .lines
            .iter()
            .scan(0, |offset, line| {
                let start = *offset;
                *offset += line.text().len() + line.ending().as_str().len();
                Some(start)
            })
            .collect();
        let mut clusters = Vec::new();
        let line_height = usable_line_height(style);
        let mut height = line_height;
        for run in buffer.layout_runs() {
            let base = starts[run.line_i];
            height = height.max(run.line_top + run.line_height);
            if run.glyphs.is_empty() {
                clusters.push(TextCluster {
                    bytes: base..base,
                    bounds: Rect::new(empty_line_x, run.line_top, 0., run.line_height),
                    rtl: run.rtl,
                });
            }
            for glyph in run.glyphs {
                clusters.push(TextCluster {
                    bytes: base + glyph.start..base + glyph.end,
                    bounds: Rect::new(glyph.x, run.line_top, glyph.w, run.line_height),
                    rtl: glyph.level.is_rtl(),
                });
            }
        }
        TextLayout {
            clusters,
            line_height,
            text_len: text.len(),
            height,
        }
    }
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod bundled_weight_tests {
    use super::*;

    fn tracking_style(spacing: f32) -> TextStyle {
        TextStyle {
            letter_spacing: spacing,
            ..TextStyle::new(20.)
        }
    }

    #[test]
    fn tracked_width_has_no_trailing_gap_and_matches_caret_and_selection() {
        let mut system = TextSystem::default();
        let ordinary = tracking_style(0.);
        let original = system.buffer("ABC", &ordinary, None);
        let run = original.layout_runs().next().unwrap();
        let base_width = run.line_w;
        let base_a = run.glyphs[0].w;
        for spacing in [1., -0.2] {
            let tracked = tracking_style(spacing);
            let buffer = system.buffer("ABC", &tracked, None);
            let run = buffer.layout_runs().next().unwrap();
            assert!((run.line_w - (base_width + spacing * 2.)).abs() < 0.001);
            let final_glyph = run.glyphs.last().unwrap();
            assert!((final_glyph.x + final_glyph.w - run.line_w).abs() < 0.001);
            let layout = system.text_layout_styled("ABC", &tracked, None);
            assert!((layout.caret(3).x - run.line_w).abs() < 0.001);
            let boundary = layout.caret(1).x;
            assert!((boundary - (base_a + spacing)).abs() < 0.001);
            assert!((layout.selection(0..1)[0].width - boundary).abs() < 0.001);
            assert_eq!(layout.hit(boundary - 0.1, 8.), 1);

            let width = (base_width + spacing * 2.) + 0.05;
            let wrapped = system.buffer("ABC ABC", &tracked, Some(width));
            let runs: Vec<_> = wrapped.layout_runs().collect();
            assert_eq!(runs.len(), 2, "{spacing} px: {runs:#?}");
            assert!(runs
                .iter()
                .all(|run| run.glyphs.len() == 3 && run.line_w <= width));
        }
    }

    #[test]
    fn tracked_fallback_keeps_an_overwide_grapheme_on_one_line() {
        let mut system = TextSystem::default();
        let text = "a\u{20dd}B";
        let tracked = tracking_style(1.);
        let buffer = system.buffer(text, &tracked, Some(5.));
        let runs: Vec<_> = buffer.layout_runs().collect();
        assert_eq!(runs.len(), 2);
        assert!(runs[0].glyphs.len() > 1);
        assert!(runs[0]
            .glyphs
            .iter()
            .all(|glyph| glyph.start == 0 && glyph.end == 4));
        assert!(runs[1]
            .glyphs
            .iter()
            .all(|glyph| glyph.start == 4 && glyph.end == 5));
        let layout = system.text_layout_styled(text, &tracked, Some(5.));
        assert_eq!(layout.selection(0..4).len(), 1);
        assert!(matches!(layout.hit(4., 8.), 0 | 4));
    }

    #[test]
    fn invisible_formatting_does_not_add_a_spacing_gap() {
        let mut system = TextSystem::default();
        for sample in ["AB", "A\u{200b}B"] {
            let plain = system.buffer(sample, &tracking_style(0.), None);
            let tracked = system.buffer(sample, &tracking_style(1.), None);
            let base = plain.layout_runs().next().unwrap().line_w;
            let width = tracked.layout_runs().next().unwrap().line_w;
            assert!(
                (width - base - 1.).abs() < 0.001,
                "{sample:?}: {base} → {width}"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tracked_mixed_rtl_preserves_cursive_and_matches_row_advance() {
        let mut fonts = FontSystem::new();
        let track = |fonts: &mut FontSystem, text: &str, px| {
            let mut buffer = Buffer::new(fonts, Metrics::new(20., 24.));
            let attrs = Attrs::new().with_letter_spacing(px);
            buffer.set_size(fonts, Some(300.), None);
            buffer.set_text(fonts, text, attrs, Shaping::Advanced);
            buffer
        };
        let plain = track(&mut fonts, "سلام", 0.);
        let spaced = track(&mut fonts, "سلام", 1.);
        let base = plain.layout_runs().next().unwrap();
        let run = spaced.layout_runs().next().unwrap();
        assert!(run.rtl && run.glyphs.iter().all(|glyph| glyph.glyph_id != 0));
        assert_eq!(base.line_w, run.line_w);
        assert_eq!(
            base.glyphs
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>(),
            run.glyphs
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>(),
        );
        let plain = track(&mut fonts, "سلام ABC", 0.);
        let spaced = track(&mut fonts, "سلام ABC", 1.);
        let base = plain.layout_runs().next().unwrap();
        let run = spaced.layout_runs().next().unwrap();
        // An Arabic word, a space and three Latin glyphs make four gaps.
        assert!((run.line_w - base.line_w - 4.).abs() < 0.001);
        let left = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        assert!((left - (300. - run.line_w)).abs() < 0.001);
    }

    #[test]
    fn tracking_groups_keep_shaped_graphemes_and_count_only_internal_row_gaps() {
        use glyphon::cosmic_text::{tracking_glyph_groups, ShapeGlyph};
        fn shaped(system: &mut TextSystem, text: &str) -> Vec<ShapeGlyph> {
            let mut buffer = system.shape_buffer(text, &TextStyle::new(20.), None, None);
            buffer
                .line_shape(&mut system.fonts, 0)
                .unwrap()
                .spans
                .iter()
                .flat_map(|span| span.words.iter())
                .flat_map(|word| word.glyphs.iter().cloned())
                .collect()
        }
        fn row_width(
            glyphs: &[ShapeGlyph],
            groups: &[glyphon::cosmic_text::TrackingGlyphGroup],
            spacing: f32,
            reverse: bool,
            count: usize,
        ) -> f32 {
            let iter: Box<dyn Iterator<Item = _>> = if reverse {
                Box::new(groups.iter().rev())
            } else {
                Box::new(groups.iter())
            };
            let chosen: Vec<_> = iter.take(count).collect();
            let widths: f32 = chosen
                .iter()
                .flat_map(|group| glyphs[group.glyphs.clone()].iter())
                .map(|glyph| glyph.width(20.))
                .sum();
            let gaps = chosen
                .windows(2)
                .filter(|pair| !pair[0].cursive && !pair[1].cursive)
                .count();
            widths + gaps as f32 * spacing
        }
        let mut system = TextSystem::default();
        let letters = shaped(&mut system, "ABC");
        let groups = tracking_glyph_groups("ABC", &letters);
        assert_eq!(
            groups.iter().map(|g| g.glyphs.clone()).collect::<Vec<_>>(),
            [0..1, 1..2, 2..3]
        );
        for reverse in [false, true] {
            for spacing in [-1., 1.] {
                let base = row_width(&letters, &groups, 0., reverse, 3);
                assert!(
                    (row_width(&letters, &groups, spacing, reverse, 3) - (base + 2. * spacing))
                        .abs()
                        < 0.001
                );
                let limit = base + 1.5 * spacing;
                let fits = row_width(&letters, &groups, spacing, reverse, 3) <= limit;
                assert_eq!(
                    fits,
                    spacing < 0.,
                    "candidate fitting counts exactly two internal gaps"
                );
                let one = row_width(&letters, &groups, 0., reverse, 1);
                assert_eq!(row_width(&letters, &groups, spacing, reverse, 1), one);
                let two = row_width(&letters, &groups, 0., reverse, 2);
                assert!(
                    (row_width(&letters, &groups, spacing, reverse, 2) - (two + spacing)).abs()
                        < 0.001
                );
            }
        }
        let text = "a\u{20dd}";
        let mut combining = shaped(&mut system, text);
        assert!(
            combining.len() >= 2,
            "fixture must shape to multiple glyphs"
        );
        for _ in 0..2 {
            let grouped = tracking_glyph_groups(text, &combining);
            assert_eq!(grouped.len(), 1, "all glyphs of one grapheme stay together");
            assert_eq!(grouped[0].glyphs, 0..combining.len());
            for spacing in [-1., 1.] {
                assert_eq!(
                    row_width(&combining, &grouped, spacing, false, 1),
                    row_width(&combining, &grouped, 0., false, 1)
                );
            }
            combining.reverse();
        }
        let arabic = "سلام";
        let glyphs = shaped(&mut system, arabic);
        let grouped = tracking_glyph_groups(arabic, &glyphs);
        assert!(!grouped.is_empty() && grouped.iter().all(|g| g.cursive));
        for reverse in [false, true] {
            for spacing in [-1., 1.] {
                assert_eq!(
                    row_width(&glyphs, &grouped, spacing, reverse, grouped.len()),
                    row_width(&glyphs, &grouped, 0., reverse, grouped.len())
                );
            }
        }
    }

    #[test]
    fn tracking_groups_cover_positional_joining_scripts_without_font_fixtures() {
        use glyphon::cosmic_text::tracking_glyph_groups;
        let mut system = TextSystem::default();
        let mut buffer = system.shape_buffer("AB", &TextStyle::new(20.), None, None);
        let source: Vec<_> = buffer
            .line_shape(&mut system.fonts, 0)
            .unwrap()
            .spans
            .iter()
            .flat_map(|span| span.words.iter())
            .flat_map(|word| word.glyphs.iter().cloned())
            .collect();
        assert_eq!(source.len(), 2, "bundled font must shape two glyphs");
        // Both pairs are dual-joining in Unicode ArabicShaping.txt. Use the
        // real glyph records with stable substituted byte ranges; no platform
        // font is needed to test script detection and grouping.
        for text in ["\u{a840}\u{a841}", "\u{10fb0}\u{10fb2}", "A\u{a840}B"] {
            let mut glyphs: Vec<_> = text
                .char_indices()
                .enumerate()
                .map(|(i, (start, c))| {
                    let mut glyph = source[i % source.len()].clone();
                    glyph.start = start;
                    glyph.end = start + c.len_utf8();
                    glyph
                })
                .collect();
            for _ in 0..2 {
                let groups = tracking_glyph_groups(text, &glyphs);
                assert_eq!(groups.len(), text.chars().count());
                assert!(
                    groups.iter().all(|group| group.cursive),
                    "whole word: {text:?}"
                );
                glyphs.reverse();
            }
        }
        let plain = tracking_glyph_groups("AB", &source);
        assert!(plain.iter().all(|group| !group.cursive));
    }

    #[test]
    fn tracking_groups_keep_a_long_shared_cluster_together() {
        use glyphon::cosmic_text::tracking_glyph_groups;
        let mut system = TextSystem::default();
        let mut buffer = system.shape_buffer("a\u{20dd}", &TextStyle::new(20.), None, None);
        let shaped: Vec<_> = buffer
            .line_shape(&mut system.fonts, 0)
            .unwrap()
            .spans
            .iter()
            .flat_map(|span| span.words.iter())
            .flat_map(|word| word.glyphs.iter().cloned())
            .collect();
        assert!(shaped.len() >= 2);
        let text = format!("a{}", "\u{20dd}".repeat(1024));
        let glyphs: Vec<_> = (0..1025)
            .map(|index| {
                let mut glyph = shaped[index % shaped.len()].clone();
                glyph.start = 0;
                glyph.end = text.len();
                glyph
            })
            .collect();
        let grouped = tracking_glyph_groups(&text, &glyphs);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].glyphs, 0..glyphs.len());
        assert!(!grouped[0].cursive);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tracking_groups_suppress_gaps_in_real_joined_arabic() {
        use glyphon::cosmic_text::tracking_glyph_groups;
        let mut fonts = FontSystem::new();
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(20., 24.));
        let text = "سلام";
        buffer.set_text(&mut fonts, text, Attrs::new(), Shaping::Advanced);
        let line = buffer.line_shape(&mut fonts, 0).unwrap();
        let glyphs: Vec<_> = line
            .spans
            .iter()
            .flat_map(|span| span.words.iter())
            .flat_map(|word| word.glyphs.iter().cloned())
            .collect();
        assert!(!glyphs.is_empty() && glyphs.iter().all(|glyph| glyph.glyph_id != 0));
        let groups = tracking_glyph_groups(text, &glyphs);
        assert!(groups.iter().all(|group| group.cursive));
        for reverse in [false, true] {
            let mut ordered = groups.clone();
            if reverse {
                ordered.reverse();
            }
            let width: f32 = ordered
                .iter()
                .flat_map(|g| glyphs[g.glyphs.clone()].iter())
                .map(|glyph| glyph.width(20.))
                .sum();
            for spacing in [-1., 1.] {
                let gap_count = ordered
                    .windows(2)
                    .filter(|pair| !pair[0].cursive && !pair[1].cursive)
                    .count();
                assert_eq!(width + gap_count as f32 * spacing, width);
            }
        }
        assert!(
            glyphs.len() < text.chars().count(),
            "the system font shapes a joined ligature"
        );
    }

    fn face_ids(
        system: &mut TextSystem,
        text: &str,
        family: FontFamily,
    ) -> Vec<glyphon::fontdb::ID> {
        let style = TextStyle {
            family,
            weight: 500,
            ..TextStyle::new(18.)
        };
        system
            .buffer(text, &style, None)
            .layout_runs()
            .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.font_id))
            .collect()
    }

    #[test]
    fn caller_same_family_medium_is_distinct_from_the_private_default_face() {
        let sample = "Surface 繁體中文";
        let mut system = TextSystem::default();
        let bundled = system.bundled_medium.expect("bundled Medium face");
        let before = face_ids(&mut system, sample, FontFamily::Default);
        assert!(!before.is_empty() && before.iter().all(|id| *id == bundled));

        // The bytes are the same, but the independently inserted database
        // face must win explicit family lookup instead of the bundled ID.
        system.add_font(CJK_MEDIUM.to_vec());
        let caller = system
            .fonts
            .db()
            .faces()
            .find(|face| {
                face.weight.0 == 500 && face.families.iter().any(|(name, _)| name == CJK_FAMILY)
            })
            .expect("caller Medium face")
            .id;
        assert_ne!(caller, bundled);
        let named = face_ids(
            &mut system,
            sample,
            FontFamily::Named(CJK_FAMILY.to_owned()),
        );
        assert!(!named.is_empty() && named.iter().all(|id| *id == caller));
        let default = face_ids(&mut system, sample, FontFamily::Default);
        assert_eq!(default, before);
    }

    fn faces(system: &mut TextSystem, text: &str, weight: u16) -> Vec<(String, u16, u16)> {
        let style = TextStyle {
            weight,
            ..TextStyle::new(18.)
        };
        let buffer = system.buffer(text, &style, None);
        buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| {
                let face = system
                    .fonts
                    .db()
                    .face(glyph.font_id)
                    .expect("resolved face");
                (face.families[0].0.clone(), face.weight.0, glyph.glyph_id)
            })
            .collect()
    }

    #[test]
    fn bundled_default_weights_select_real_faces_without_changing_legacy_weights() {
        let sample = "Surface 繁體中文";
        let mut bundled = TextSystem::default();
        let mut legacy = TextSystem::with_cjk_font(CJK_FONT);
        let regular = faces(&mut bundled, sample, 400);
        assert!(!regular.is_empty());
        assert_eq!(regular, faces(&mut legacy, sample, 400));
        let medium = faces(&mut bundled, sample, 500);
        assert!(!medium.is_empty());
        assert!(medium
            .iter()
            .all(|(family, weight, glyph)| family == BUNDLED_MEDIUM_FAMILY
                && *weight == 500
                && *glyph != 0));
        assert_ne!(regular, medium);
        assert_eq!(regular, faces(&mut legacy, sample, 500));
        assert_eq!(regular, faces(&mut bundled, sample, 550));
        assert_eq!(regular, faces(&mut bundled, sample, 499));
        assert_eq!(
            bundled.resolve(&FontFamily::Named(CJK_FAMILY.into()), 500),
            (Family::Name(CJK_FAMILY), 400)
        );
        let medium_style = TextStyle {
            weight: 500,
            ..TextStyle::new(18.)
        };
        let measured = bundled.measure_text(sample, &medium_style, Some(80.));
        let layout = bundled.text_layout_styled(sample, &medium_style, Some(80.));
        assert_eq!(measured.1, layout.height.ceil());
        assert!(!layout.clusters.is_empty());
        let bold = faces(&mut bundled, sample, 700);
        assert!(!bold.is_empty());
        assert!(
            bold.iter()
                .all(|(family, weight, glyph)| family == CJK_FAMILY
                    && *weight == 700
                    && *glyph != 0),
            "{bold:?}"
        );
        assert_eq!(bold, faces(&mut bundled, sample, 900));
        assert_eq!(bold, faces(&mut bundled, sample, 600));
        assert_eq!(
            bundled.resolve(&FontFamily::Named("Missing Family".into()), 700),
            bundled.resolve(&FontFamily::Default, 700)
        );
        let named = TextStyle {
            weight: 700,
            family: FontFamily::Named(CJK_FAMILY.to_owned()),
            ..TextStyle::new(18.)
        };
        let default_bold = TextStyle {
            weight: 700,
            ..TextStyle::new(18.)
        };
        assert_eq!(
            bundled.measure_text(sample, &named, Some(80.)),
            bundled.measure_text(sample, &default_bold, Some(80.))
        );
        assert_eq!(
            bundled.measure_text(sample, &TextStyle::new(18.), None),
            legacy.measure_text(sample, &TextStyle::new(18.), None)
        );
        let current = bundled.text_layout_styled(sample, &TextStyle::new(18.), None);
        let old = legacy.text_layout_styled(sample, &TextStyle::new(18.), None);
        assert_eq!(current.height, old.height);
        assert_eq!(current.line_height, old.line_height);
        assert_eq!(current.clusters.len(), old.clusters.len());
        for (a, b) in current.clusters.iter().zip(&old.clusters) {
            assert_eq!(a.bytes, b.bytes);
            assert_eq!(
                [a.bounds.x, a.bounds.y, a.bounds.width, a.bounds.height],
                [b.bounds.x, b.bounds.y, b.bounds.width, b.bounds.height]
            );
            assert_eq!(a.rtl, b.rtl);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn apple_color_emoji_mmap_rasterizes_color_bitmaps_for_single_vs16_and_zwj() {
        use glyphon::{SwashCache, SwashContent};
        use std::path::Path;
        use std::time::Instant;

        let system_fonts = [
            "/System/Library/Fonts/Apple Color Emoji.ttc",
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/Apple Symbols.ttf",
            "/System/Library/Fonts/Supplemental/STIXTwoMath.otf",
            "/System/Library/Fonts/ZapfDingbats.ttf",
            "/System/Library/Fonts/Apple Braille.ttf",
        ];

        let mut system = TextSystem::default();
        let start = Instant::now();
        for path in system_fonts {
            let p = Path::new(path);
            assert!(p.is_file(), "{path} expected on macOS");
            system
                .add_font_file(p)
                .unwrap_or_else(|e| panic!("mmap load {path}: {e}"));
        }
        let load_ms = start.elapsed().as_millis();
        assert!(
            load_ms < 250,
            "mmap load of macOS system fonts took {load_ms}ms (expected < 250ms)"
        );

        let mut swash = SwashCache::new();
        for (weight_name, weight) in [
            ("regular", TextStyle::WEIGHT_REGULAR),
            ("bold", TextStyle::WEIGHT_BOLD),
        ] {
            let style = TextStyle {
                family: FontFamily::Named("Menlo".to_owned()),
                weight,
                line_height: Some(17.),
                ..TextStyle::new(13.)
            };
            for sample in [
                "🚀",
                "🔥",
                "✅",
                "🤖",
                "⚠️",
                "⏸️",
                "⏺️",
                "▶️",
                "❤️",
                "👨‍💻",
                "🇹🇼",
            ] {
                let buffer = system.buffer(sample, &style, None);
                let glyphs: Vec<_> = buffer
                    .layout_runs()
                    .flat_map(|run| run.glyphs.iter().cloned())
                    .collect();
                assert!(
                    !glyphs.is_empty(),
                    "{weight_name} {sample:?}: expected shaped glyphs"
                );
                let mut saw_color = false;
                for glyph in &glyphs {
                    let phys = glyph.physical((0., 0.), 2.0);
                    let img = swash.get_image_uncached(&mut system.fonts, phys.cache_key);
                    assert_ne!(
                        glyph.glyph_id, 0,
                        "{weight_name} {sample:?}: shaped to .notdef"
                    );
                    if let Some(image) = img {
                        if image.content == SwashContent::Color
                            && image.placement.width > 0
                            && image.placement.height > 0
                            && image.data.iter().any(|&b| b != 0)
                        {
                            // At 13px / 2x scale, emoji bitmap must fit inside a 2-column cell (~31px x 34px).
                            assert!(
                                image.placement.width <= 32 && image.placement.height <= 34,
                                "{weight_name} {sample:?}: unexpected emoji bitmap size {:?}",
                                image.placement
                            );
                            saw_color = true;
                        }
                    }
                }
                assert!(
                    saw_color,
                    "{weight_name} {sample:?}: expected non-empty SwashContent::Color RGBA image"
                );
            }
        }
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn shaped_buffer_cache_reuses_identical_runs_and_invalidates_on_add_font() {
        let mut system = TextSystem::default();
        let style = TextStyle {
            line_height: Some(24.),
            ..TextStyle::new(16.)
        };
        let sample = "的一是不了人我在有他這中大來上國個到說們，為子和你地出道也時年。";

        let first = system.measure_text(sample, &style, Some(160.));
        assert_eq!(system.shaped_cache_misses(), 1);
        assert_eq!(system.size_cache_hits(), 0);
        assert_eq!(system.shaped_cache_hits(), 0);

        // Identical measure hits size_cache; layout and buffer_with_alignment(None)
        // reuse shaped lines and the laid-out buffer without reshaping.
        let second = system.measure_text(sample, &style, Some(160.));
        assert_eq!(first, second);
        let layout = system.text_layout_styled(sample, &style, Some(160.));
        assert_eq!(first.1, layout.height.ceil());
        let _buf = system.buffer_with_alignment(sample, &style, Some(160.), None);
        assert_eq!(system.shaped_cache_misses(), 1);
        assert_eq!(system.size_cache_hits(), 1);
        assert_eq!(system.shaped_cache_hits(), 0);
        assert_eq!(system.layout_cache_hits(), 2);

        // Different width or alignment reuses Level-1 shaped lines without reshaping.
        let _narrow = system.measure_text(sample, &style, Some(80.));
        let _centered =
            system.buffer_with_alignment(sample, &style, Some(160.), Some(TextAlignment::Center));
        assert_eq!(system.shaped_cache_misses(), 1);
        assert_eq!(system.shaped_cache_hits(), 2);

        // Adding a font invalidates size, shaped, and laid-out caches.
        system.add_font(include_bytes!("../assets/Tuffy.ttf").to_vec());
        assert_eq!(system.size_cache_len(), 0);
        assert_eq!(system.shaped_cache_len(), 0);
        assert_eq!(system.layout_cache_len(), 0);
        let after_font = system.measure_text(sample, &style, Some(160.));
        assert_eq!(first, after_font);
        assert_eq!(system.shaped_cache_misses(), 2);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn shaped_buffer_cache_is_bounded() {
        let mut system = TextSystem::default();
        let style = TextStyle::new(16.);
        for i in 0..(SHAPED_CACHE_CAPACITY + 32) {
            let text = format!("line {i} 測試文字");
            let _ = system.measure_text(&text, &style, Some(200.));
        }
        assert!(system.shaped_cache_len() <= SHAPED_CACHE_CAPACITY);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn rich_spans_cell_run_strike_metrics_and_alignment_cover_cpu_shaping() {
        let mut system = TextSystem::default();
        let style = TextStyle::new(14.);

        // measure, cell_metrics, strike, missing_glyphs, add_shared_font.
        let (w, h) = system.measure("Hello", 14., None);
        assert!(w > 0. && h > 0.);
        let metrics = system.cell_metrics(&style);
        assert!(metrics.width > 0. && metrics.height > 0.);
        let strike = system.strike(&style);
        assert!(strike.baseline > 0. && strike.rise > 0.);
        assert_eq!(system.missing_glyphs("Hello"), 0);
        system.add_shared_font(std::sync::Arc::new(
            include_bytes!("../assets/Tuffy.ttf").to_vec(),
        ));

        // rich_buffer & measure_spans with weight/color/family overrides.
        let spans = vec![
            surface::TextSpan::new("plain "),
            surface::TextSpan::new("bold").weight(TextStyle::WEIGHT_BOLD),
            surface::TextSpan::new(" red").color(Color::rgb(200, 10, 10)),
        ];
        let (sw, sh) = system.measure_spans(&spans, &style, Some(200.));
        assert!(sw > 0. && sh > 0.);

        // cell_run with normal and bold spans.
        let run = system.cell_run(
            &style,
            false,
            &[
                ("ab", Some(Color::rgb(255, 255, 255)), false, false),
                ("cd", Some(Color::rgb(100, 200, 50)), true, false),
            ],
        );
        assert!(run.layout_runs().count() >= 1);

        // text_layout and text_layout_aligned_styled (Left, Center, Right, empty).
        let l0 = system.text_layout("abc", 14., Some(120.));
        assert!(l0.height > 0.);
        for align in [
            TextAlignment::Left,
            TextAlignment::Center,
            TextAlignment::Right,
        ] {
            let l_nonempty = system.text_layout_aligned_styled("hi", &style, 120., align);
            assert!(l_nonempty.height > 0.);
            let l_empty = system.text_layout_aligned_styled("", &style, 120., align);
            assert!(l_empty.height > 0.);
        }

        // Empty font database fallback paths (blank_layout, strike, cell_metrics, measure_spans).
        let mut empty =
            TextSystem::from_database(glyphon::fontdb::Database::new(), Vec::new(), None);
        let (ew, eh) = empty.measure_text("a\nb", &style, None);
        assert_eq!(ew, 0.);
        assert!(eh > 0.);
        let (esw, esh) = empty.measure_spans(&spans, &style, None);
        assert_eq!(esw, 0.);
        assert!(esh > 0.);
        let em = empty.cell_metrics(&style);
        assert!((em.width - style.font_size * 0.6).abs() < 1e-3);
        let es = empty.strike(&style);
        assert!(es.baseline > 0. && es.rise > 0.);
        let _ = empty.cell_run(&style, false, &[("x", None, false, false)]);
    }
}
