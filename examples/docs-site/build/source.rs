//! Option types and builders, read from the Rust source of a crate.
//! `sources` is a list of file name and text.

use quote::ToTokens;
use syn::{Attribute, FnArg, ImplItem, Item, ReturnType, Signature, Visibility};

/// A public field, or a setter that takes `self` and returns `Self`.
#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub ty: String,
    pub doc: String,
    pub setter: bool,
}

pub struct Function {
    pub name: String,
    pub doc: String,
    pub returns: String,
    pub file: String,
}

/// A type as a person writes it.
fn written(tokens: &impl ToTokens) -> String {
    let mut text = tokens.to_token_stream().to_string();
    for (from, to) in [
        (" :: ", "::"),
        (" < ", "<"),
        (" <", "<"),
        ("< ", "<"),
        (" >", ">"),
        (" , ", ", "),
        ("& ", "&"),
        ("( ", "("),
        (" )", ")"),
    ] {
        text = text.replace(from, to);
    }
    // `Fn (u8)` is `Fn(u8)`.
    let mut out = String::new();
    for c in text.chars() {
        if c == '(' && out.ends_with(' ') {
            let before = out.trim_end().chars().next_back();
            if before.is_some_and(|b| b.is_alphanumeric() || b == '_') {
                out.pop();
            }
        }
        out.push(c);
    }
    out
}

/// Whether an item is only for tests, or hidden from the docs.
fn skipped(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        let Ok(list) = attr.meta.require_list() else {
            return false;
        };
        let inside = list.tokens.to_string();
        (attr.path().is_ident("cfg") && inside == "test")
            || (attr.path().is_ident("doc") && inside == "hidden")
    })
}

/// All lines of the doc comment.
fn doc(attrs: &[Attribute]) -> String {
    let lines: Vec<String> = attrs
        .iter()
        .filter(|attr| attr.path().is_ident("doc"))
        .filter_map(|attr| match &attr.meta.require_name_value().ok()?.value {
            syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(text),
                ..
            }) => Some(text.value().trim().to_owned()),
            _ => None,
        })
        .collect();
    lines.join("\n")
}

fn items(sources: &[(String, String)]) -> Vec<(String, Item)> {
    sources
        .iter()
        .flat_map(|(file, text)| {
            let parsed = syn::parse_file(text).unwrap_or_else(|error| panic!("{file}: {error}"));
            parsed
                .items
                .into_iter()
                .filter(|item| !match item {
                    Item::Struct(item) => skipped(&item.attrs),
                    Item::Impl(item) => skipped(&item.attrs),
                    Item::Fn(item) => skipped(&item.attrs),
                    _ => false,
                })
                .map(move |item| (file.clone(), item))
        })
        .collect()
}

fn is_public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

/// The name of a type without path, reference or arguments.
fn base_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(path) => Some(path.path.segments.last()?.ident.to_string()),
        syn::Type::Reference(inner) => base_name(&inner.elem),
        _ => None,
    }
}

/// A method of `owner` that takes `self` and returns the type again.
fn setter(owner: &str, signature: &Signature, attrs: &[Attribute]) -> Option<Field> {
    let ReturnType::Type(_, returns) = &signature.output else {
        return None;
    };
    let mut inputs = signature.inputs.iter();
    let by_value = matches!(inputs.next(), Some(FnArg::Receiver(r)) if r.reference.is_none());
    let own = matches!(&**returns, syn::Type::Path(_))
        && base_name(returns).is_some_and(|name| name == "Self" || name == owner);
    if !by_value || !own {
        return None;
    }
    let types: Vec<String> = inputs
        .filter_map(|input| match input {
            FnArg::Typed(arg) => Some(written(&arg.ty)),
            FnArg::Receiver(_) => None,
        })
        .collect();
    let ty = types.join(", ");
    Some(Field {
        name: signature.ident.to_string(),
        ty,
        doc: doc(attrs),
        setter: true,
    })
}

