//! Reads the Kotlin token files that Google generates.
//!
//! It knows only the forms that the generator writes. Another form is kept as
//! text, and is an error when a row of the map needs it.

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

/// `CornerFull`, as the token crate writes it in CSS.
const FULL: f32 = 9999.;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A size in dp or sp, an opacity, a weight, a duration or a spring value.
    Number(f32),
    /// An opacity as our 8-bit alpha. Only ours.
    Alpha(u8),
    /// The radius of the corners that are round. Only ours.
    Corner(f32),
    /// Top start, top end, bottom end, bottom start.
    Corners([f32; 4]),
    Full,
    /// A role of the type scale.
    Type(String),
    Easing([f32; 4]),
    Color(String),
    Elevation(String),
    /// A form that is not compared, for example a font family.
    Other(String),
}

impl Value {
    pub fn number(value: f32) -> Self {
        Self::Number(value)
    }

    pub fn corner(radius: f32) -> Self {
        if radius >= FULL {
            Self::Full
        } else {
            Self::Corner(radius)
        }
    }

    /// Whether Google's value `self` and our value `ours` mean the same.
    pub fn same(&self, ours: &Self) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        match (self, ours) {
            (Self::Number(a), Self::Number(b)) | (Self::Corner(a), Self::Corner(b)) => near(*a, *b),
            (Self::Number(opacity), Self::Alpha(alpha)) => {
                (opacity * 255.).round() == f32::from(*alpha)
            }
            (Self::Corners(all), Self::Corner(b)) => {
                near(all.iter().copied().fold(0., f32::max), *b)
            }
            (Self::Corners(a), Self::Corners(b)) | (Self::Easing(a), Self::Easing(b)) => {
                a.iter().zip(b).all(|(a, b)| near(*a, *b))
            }
            (a, b) => a == b,
        }
    }

    /// Whether a token with this value belongs in the count of missing ones.
    pub fn is_compared(&self) -> bool {
        !matches!(self, Self::Color(_) | Self::Elevation(_) | Self::Other(_))
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Alpha(n) => write!(f, "alpha {n}"),
            Self::Corner(n) => write!(f, "corner {n}"),
            Self::Corners([a, b, c, d]) if a == b && b == c && c == d => write!(f, "corner {a}"),
            Self::Corners([a, b, c, d]) => write!(f, "corners {a} {b} {c} {d}"),
            Self::Full => write!(f, "full"),
            Self::Type(name) | Self::Color(name) | Self::Elevation(name) | Self::Other(name) => {
                write!(f, "{name}")
            }
            Self::Easing([a, b, c, d]) => write!(f, "easing {a} {b} {c} {d}"),
        }
    }
}

/// The tokens of all files: `Dialog.IconSize` and the Kotlin text of its value.
#[derive(Clone, Debug, Default)]
pub struct Tokens {
    values: BTreeMap<String, String>,
}

