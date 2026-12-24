//! The small copy of `surface-elements.js` (issue 616). The tool and the reason
//! are in `docs/decisions/0008-tool-for-the-small-script.md`.

use anyhow::{bail, Result};
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_mangler::{MangleOptions, MangleOptionsKeepNames, Mangler};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;

#[cfg(test)]
mod tests;

/// `surface-elements.min.js` must be smaller than this many bytes. Applications
/// count them in the size limits of their pages.
pub const SMALL_SCRIPT_LIMIT: usize = 115_000;

/// The module `js` without comments and spaces, and with short local names. The
/// code is not rewritten, and all other names stay.
pub fn small_js(js: &str) -> Result<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, js, SourceType::mjs()).parse();
    let checked = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .with_class_table(true)
        .build(&parsed.program);
    let errors: Vec<String> = parsed
        .diagnostics
        .iter()
        .chain(checked.diagnostics.iter())
        .map(ToString::to_string)
        .collect();
    if parsed.fatal_error || !errors.is_empty() {
        bail!("cannot read the script: {}", errors.join("; "));
    }

    let mut semantic = checked.semantic;
    if semantic.nodes().iter().any(|node| is_proto(node.kind())) {
        bail!("cannot make a script with `__proto__` small: the tool can change its meaning");
    }
    // The result holds short names for `#private` members. The printer does not
    // get them, so those names stay too.
    let _ = Mangler::new()
        .with_options(MangleOptions {
            keep_names: MangleOptionsKeepNames {
                function: false,
                class: true,
            },
            ..MangleOptions::default()
        })
        .build_with_semantic(&mut semantic, &parsed.program);
    let mut small = Codegen::new()
        .with_options(CodegenOptions::minify())
        .with_scoping(Some(semantic.into_scoping()))
        .build(&parsed.program)
        .code;
    small.push('\n');
    Ok(small)
}

/// True for the name `__proto__`, as a name or as the text of a key. oxc 0.152.0
/// writes `{ __proto__ }` with another key. The parsed values count, because the
/// name can be written with escapes.
fn is_proto(kind: AstKind<'_>) -> bool {
    let name = match kind {
        AstKind::IdentifierName(it) => it.name.as_str(),
        AstKind::IdentifierReference(it) => it.name.as_str(),
        AstKind::BindingIdentifier(it) => it.name.as_str(),
        AstKind::StringLiteral(it) => it.value.as_str(),
        AstKind::TemplateElement(it) => match &it.value.cooked {
            Some(text) => text.as_str(),
            None => return false,
        },
        _ => return false,
    };
    name == "__proto__"
}

/// Fails when a small script of `bytes` bytes is not below the limit.
pub fn check_size(bytes: usize) -> Result<()> {
    if bytes >= SMALL_SCRIPT_LIMIT {
        bail!(
            "surface-elements.min.js has {bytes} bytes; the limit is below {SMALL_SCRIPT_LIMIT}. \
             Make the script smaller, or raise `SMALL_SCRIPT_LIMIT` in xtask/src/small_js.rs. See \
             \"Size limit of the small script\" in docs/material-web/web-components.md"
        );
    }
    Ok(())
}
