//! The Latin fonts of the WebGPU previews (issue 490).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use surface::TextStyle;
use surface_docs_site::fonts::FONTS;
use ttf_parser::{name_id, Face, GlyphId, OutlineBuilder, Style, Width};

/// Weight of each registered font, and the pinned file it is made from. Text
/// without a family uses the first font, so Regular comes first.
const SOURCES: [(u16, &str); 3] = [
    (TextStyle::WEIGHT_REGULAR, "NotoSansCJKtc-Regular.otf"),
    (TextStyle::WEIGHT_MEDIUM, "NotoSansCJKtc-Medium.otf"),
    (TextStyle::WEIGHT_BOLD, "NotoSansCJKtc-Bold.otf"),
];

/// The last font. It has letters that Noto Sans CJK TC lacks, and draws them
/// with the bundled fonts too.
const FALLBACK: &str = "Tuffy.ttf";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn all() -> Vec<Face<'static>> {
    FONTS
        .iter()
        .map(|bytes| Face::parse(bytes, 0).expect("a font file"))
        .collect()
}

/// Regular, Medium and Bold.
fn faces() -> Vec<Face<'static>> {
    let mut faces = all();
    assert!(faces.len() >= SOURCES.len(), "Regular, Medium and Bold");
    faces.truncate(SOURCES.len());
    faces
}

fn names(face: &Face<'_>, id: u16) -> Vec<String> {
    face.names()
        .into_iter()
        .filter(|name| name.name_id == id)
        .filter_map(|name| name.to_string())
        .collect()
}

/// The family that the font database reads: the typographic one, if any.
fn family(face: &Face<'_>) -> String {
    let typographic = names(face, name_id::TYPOGRAPHIC_FAMILY);
    let plain = names(face, name_id::FAMILY);
    typographic
        .into_iter()
        .chain(plain)
        .next()
        .expect("a family")
}

#[test]
fn the_fonts_are_the_three_weights_of_one_family() {
    let faces = faces();
    for (face, (weight, file)) in faces.iter().zip(SOURCES) {
        assert_eq!(face.weight().to_number(), weight, "{file}");
        assert_eq!(face.style(), Style::Normal, "{file}");
        assert_eq!(face.width(), Width::Normal, "{file}");
        // Another family name would leave its weight out of the default family.
        assert_eq!(family(face), family(&faces[0]), "{file}");
    }
}

/// The license asks for its notice in each copy.
#[test]
fn each_font_carries_its_copyright_and_license() {
    for face in faces() {
        assert!(!names(&face, name_id::COPYRIGHT_NOTICE).is_empty());
        let license = names(&face, name_id::LICENSE).join(" ");
        assert!(license.contains("SIL Open Font License"), "{license}");
    }
    let fallback = all().pop().expect("a font");
    assert!(names(&fallback, name_id::LICENSE)
        .join(" ")
        .contains("Public Domain"));
}

/// A reader can type into the canvas text field. These letters worked with the
/// bundled fonts, so they must not turn into empty boxes.
#[test]
fn typed_text_of_europe_has_a_glyph_in_one_of_the_fonts() {
    let faces = all();
    for text in [
        "Łódź",
        "Dvořák",
        "Şişli",
        "Győr",
        "Târgu Mureș",
        "Ελλάδα",
        "Привет",
    ] {
        let missing: String = text
            .chars()
            .filter(|c| c.is_alphabetic())
            .filter(|c| faces.iter().all(|face| face.glyph_index(*c).is_none()))
            .collect();
        assert_eq!(missing, "", "{text}");
    }
}

/// No font has a glyph for `ế` or `ἀ`. The shaper then draws the letter and its
/// marks one by one, all from one font, so the fallback needs the plain letters
/// too.
#[test]
fn the_fallback_font_has_the_letters_and_marks_of_composed_text() {
    let faces = all();
    let fallback = faces.last().expect("a font");
    for (text, parts) in [
        ("Tiếng Việt", "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t"),
        ("ἀρχή", "α\u{313}ρχη\u{301}"),
    ] {
        let missing: Vec<char> = parts
            .chars()
            .filter(|c| *c != ' ' && fallback.glyph_index(*c).is_none())
            .collect();
        assert!(missing.is_empty(), "{text}: {missing:?}");
    }
}

/// The fallback has a family of its own, so it adds no weight to the default.
#[test]
fn the_fallback_font_is_last_and_is_not_of_the_default_family() {
    let faces = all();
    assert_eq!(faces.len(), SOURCES.len() + 1);
    assert_ne!(family(&faces[SOURCES.len()]), family(&faces[0]));
}

