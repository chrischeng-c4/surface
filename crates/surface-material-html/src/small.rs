//! Small copies of the style sheet and the script (issue 569): the same text
//! without comments, indentation, blank lines and spaces at line ends.
//!
//! `cargo xtask material-css` writes them. This is no minifier: it does not
//! rename or join anything, and it keeps the line ends, because a line end can
//! end a statement. It knows the CSS and JavaScript that this crate has, and is
//! not meant for other files.
//!
//! It stops with a panic when a string, a regular expression, a comment or a
//! template literal does not end where it must. Text that it reads wrongly
//! mostly ends that way, so a wrong file is not written.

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

/// `js` without comments and indentation.
///
/// A `/` after a value is a division, and starts a regular expression anywhere
/// else. Two cases need the whole grammar, and this does not know them: after
/// `)` a `/` is always a division, also after `if (…)`, and after `}` it always
/// starts a regular expression.
pub fn small_js(js: &str) -> String {
    let mut text = Text::new(js);
    // The open braces of each `${` around this place.
    let mut templates: Vec<usize> = Vec::new();
    while let Some(c) = text.peek() {
        if text.rest.starts_with("//") {
            text.skip(text.rest.find('\n').unwrap_or(text.rest.len()));
        } else if text.rest.starts_with("/*") {
            let len = comment_len(text.rest);
            let ends_line = text.rest[..len].contains('\n');
            text.skip(len);
            if ends_line {
                text.end_line();
            } else if text.touches_both_sides() {
                text.out.push(' ');
            }
        } else if c == '"' || c == '\'' {
            text.copy(quoted_len(text.rest, c));
        } else if c == '/' && !text.ends_with_value() {
            text.copy(regex_len(text.rest));
        } else if c == '`' {
            text.copy(1);
            text.copy_template(&mut templates);
        } else if c == '}' && templates.last() == Some(&0) {
            templates.pop();
            text.copy(1);
            text.copy_template(&mut templates);
        } else {
            match (c, templates.last_mut()) {
                ('{', Some(open)) => *open += 1,
                ('}', Some(open)) => *open -= 1,
                _ => {}
            }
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

    /// Copy a template literal up to its end, or up to the code of a `${`.
    fn copy_template(&mut self, templates: &mut Vec<usize>) {
        let mut chars = self.rest.char_indices();
        while let Some((at, c)) = chars.next() {
            if c == '\\' {
                chars.next();
            } else if c == '`' {
                return self.copy(at + 1);
            } else if c == '$' && self.rest[at + 1..].starts_with('{') {
                templates.push(0);
                return self.copy(at + 2);
            }
        }
        panic!("a template literal does not end: {}", start_of(self.rest));
    }

    /// Copy a backslash and the character that it escapes.
    fn copy_escape(&mut self) {
        let len = self.rest.chars().take(2).map(char::len_utf8).sum();
        self.copy(len);
    }

    /// True when the code so far ends with a value, so a `/` divides it.
    fn ends_with_value(&self) -> bool {
        const BEFORE_A_VALUE: [&str; 14] = [
            "return",
            "typeof",
            "case",
            "in",
            "of",
            "delete",
            "void",
            "throw",
            "new",
            "else",
            "do",
            "yield",
            "await",
            "instanceof",
        ];
        let code = self.out.trim_end();
        let in_name = |c: char| is_name(c) && c != '-';
        if code.ends_with(in_name) {
            let (before, word) = code.split_at(code.trim_end_matches(in_name).len());
            // `a.in` is a property.
            return before.ends_with('.') || !BEFORE_A_VALUE.contains(&word);
        }
        // `1.` is a number, and `a++ / 2` divides.
        code.ends_with([')', ']', '"', '\'', '`', '.'])
            || code.ends_with("++")
            || code.ends_with("--")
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

fn regex_len(text: &str) -> usize {
    let mut in_class = false;
    let mut chars = text.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '[' => in_class = true,
            ']' => in_class = false,
            '/' if !in_class => return at + 1,
            '\n' => break,
            _ => {}
        }
    }
    panic!("a regular expression does not end: {}", start_of(text));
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
