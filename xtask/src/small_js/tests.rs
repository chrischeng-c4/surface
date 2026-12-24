use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::{ast::*, AstKind};
use oxc_ast_visit::Visit;
use oxc_parser::{ParseOptions, Parser};
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::SourceType;
use surface_material_html::{ELEMENTS_JS, ELEMENTS_MIN_JS};

use super::*;
use crate::workspace::Workspace;

fn small(js: &str) -> String {
    small_js(js).unwrap_or_else(|error| panic!("{js:?}: {error:#}"))
}

/// Reads `js` and gives its program and its scopes to `read`.
fn parsed<T>(js: &str, read: impl FnOnce(&Program<'_>, &Scoping) -> T) -> T {
    let allocator = Allocator::default();
    let options = ParseOptions {
        preserve_parens: false,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, js, SourceType::mjs())
        .with_options(options)
        .parse();
    assert!(parsed.diagnostics.is_empty(), "cannot read {js:?}");
    let scoping = SemanticBuilder::new()
        .build(&parsed.program)
        .semantic
        .into_scoping();
    read(&parsed.program, &scoping)
}

/// All that a script does, without its local names, as the tree of its nodes:
/// each node with its names, texts, numbers and operators, then the nodes inside
/// it, then `END`. A local name counts as the number of the variable that it
/// stands for, and a global name as itself. Two scripts with the same list differ
/// only in local names, spaces, comments, quotes, the form of a number or a text,
/// and parentheses that change nothing.
/// The names of exports and classes are variables too; their own tests compare
/// them.
fn shape(js: &str) -> Vec<String> {
    parsed(js, |program, scoping| {
        let mut shape = Shape {
            scoping,
            plain_text: false,
            list: Vec::new(),
        };
        shape.visit_program(program);
        shape.list
    })
}

/// The end of a node in the list of `shape`.
const END: &str = "end";

struct Shape<'s> {
    scoping: &'s Scoping,
    /// Inside a template literal without `${}`, which counts as a string.
    plain_text: bool,
    list: Vec<String>,
}