impl Tokens {
    /// All `*Tokens.kt` files of a folder.
    pub fn from_dir(dir: &Path) -> Result<Self> {
        let mut tokens = Self::default();
        let entries =
            std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?;
        let mut files = 0;
        for entry in entries {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // A class that puts the type scale together; it has no values.
            if !name.ends_with("Tokens.kt") || name == "TypographyTokens.kt" {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            tokens.add(&name, &text)?;
            files += 1;
        }
        if files == 0 {
            bail!("{} has no *Tokens.kt file", dir.display());
        }
        Ok(tokens)
    }

    pub fn add(&mut self, file: &str, text: &str) -> Result<()> {
        let text = without_comments(text);
        let (_, body) = text
            .split_once("object ")
            .with_context(|| format!("{file} has no token object"))?;
        let (name, body) = body
            .split_once('{')
            .with_context(|| format!("{file} has no token object"))?;
        let object = name
            .trim()
            .strip_suffix("Tokens")
            .with_context(|| format!("{file}: `{}` is no token object", name.trim()))?;
        for part in declarations(body) {
            let name: String = part
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let value = part
                .split_once('=')
                .map(|(_, value)| value.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|value| !name.is_empty() && !value.is_empty())
                .with_context(|| format!("{file}: `{name}` has no value"))?;
            self.values.insert(format!("{object}.{name}"), value);
        }
        Ok(())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// The Kotlin text of a token.
    pub fn get(&self, token: &str) -> Option<&str> {
        self.values.get(token).map(String::as_str)
    }

    pub fn value(&self, token: &str) -> Result<Value> {
        self.resolve(token, 0)
    }

    fn resolve(&self, token: &str, depth: usize) -> Result<Value> {
        let text = self
            .get(token)
            .with_context(|| format!("no token {token}"))?;
        if depth > 8 {
            bail!("{token} refers to itself");
        }
        if token.ends_with("Percent") {
            return Ok(match number(text) {
                Some(50.) => Value::Full,
                Some(percent) => Value::Number(percent),
                None => Value::Other(text.to_owned()),
            });
        }
        if let Some((object, name)) = text.split_once("Tokens.") {
            if is_name(object) && is_name(name) {
                return match object {
                    "ColorSchemeKey" => Ok(Value::Color(name.to_owned())),
                    "TypographyKey" => Ok(Value::Type(name.to_owned())),
                    "Elevation" => Ok(Value::Elevation(name.to_owned())),
                    "MotionSchemeKey" => Ok(Value::Other(name.to_owned())),
                    "ShapeKey" => self.resolve(&format!("Shape.{name}"), depth + 1),
                    _ => self.resolve(&format!("{object}.{name}"), depth + 1),
                };
            }
        }
        Ok(literal(text).unwrap_or_else(|| Value::Other(text.to_owned())))
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(char::is_alphanumeric)
}

fn literal(text: &str) -> Option<Value> {
    if let Some(value) = number(text) {
        return Some(Value::Number(value));
    }
    match text {
        "CircleShape" => return Some(Value::Full),
        "RectangleShape" => return Some(Value::Corners([0.; 4])),
        "FontWeight.Normal" => return Some(Value::Number(400.)),
        "FontWeight.Medium" => return Some(Value::Number(500.)),
        "FontWeight.Bold" => return Some(Value::Number(700.)),
        _ => {}
    }
    let (call, arguments) = text.strip_suffix(')')?.split_once('(')?;
    let numbers = arguments
        .split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| number(a.split_once('=').map_or(a, |(_, value)| value.trim())))
        .collect::<Option<Vec<f32>>>()?;
    match (call, numbers.as_slice()) {
        ("RoundedCornerShape" | "CornerSize", [all]) => Some(Value::Corners([*all; 4])),
        ("RoundedCornerShape", [a, b, c, d]) => Some(Value::Corners([*a, *b, *c, *d])),
        ("CubicBezierEasing", [a, b, c, d]) => Some(Value::Easing([*a, *b, *c, *d])),
        ("FontWeight", [weight]) => Some(Value::Number(*weight)),
        _ => None,
    }
}

/// `24.0.dp`, `16.sp`, `0.38f` or `700.0`.
fn number(text: &str) -> Option<f32> {
    let text = text
        .strip_suffix(".dp")
        .or_else(|| text.strip_suffix(".sp"))
        .or_else(|| text.strip_suffix('f'))
        .unwrap_or(text);
    let digits = text.strip_prefix('-').unwrap_or(text);
    let plain = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    plain.then(|| text.parse().ok()).flatten()
}

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..]
            .split_once("*/")
            .map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    out.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text after each `val`, up to the next declaration.
fn declarations(body: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in body.lines().map(str::trim) {
        let start = line
            .split_once("val ")
            .filter(|(before, _)| before.split_whitespace().all(is_name));
        match (start, parts.last_mut()) {
            (Some((_, rest)), _) => parts.push(rest.to_owned()),
            (None, Some(part)) if line != "}" => {
                part.push(' ');
                part.push_str(line);
            }
            _ => {}
        }
    }
    parts
}