/// Every character of the files that make the text of the canvas previews.
fn preview_characters() -> BTreeSet<char> {
    let site = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![site.join("src/home.rs"), site.join("src/scene.rs")];
    let before = files.len();
    for story in std::fs::read_dir(site.join("stories")).unwrap() {
        for file in ["story.rs", "canvas.rs", "preview.rs"] {
            let path = story.as_ref().unwrap().path().join(file);
            if path.is_file() {
                files.push(path);
            }
        }
    }
    assert!(files.len() > before, "no story");
    files
        .iter()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file).unwrap();
            text.chars().collect::<Vec<_>>()
        })
        .filter(|c| !c.is_control())
        .collect()
}

#[test]
fn each_font_has_the_characters_of_the_previews_and_of_latin_text() {
    let wanted: BTreeSet<char> = preview_characters()
        .into_iter()
        .chain(' '..='~')
        // Words that a reader may type into the canvas text field.
        .chain("Zoë’s “crème brûlée” – año, Straße, €5…".chars())
        .collect();
    for (face, (_, file)) in faces().iter().zip(SOURCES) {
        let missing: String = wanted
            .iter()
            .filter(|c| face.glyph_index(**c).is_none_or(|glyph| glyph.0 == 0))
            .collect();
        assert_eq!(missing, "", "{file}");
    }
}

#[derive(Default, PartialEq, Debug)]
struct Outline(Vec<(char, [f32; 6])>);

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(('M', [x, y, 0., 0., 0., 0.]));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(('L', [x, y, 0., 0., 0., 0.]));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.push(('Q', [x1, y1, x, y, 0., 0.]));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.push(('C', [x1, y1, x2, y2, x, y]));
    }
    fn close(&mut self) {
        self.0.push(('Z', [0.; 6]));
    }
}

fn glyph(face: &Face<'_>, id: GlyphId) -> (Option<u16>, Outline) {
    let mut outline = Outline::default();
    face.outline_glyph(id, &mut outline);
    (face.glyph_hor_advance(id), outline)
}

/// The previews keep the look that they have with the bundled fonts.
#[test]
fn each_glyph_is_the_glyph_of_the_pinned_font() {
    let sources = SOURCES.map(|(_, file)| file).into_iter().chain([FALLBACK]);
    let mut compared = 0;
    for (face, file) in all().iter().zip(sources) {
        let path = root().join("crates/surface-wgpu/assets").join(file);
        let bytes = std::fs::read(path).unwrap();
        let source = Face::parse(&bytes, 0).unwrap();
        assert_eq!(face.units_per_em(), source.units_per_em(), "{file}");
        assert_eq!(face.ascender(), source.ascender(), "{file}");
        assert_eq!(face.descender(), source.descender(), "{file}");
        assert_eq!(face.line_gap(), source.line_gap(), "{file}");
        assert_eq!(face.x_height(), source.x_height(), "{file}");
        let mut count = 0;
        for c in ' '..='\u{2212}' {
            let Some(id) = face.glyph_index(c) else {
                continue;
            };
            let original = source.glyph_index(c).expect("in the pinned font");
            assert_eq!(glyph(face, id), glyph(&source, original), "{file}: {c:?}");
            count += 1;
        }
        assert!(count > 200, "{file}: {count} characters");
        compared += 1;
    }
    assert!(compared >= SOURCES.len(), "{compared} fonts");
}

/// Cargo turns a feature on for the whole build when one dependency asks for
/// it, so this reads the features that Cargo resolves for the wasm module.
#[test]
fn the_wasm_module_builds_without_the_bundled_fonts() {
    let output = Command::new(env!("CARGO"))
        .current_dir(root())
        .args(["tree", "--locked", "--package", "surface-docs-site"])
        .args(["--target", "wasm32-unknown-unknown", "--edges", "normal"])
        .args(["--prefix", "none", "--format", "{p} features:{f}"])
        .output()
        .expect("cargo runs");
    let tree = String::from_utf8_lossy(&output.stdout);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
    for name in ["surface-platform", "surface-wgpu"] {
        let line = tree
            .lines()
            .find(|line| line.starts_with(&format!("{name} ")))
            .unwrap_or_else(|| panic!("no {name} in the tree"));
        assert!(!line.contains("bundled-fonts"), "{line}");
    }
}