impl<'a> Visit<'a> for Shape<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let detail = match kind {
            AstKind::BindingIdentifier(it) => format!("variable {:?}", it.symbol_id()),
            AstKind::IdentifierReference(it) => {
                match self.scoping.get_reference(it.reference_id()).symbol_id() {
                    Some(symbol) => format!("variable {symbol:?}"),
                    None => format!("global {}", it.name),
                }
            }
            AstKind::IdentifierName(it) => it.name.to_string(),
            AstKind::PrivateIdentifier(it) => it.name.to_string(),
            AstKind::LabelIdentifier(it) => it.name.to_string(),
            AstKind::StringLiteral(it) => {
                let lone = it.lone_surrogates;
                self.list
                    .push(format!("text {:?} {lone}", it.value.as_str()));
                return;
            }
            AstKind::TemplateLiteral(it) if it.expressions.is_empty() => {
                self.plain_text = true;
                let text = it.quasis[0].value.cooked.as_ref().unwrap();
                let lone = it.quasis[0].lone_surrogates;
                self.list.push(format!("text {:?} {lone}", text.as_str()));
                return;
            }
            AstKind::TemplateElement(_) if self.plain_text => return,
            AstKind::TemplateElement(it) => {
                format!("{:?} {}", it.value.cooked, it.lone_surrogates)
            }
            AstKind::NumericLiteral(it) => it.value.to_string(),
            AstKind::BigIntLiteral(it) => it.value.to_string(),
            // A tag function also sees the text as it was written.
            AstKind::TaggedTemplateExpression(it) => {
                let raw: Vec<&str> = it
                    .quasi
                    .quasis
                    .iter()
                    .map(|q| q.value.raw.as_str())
                    .collect();
                format!("{raw:?}")
            }
            AstKind::YieldExpression(it) => it.delegate.to_string(),
            // A hole in a pattern is no node.
            AstKind::ArrayPattern(it) => {
                format!(
                    "{:?}",
                    it.elements.iter().map(Option::is_some).collect::<Vec<_>>()
                )
            }
            AstKind::ArrayAssignmentTarget(it) => {
                format!(
                    "{:?}",
                    it.elements.iter().map(Option::is_some).collect::<Vec<_>>()
                )
            }
            AstKind::AccessorProperty(it) => format!("{} {}", it.r#static, it.computed),
            AstKind::BooleanLiteral(it) => it.value.to_string(),
            AstKind::RegExpLiteral(it) => {
                format!("{} {:?}", it.regex.pattern.text, it.regex.flags)
            }
            AstKind::BinaryExpression(it) => format!("{:?}", it.operator),
            AstKind::LogicalExpression(it) => format!("{:?}", it.operator),
            AstKind::AssignmentExpression(it) => format!("{:?}", it.operator),
            AstKind::UnaryExpression(it) => format!("{:?}", it.operator),
            AstKind::UpdateExpression(it) => format!("{:?} {}", it.operator, it.prefix),
            AstKind::VariableDeclaration(it) => format!("{:?}", it.kind),
            AstKind::StaticMemberExpression(it) => it.optional.to_string(),
            AstKind::ComputedMemberExpression(it) => it.optional.to_string(),
            AstKind::CallExpression(it) => it.optional.to_string(),
            AstKind::Function(it) => format!("{:?} {} {}", it.r#type, it.r#async, it.generator),
            AstKind::ArrowFunctionExpression(it) => it.r#async.to_string(),
            AstKind::MethodDefinition(it) => {
                format!("{:?} {} {}", it.kind, it.r#static, it.computed)
            }
            AstKind::PropertyDefinition(it) => format!("{} {}", it.r#static, it.computed),
            AstKind::ObjectProperty(it) => {
                format!("{:?} {} {}", it.kind, it.method, it.computed)
            }
            AstKind::ForOfStatement(it) => it.r#await.to_string(),
            // All three places can hold an expression.
            AstKind::ForStatement(it) => format!(
                "{} {} {}",
                it.init.is_some(),
                it.test.is_some(),
                it.update.is_some()
            ),
            AstKind::PrivateFieldExpression(it) => it.optional.to_string(),
            _ => String::new(),
        };
        self.list.push(format!("{:?} {detail}", kind.ty()));
    }

    /// `({ a } = b)` and, with a short local name, `({ a: c } = b)` do the same.
    /// The tree has two kinds of nodes for them, so the short form counts as the
    /// long one. The key and the variable still count.
    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.list
            .push("AssignmentTargetPropertyProperty ".to_owned());
        self.list
            .push(format!("IdentifierName {}", it.binding.name));
        self.list.push(END.to_owned());
        if it.init.is_some() {
            self.list.push("AssignmentTargetWithDefault ".to_owned());
        }
        self.visit_identifier_reference(&it.binding);
        if let Some(init) = &it.init {
            self.visit_expression(init);
            self.list.push(END.to_owned());
        }
        self.list.push(END.to_owned());
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        match kind {
            // Not in the list, as in `enter_node`.
            AstKind::TemplateElement(_) if self.plain_text => return,
            AstKind::TemplateLiteral(_) => self.plain_text = false,
            _ => {}
        }
        self.list.push(END.to_owned());
    }
}

/// Fails with the first place where the two scripts do not do the same.
fn assert_same_code(from: &str, to: &str) {
    let (a, b) = (shape(from), shape(to));
    let at = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let near = |list: &[String]| list[at.saturating_sub(3)..list.len().min(at + 3)].to_vec();
    assert!(
        at == a.len() && at == b.len(),
        "not the same code at {at}:\n{:#?}\n{:#?}",
        near(&a),
        near(&b)
    );
}

fn exports(js: &str) -> BTreeSet<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, js, SourceType::mjs()).parse();
    let module = parsed.module_record;
    assert!(module.star_export_entries.is_empty());
    module
        .exported_bindings
        .keys()
        .map(|name| name.to_string())
        .collect()
}