/// Fields of the types, then the setters that set no field of the same name.
pub fn options(
    story: &str,
    types: &[&str],
    sources: &[(String, String)],
) -> Result<Vec<Field>, String> {
    let items = items(sources);
    let mut fields: Vec<Field> = Vec::new();
    let mut setters: Vec<Field> = Vec::new();
    for name in types {
        let found = items.iter().find_map(|(_, item)| match item {
            Item::Struct(item) if item.ident == name && is_public(&item.vis) => Some(item),
            _ => None,
        });
        let Some(found) = found else {
            return Err(format!("story `{story}`: the source has no type `{name}`"));
        };
        for field in found
            .fields
            .iter()
            .filter(|f| is_public(&f.vis) && !skipped(&f.attrs))
        {
            fields.push(Field {
                name: field.ident.as_ref().expect("a named field").to_string(),
                ty: written(&field.ty),
                doc: doc(&field.attrs),
                setter: false,
            });
        }
        for (_, item) in &items {
            let Item::Impl(block) = item else { continue };
            if block.trait_.is_some() || base_name(&block.self_ty).as_deref() != Some(*name) {
                continue;
            }
            for item in &block.items {
                if let ImplItem::Fn(method) = item {
                    if is_public(&method.vis) && !skipped(&method.attrs) {
                        setters.extend(setter(name, &method.sig, &method.attrs));
                    }
                }
            }
        }
    }
    for setter in setters {
        if !fields.iter().any(|field| field.name == setter.name) {
            fields.push(setter);
        }
    }
    Ok(fields)
}

/// `pub name:` lines of a struct, read as text.
pub fn public_field_names(name: &str, sources: &[(String, String)]) -> Vec<String> {
    let mut names = Vec::new();
    for (_, text) in sources {
        let mut inside = false;
        // The next item is only for tests, or hidden.
        let mut skip = false;
        for line in text.lines() {
            let attribute = line.trim();
            if attribute == "#[cfg(test)]" || attribute == "#[doc(hidden)]" {
                skip = true;
                continue;
            }
            if attribute.starts_with("#[") || attribute.starts_with("//") {
                continue;
            }
            let skipped = std::mem::take(&mut skip);
            if let Some(rest) = line.strip_prefix("pub struct ") {
                let end = rest
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .unwrap_or(rest.len());
                inside = !skipped && &rest[..end] == name && !rest.ends_with(';');
            } else if line.starts_with('}') {
                inside = false;
            } else if inside && !skipped {
                let field = line.trim().strip_prefix("pub ");
                if let Some((field, _)) = field.and_then(|field| field.split_once(':')) {
                    names.push(field.to_owned());
                }
            }
        }
    }
    names
}

/// Public functions that take one of the types and return a view or a node.
pub fn builders(types: &[&str], sources: &[(String, String)]) -> Vec<Function> {
    let mut found = Vec::new();
    for (file, item) in items(sources) {
        let functions: Vec<(Vec<Attribute>, Visibility, Signature)> = match item {
            Item::Fn(item) => vec![(item.attrs, item.vis, item.sig)],
            Item::Impl(block) if block.trait_.is_none() => block
                .items
                .into_iter()
                .filter_map(|item| match item {
                    ImplItem::Fn(method) => Some((method.attrs, method.vis, method.sig)),
                    _ => None,
                })
                .collect(),
            _ => continue,
        };
        for (attrs, vis, signature) in functions {
            let takes = signature.inputs.iter().any(|input| match input {
                FnArg::Typed(arg) => {
                    base_name(&arg.ty).is_some_and(|name| types.contains(&name.as_str()))
                }
                FnArg::Receiver(_) => false,
            });
            let ReturnType::Type(_, returns) = &signature.output else {
                continue;
            };
            let returns = written(returns);
            if is_public(&vis)
                && !skipped(&attrs)
                && takes
                && (returns.contains("View<") || returns.contains("Node<"))
            {
                found.push(Function {
                    name: signature.ident.to_string(),
                    doc: doc(&attrs),
                    returns,
                    file: file.clone(),
                });
            }
        }
    }
    found
}
