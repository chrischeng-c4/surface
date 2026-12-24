//! The small copy of the style sheet (issue 569): the same text without
//! comments, indentation, blank lines and spaces at line ends.
//!
//! `cargo xtask material-css` writes it. This is no minifier: it does not rename
//! or join anything, and it keeps the line ends. It knows the CSS that this crate
//! has, and is not meant for other files. The small copy of the script is made
//! in `xtask/src/small_js.rs` (issue 616).
//!
//! It stops with a panic when a string or a comment does not end where it must.
//! Text that it reads wrongly mostly ends that way, so a wrong file is not
//! written.

/// The start of the one comment that stays: it names the version.
const BANNER: &str = "/* surface-material-html v";

/// `css` without comments and indentation. The version comment stays.
///
/// A comment that touches a token on both sides becomes `/**/`: a space there
/// would change `a.b` to `a .b`, and nothing would change `1 2` to `12`.
pub fn small_css(css: &str) -> String {
    let mut text = Text::new(css);
    while let Some(c) = text.peek() {
        if text.rest.starts_with(BANNER) {
            text.copy(comment_len(text.rest));
        } else if text.rest.starts_with("/*") {
            text.skip(comment_len(text.rest));
            if text.touches_both_sides() {
                text.out.push_str("/**/");
            }
        } else if c == '"' || c == '\'' {
            text.copy(quoted_len(text.rest, c));
        } else if text.starts_url() {
            // An address without quotes can hold `/*`.
            text.copy(end_of(text.rest, 4, ')'));
        } else if c == '\\' {
            text.copy_escape();
        } else {
            text.copy_code(c);
        }
    }
    text.finish()
}

struct Text<'a> {
    rest: &'a str,
    out: String,
}

impl<'a> Text<'a> {
    fn new(rest: &'a str) -> Self {
        Self {
            rest,
            out: String::with_capacity(rest.len()),
        }
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn skip(&mut self, len: usize) {
        self.rest = &self.rest[len..];
    }

    fn copy(&mut self, len: usize) {
        self.out.push_str(&self.rest[..len]);
        self.skip(len);
    }

    /// Copy one character of code, but no indentation and no blank line.
    fn copy_code(&mut self, c: char) {
        match c {
            '\n' => {
                self.skip(1);
                self.end_line();
            }
            ' ' | '\t' | '\r' if self.at_line_start() => self.skip(1),
            _ => self.copy(c.len_utf8()),
        }
    }

    fn at_line_start(&self) -> bool {
        self.out.is_empty() || self.out.ends_with('\n')
    }

    fn end_line(&mut self) {
        let end = self.out.trim_end_matches([' ', '\t', '\r']).len();
        self.out.truncate(end);
        if !self.at_line_start() {
            self.out.push('\n');
        }
    }

    /// After a comment: true when no space stands on either side of it. With a
    /// space before it, the spaces after it go.
    fn touches_both_sides(&mut self) -> bool {
        if self.at_line_start() || self.out.ends_with([' ', '\t']) {
            self.rest = self.rest.trim_start_matches([' ', '\t']);
            return false;
        }
        self.peek().is_some_and(|c| !c.is_whitespace())
    }

    fn starts_url(&self) -> bool {
        let Some(start) = self.rest.get(..4) else {
            return false;
        };
        start.eq_ignore_ascii_case("url(")
            && !self.out.ends_with(is_name)
            && !self.rest[4..].trim_start().starts_with(['"', '\''])
    }

    /// Copy a backslash and the character that it escapes.
    fn copy_escape(&mut self) {
        let len = self.rest.chars().take(2).map(char::len_utf8).sum();
        self.copy(len);
    }

    fn finish(mut self) -> String {
        if !self.out.is_empty() {
            self.end_line();
        }
        self.out
    }
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || c == '-'
}

fn comment_len(text: &str) -> usize {
    match text[2..].find("*/") {
        Some(end) => end + 4,
        None => panic!("a comment does not end: {}", start_of(text)),
    }
}

fn quoted_len(text: &str, quote: char) -> usize {
    end_of(text, 1, quote)
}

/// The length up to `end` with it, from the byte `from` on. A backslash escapes
/// the next character, also a line end.
fn end_of(text: &str, from: usize, end: char) -> usize {
    let mut chars = text[from..].char_indices();
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == end {
            return from + at + c.len_utf8();
        } else if c == '\n' {
            break;
        }
    }
    panic!("no {end} on this line: {}", start_of(text));
}

/// Enough of `text` to find the place.
fn start_of(text: &str) -> String {
    text.chars().take(80).collect()
}