/// The names of the classes of `js`, in order.
fn classes(js: &str) -> Vec<String> {
    struct Classes(Vec<String>);
    impl<'a> Visit<'a> for Classes {
        fn enter_node(&mut self, kind: AstKind<'a>) {
            if let AstKind::Class(it) = kind {
                self.0.extend(it.name().map(|name| name.to_string()));
            }
        }
    }
    parsed(js, |program, _| {
        let mut classes = Classes(Vec::new());
        classes.visit_program(program);
        classes.0
    })
}

#[test]
fn the_small_script_matches_the_full_script() {
    // `assert_eq!` would print both files.
    assert!(
        ELEMENTS_MIN_JS == small(ELEMENTS_JS),
        "surface-elements.min.js is stale; run `cargo xtask material-css`"
    );
}

#[test]
fn the_command_finds_no_old_file() {
    let ws = Workspace::locate().unwrap();
    crate::material_css::run(&ws, vec!["--check".to_owned()]).unwrap();
}

#[test]
fn the_small_script_has_the_same_exports() {
    let full = exports(ELEMENTS_JS);
    assert!(full.len() > 20, "{full:?}");
    assert!(full.contains("defineSurfaceElements"));
    assert_eq!(exports(ELEMENTS_MIN_JS), full);
}

/// `constructor.name` shows the name of a class.
#[test]
fn the_small_script_has_the_same_class_names() {
    let full = classes(ELEMENTS_JS);
    assert!(full.len() > 20, "{full:?}");
    assert_eq!(classes(ELEMENTS_MIN_JS), full);
}

/// So all names of properties, elements, attributes, classes and events stay, and
/// there is no newer syntax, no `eval` and no `Function`.
#[test]
fn the_small_script_differs_in_local_names_only() {
    assert!(shape(ELEMENTS_JS).len() > 10_000);
    assert_same_code(ELEMENTS_JS, ELEMENTS_MIN_JS);
}

#[test]
fn the_small_script_is_smaller_than_in_v0_20_0() {
    assert!(
        ELEMENTS_MIN_JS.len() < 139_216,
        "{} bytes",
        ELEMENTS_MIN_JS.len()
    );
}

#[test]
fn the_small_script_holds_no_comment_and_no_path_of_the_build_machine() {
    let ws = Workspace::locate().unwrap();
    let root = ws.root.display().to_string();
    for path in ["/Users/", "/home/", "/private/", "/tmp/", "file:", &root] {
        assert!(!ELEMENTS_MIN_JS.contains(path), "{path}");
    }
    for mark in ["sourceMappingURL", "@type", "@param"] {
        assert!(!ELEMENTS_MIN_JS.contains(mark), "{mark}");
    }
}

#[test]
fn the_small_script_stays_below_the_limit() {
    check_size(ELEMENTS_MIN_JS.len()).unwrap();
}

#[test]
fn a_script_at_the_limit_fails_with_the_size_and_the_limit() {
    assert!(check_size(SMALL_SCRIPT_LIMIT - 1).is_ok());
    for bytes in [SMALL_SCRIPT_LIMIT, 171_882] {
        let error = check_size(bytes).unwrap_err().to_string();
        assert!(error.contains(&bytes.to_string()), "{error}");
        assert!(error.contains(&SMALL_SCRIPT_LIMIT.to_string()), "{error}");
        assert!(error.contains("SMALL_SCRIPT_LIMIT"), "{error}");
        assert!(error.contains("web-components.md"), "{error}");
    }
}

#[test]
fn the_docs_name_the_limit() {
    let ws = Workspace::locate().unwrap();
    let page = ws.root.join("docs/material-web/web-components.md");
    let text = std::fs::read_to_string(page).unwrap();
    let limit = format!(
        "stays below {},{:03} bytes",
        SMALL_SCRIPT_LIMIT / 1000,
        SMALL_SCRIPT_LIMIT % 1000
    );
    assert!(text.contains(&limit), "{limit}");
}

#[test]
fn local_names_get_short_and_other_names_stay() {
    let js = "
        // A comment.
        const localValue = 1;
        export const EXPORTED = localValue;
        class LocalClass { static parts = []; _hidden = localValue; }
        export class Host extends LocalClass {
          #secret = 2;
          someMethod(parameterName) {
            const { signalName } = parameterName;
            this._hidden = signalName;
            return { signalName, other: this.#secret, 'data-key': document.title };
          }
        }
        function localFunction(anotherName) {
          anotherName.dispatchEvent(new Event('some-event'));
        }
        localFunction(window);
    ";
    let small = small(js);
    for gone in [
        "comment",
        "localValue",
        "parameterName",
        "localFunction",
        "anotherName",
    ] {
        assert!(!small.contains(gone), "{gone}: {small}");
    }
    for kept in [
        "EXPORTED",
        "LocalClass",
        "Host",
        "parts",
        "_hidden",
        "#secret",
        "someMethod",
        "signalName",
        "data-key",
        "document.title",
        "dispatchEvent",
        "some-event",
    ] {
        assert!(small.contains(kept), "{kept}: {small}");
    }
    assert_eq!(small.trim_end().lines().count(), 1, "{small}");
    assert_same_code(js, &small);
}

/// A local name must not hide a global one that the code uses.
#[test]
fn a_short_name_does_not_hide_a_global_name() {
    let js = "export function f(first, second) { return e(first) + t.x + (() => second + n)(); }";
    let small = small(js);
    assert!(!small.contains("first"), "{small}");
    assert_same_code(js, &small);
}

/// The cases of the scanner of issue 569, and those that it could not read.
#[test]
fn what_only_looks_like_a_comment_stays() {
    for js in [
        "a(\"http://x\"); // y",
        "a('/* \\' // */');",
        "a(`\n    x // y /* z */\n\n  `);",
        "a(`${ b /* x */ }  //`);",
        "a(`${{ c: `}  ${d}`, e: \"}\" }.c}  //`);",
        "a(`\\`  \\${ //`);",
        "a.replace(/[/*]\"/g, b); // x",
        "const c = /\\/\\/ '/; a(c);",
        "a = b / c; // '",
        "a = (b) / 2 / c; // '",
        "a = b[0] / 2; // '",
        "let q = i++ / 2;\nlet t = `a/b\n    // c\n    d`; a(q, t);",
        "a = o.in / 2; // '",
        "a = 1. / 2; // '",
        "if (a) /'/.test(b);\nlet t = '  // x'; a(t);",
        "a = {} / 2;\nb = 3;",
        "function f(a) { return /'/.test(a); // x\n }",
        "x => /`/.test(x) // y",
        "a = i-- / 2; // '",
        "a = b + /'/.source; // x",
    ] {
        assert_same_code(js, &small(js));
    }
}

#[test]
fn a_line_end_that_ends_a_statement_counts() {
    for js in [
        "a() /* x\n */ b()",
        "function f() { return // x\n  b }\nf()",
        "let a = 1\n  let b = 2\n  c(a, b)",
        "a\n++b",
    ] {
        assert_same_code(js, &small(js));
    }
}

#[test]
fn text_that_is_no_script_stops_it() {
    for js in [
        "a = \"b\nc\";",
        "a = `b",
        "a /* b",
        "class {",
        "let a; let a;",
    ] {
        let result = std::panic::catch_unwind(|| small_js(js));
        assert!(matches!(result, Ok(Err(_))), "{js:?}");
    }
}

/// oxc 0.152.0 writes the short form `{ __proto__ }` with another key.
#[test]
fn a_name_that_the_tool_gets_wrong_stops_it() {
    let missed: Vec<&str> = [
        "export function f({ __proto__ }) { return { __proto__ }; }",
        // The same name in an escaped spelling.
        "export function f(\\u005F_proto__) { return Object.keys({ \\u005F_proto__ }); }",
        "export const a = { [\"\\x5F_proto__\"]: 1 };",
        "export const a = { [`\\x5F_proto__`]: 1 };",
    ]
    .into_iter()
    .filter(|js| !matches!(small_js(js), Err(error) if error.to_string().contains("__proto__")))
    .collect();
    assert!(missed.is_empty(), "made small: {missed:#?}");
}

/// The tool gets only the name wrong, so other text with it stays.
#[test]
fn a_comment_with_that_name_does_not_stop_it() {
    assert_eq!(small("a(); // __proto__").trim_end(), "a();");
}

#[test]
fn a_small_script_is_the_same_each_time() {
    let once = small(ELEMENTS_JS);
    assert!(once == small(ELEMENTS_JS));
    assert!(once.ends_with('\n') && !once.ends_with("\n\n"));
}

#[test]
fn a_small_script_stays_the_same_when_it_is_made_small_again() {
    // `assert_eq!` would print both files.
    let once = small(ELEMENTS_JS);
    assert!(small(&once) == once);
}

/// The comparison itself must see a real difference.
#[test]
fn the_comparison_finds_other_code() {
    let same = |a: &str, b: &str| shape(a) == shape(b);
    assert!(same("let a = 1; b(a);", "let x=1;b(x)"));
    assert!(same("b('x');", "b(`x`)"));
    assert!(same("b({ a });", "b({a:a})"));
    // A short local name gives the short form of a property its long form.
    assert!(same("let a; ({ a } = b);", "let x; ({ a: x } = b);"));
    assert!(same(
        "let a; ({ a = 1 } = b);",
        "let x; ({ a: x = 1 } = b);"
    ));
    let missed: Vec<(&str, &str)> = [
        ("let a = 1, b = 2; c(a, b);", "let a = 1, b = 2; c(b, a);"),
        ("b(a);", "b(c);"),
        ("a.b;", "a.c;"),
        ("a.b;", "a?.b;"),
        ("b('x');", "b('y');"),
        ("let a; ({ a } = b);", "let a; ({ c: a } = b);"),
        ("let a; ({ a = 1 } = b);", "let a; ({ a = 2 } = b);"),
        ("let a; ({ a = 1 } = b);", "let a; ({ a } = b);"),
        ("a = b - 1;", "a = b + 1;"),
        ("a ||= 1;", "a ??= 1;"),
        ("let a = 1; b(a);", "const a = 1; b(a);"),
        ("a = 1;", "a = 2;"),
        ("a(/x/g);", "a(/x/i);"),
        ("a++;", "++a;"),
        ("a(); b();", "a(), b();"),
        ("class A { b() {} }", "class A { static b() {} }"),
        ("a(`x${b}`);", "a(`y${b}`);"),
        ("a(() => b);", "a(() => { b });"),
        ("a(() => b);", "a(async () => b);"),
        // What is inside what.
        ("if (x) { a(); b(); }", "if (x) { a(); } b();"),
        ("function f() { g(); h(); }", "function f() { g(); } h();"),
        ("a(b(c));", "a(b(), c);"),
        ("x = [[a], b];", "x = [[a, b]];"),
        ("x = { p: { q: 1, r: 2 } };", "x = { p: { q: 1 }, r: 2 };"),
        // Which place of a node is filled.
        ("for (; a; ) b();", "for (a; ; ) b();"),
        (
            "class A { #b; c() { a?.d?.#b; } }",
            "class A { #b; c() { a?.d.#b; } }",
        ),
        ("function* a() { yield b; }", "function* a() { yield* b; }"),
        ("a(1n);", "a(2n);"),
        ("let [, a] = b; c(a);", "let [a] = b; c(a);"),
        ("[, a] = b;", "[a] = b;"),
        ("a`\\x41`;", "a`A`;"),
        ("a`\\x41${b}`;", "a`A${b}`;"),
        ("class A { accessor b }", "class A { static accessor b }"),
        ("a('\\uD800');", "a('\\uFFFDd800');"),
    ]
    .into_iter()
    .filter(|(a, b)| same(a, b))
    .collect();
    assert!(missed.is_empty(), "counted as the same code: {missed:#?}");
}
