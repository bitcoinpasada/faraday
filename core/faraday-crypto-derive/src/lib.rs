//! The derive of Faraday's secret types, `Wipe` (`docs/KEYS.md` §4): the one way a type that holds
//! a secret wipes it.
//!
//! `#[derive(Wipe)]` writes, from the item's fields:
//!
//! - `Zeroize`, which wipes every field (each must be `Zeroize`, so a field that cannot be wiped
//!   does not compile);
//! - `Drop`, which calls it, and the `ZeroizeOnDrop` marker;
//! - a `Debug` that prints the type's name and nothing it holds, or with `#[wipe(no_debug)]` no
//!   `Debug` at all (`Secret<T>`, so a type that holds one cannot derive `Debug` either);
//! - with `#[wipe(duplicate)]` on the item, `duplicate`, a second copy that wipes as the first
//!   does, as the `Duplicate` trait and as a method of the type (a secret type derives no `Clone`).
//!
//! The derive reads the item's name, generics and where clause from the token stream (the
//! workspace takes no outside dependency, so there is no `syn`), as `faraday-kernel-derive` does.
//! The code it writes names `::faraday_crypto`, which re-exports it, and `::core`, so it works in
//! a `no_std` crate.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

use proc_macro::{Delimiter, Spacing, TokenStream, TokenTree};

/// What a struct or a variant holds: the names of its fields (a tuple's are its positions).
enum Shape {
    Unit,
    Tuple(usize),
    Named(Vec<String>),
}

enum Body {
    Struct(Shape),
    Enum(Vec<(String, Shape)>),
}

/// What the derive needs of the item: its name, its generics as written (bounds kept, defaults
/// dropped), the generics' arguments, its where clause, its body and its `#[wipe(..)]` marks.
struct Item {
    name: String,
    decl: String,
    args: String,
    wher: String,
    body: Body,
    marks: Vec<String>,
}

/// The text of an attribute group's inside, such as `wipe(duplicate)`, without spaces.
fn attr_text(g: &proc_macro::Group) -> String {
    g.stream()
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The marks of `#[wipe(a, b)]` attributes: `a` and `b`.
fn wipe_marks(attrs: &[String]) -> Vec<String> {
    attrs
        .iter()
        .filter_map(|a| a.strip_prefix("wipe(").and_then(|r| r.strip_suffix(')')))
        .flat_map(|r| r.split(','))
        .filter(|m| !m.is_empty())
        .map(String::from)
        .collect()
}

/// One comma-separated piece of a body (a field or a variant): its first name and, for a variant,
/// the group that holds its fields.
struct Piece {
    name: Option<String>,
    group: Option<(Delimiter, TokenStream)>,
}

/// Splits a body at its top-level commas (angle brackets count as a level) and reads each piece,
/// skipping attributes and a `pub` or `pub(..)`.
fn pieces(body: TokenStream) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut cur = Piece {
        name: None,
        group: None,
    };
    let mut seen = false;
    let mut depth = 0i32;
    let mut after_dash = false;
    let mut it = body.into_iter().peekable();
    while let Some(t) = it.next() {
        match &t {
            TokenTree::Punct(p) if p.as_char() == '#' && cur.name.is_none() => {
                if matches!(it.peek(), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Bracket)
                {
                    it.next();
                }
                seen = true;
            }
            TokenTree::Punct(p) => {
                match p.as_char() {
                    '<' => depth += 1,
                    '>' if !after_dash => depth -= 1,
                    ',' if depth == 0 => {
                        out.push(core::mem::replace(
                            &mut cur,
                            Piece {
                                name: None,
                                group: None,
                            },
                        ));
                        seen = false;
                        after_dash = false;
                        continue;
                    }
                    _ => {}
                }
                after_dash = p.as_char() == '-';
                seen = true;
                continue;
            }
            TokenTree::Ident(i) => {
                let s = i.to_string();
                if cur.name.is_none() && s != "pub" {
                    cur.name = Some(s);
                }
                seen = true;
            }
            TokenTree::Group(g) => {
                if cur.name.is_some() && cur.group.is_none() {
                    cur.group = Some((g.delimiter(), g.stream()));
                }
                seen = true;
            }
            TokenTree::Literal(_) => seen = true,
        }
        after_dash = false;
    }
    if seen {
        out.push(cur);
    }
    out
}

fn shape_of(group: Option<(Delimiter, TokenStream)>) -> Shape {
    match group {
        Some((Delimiter::Parenthesis, s)) => Shape::Tuple(pieces(s).len()),
        Some((Delimiter::Brace, s)) => {
            Shape::Named(pieces(s).into_iter().filter_map(|p| p.name).collect())
        }
        _ => Shape::Unit,
    }
}

/// The generics after the item's name: the declaration with bounds (defaults dropped) and the
/// arguments, from the tokens after the opening `<`.
fn generics(it: &mut impl Iterator<Item = TokenTree>) -> (String, Vec<String>) {
    let mut decl = String::new();
    let mut args: Vec<String> = Vec::new();
    let mut depth = 1;
    let mut at_start = true;
    let mut in_default = false;
    let mut arg = String::new();
    for t in it {
        if let TokenTree::Punct(p) = &t {
            match p.as_char() {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                ',' if depth == 1 => {
                    decl.push_str(", ");
                    args.push(core::mem::take(&mut arg));
                    at_start = true;
                    in_default = false;
                    continue;
                }
                '=' if depth == 1 => in_default = true,
                _ => {}
            }
        }
        if in_default {
            continue;
        }
        if at_start {
            match &t {
                TokenTree::Punct(p) if p.as_char() == '\'' => arg.push('\''),
                TokenTree::Ident(i) if i.to_string() != "const" => {
                    arg.push_str(&i.to_string());
                    at_start = false;
                }
                _ => {}
            }
        }
        decl.push_str(&t.to_string());
        // A joint punctuation (a lifetime's tick, a path's `::`) keeps its next token.
        if !matches!(&t, TokenTree::Punct(p) if p.spacing() == Spacing::Joint) {
            decl.push(' ');
        }
    }
    if !arg.is_empty() {
        args.push(arg);
    }
    (decl, args)
}

fn parse(input: TokenStream) -> Item {
    let mut it = input.into_iter().peekable();
    let mut name = String::new();
    let mut is_enum = false;
    let mut attrs = Vec::new();
    while let Some(t) = it.next() {
        match &t {
            TokenTree::Punct(p) if p.as_char() == '#' => {
                if let Some(TokenTree::Group(g)) = it.peek() {
                    if g.delimiter() == Delimiter::Bracket {
                        attrs.push(attr_text(g));
                    }
                    it.next();
                }
            }
            TokenTree::Ident(i) if i.to_string() == "struct" || i.to_string() == "enum" => {
                is_enum = i.to_string() == "enum";
                if let Some(TokenTree::Ident(n)) = it.next() {
                    name = n.to_string();
                }
                break;
            }
            _ => {}
        }
    }
    let (decl, args) = if matches!(it.peek(), Some(TokenTree::Punct(p)) if p.as_char() == '<') {
        it.next();
        generics(&mut it)
    } else {
        (String::new(), Vec::new())
    };
    let mut wher = String::new();
    let mut in_where = false;
    let mut body = Body::Struct(Shape::Unit);
    for t in it {
        match &t {
            TokenTree::Ident(i) if i.to_string() == "where" => {
                in_where = true;
                continue;
            }
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                body = if is_enum {
                    Body::Enum(
                        pieces(g.stream())
                            .into_iter()
                            .filter_map(|p| Some((p.name?, shape_of(p.group))))
                            .collect(),
                    )
                } else {
                    Body::Struct(shape_of(Some((Delimiter::Brace, g.stream()))))
                };
                break;
            }
            TokenTree::Group(g)
                if g.delimiter() == Delimiter::Parenthesis && !is_enum && !in_where =>
            {
                body = Body::Struct(shape_of(Some((Delimiter::Parenthesis, g.stream()))));
                continue;
            }
            TokenTree::Punct(p) if p.as_char() == ';' => break,
            _ => {}
        }
        if in_where {
            wher.push_str(&t.to_string());
            wher.push(' ');
        }
    }
    Item {
        name,
        decl,
        args: args.join(", "),
        wher: wher.trim().trim_end_matches(',').to_string(),
        body,
        marks: wipe_marks(&attrs),
    }
}

impl Item {
    /// `impl<..> Trait for Name<..> where ..` (or `impl<..> Name<..> where ..` with no trait) up to
    /// the body. The bounds are the item's own, as a `Drop` impl must repeat them.
    fn header(&self, trait_path: &str) -> String {
        let decl = if self.decl.is_empty() {
            String::new()
        } else {
            format!("<{}>", self.decl)
        };
        let args = if self.args.is_empty() {
            String::new()
        } else {
            format!("<{}>", self.args)
        };
        let wher = if self.wher.is_empty() {
            String::new()
        } else {
            format!("where {}", self.wher)
        };
        let of = if trait_path.is_empty() {
            String::new()
        } else {
            format!("{trait_path} for ")
        };
        format!(
            "#[automatically_derived] impl{decl} {of}{}{args} {wher}",
            self.name
        )
    }
}

/// The pattern that matches a shape at `path` and binds each field to `f0`, `f1`, ..
fn pattern(path: &str, shape: &Shape) -> String {
    match shape {
        Shape::Unit => path.to_string(),
        Shape::Tuple(n) => {
            let b: Vec<String> = (0..*n).map(|k| format!("f{k}")).collect();
            format!("{path}({})", b.join(", "))
        }
        Shape::Named(fs) => {
            let b: Vec<String> = fs
                .iter()
                .enumerate()
                .map(|(k, f)| format!("{f}: f{k}"))
                .collect();
            format!("{path} {{ {} }}", b.join(", "))
        }
    }
}

/// The bindings of a shape's fields.
fn bindings(shape: &Shape) -> Vec<String> {
    let n = match shape {
        Shape::Unit => 0,
        Shape::Tuple(n) => *n,
        Shape::Named(fs) => fs.len(),
    };
    (0..n).map(|k| format!("f{k}")).collect()
}

/// The same shape built at `path` from each binding passed through `wrap`.
fn rebuild(path: &str, shape: &Shape, wrap: &dyn Fn(&str) -> String) -> String {
    match shape {
        Shape::Unit => path.to_string(),
        Shape::Tuple(n) => {
            let b: Vec<String> = (0..*n).map(|k| wrap(&format!("f{k}"))).collect();
            format!("{path}({})", b.join(", "))
        }
        Shape::Named(fs) => {
            let b: Vec<String> = fs
                .iter()
                .enumerate()
                .map(|(k, f)| format!("{f}: {}", wrap(&format!("f{k}"))))
                .collect();
            format!("{path} {{ {} }}", b.join(", "))
        }
    }
}

/// A `match self` over every shape of the item, one arm each, from `arm(path, shape)`.
fn match_self(item: &Item, arm: &dyn Fn(&str, &Shape) -> String) -> String {
    match &item.body {
        Body::Struct(shape) => {
            format!(
                "match self {{ {} => {{ {} }} }}",
                pattern("Self", shape),
                arm("Self", shape)
            )
        }
        Body::Enum(vs) if vs.is_empty() => String::from("match *self {}"),
        Body::Enum(vs) => {
            let arms: Vec<String> = vs
                .iter()
                .map(|(name, shape)| {
                    let path = format!("Self::{name}");
                    format!("{} => {{ {} }}", pattern(&path, shape), arm(&path, shape))
                })
                .collect();
            format!("match self {{ {} }}", arms.join(", "))
        }
    }
}

/// `#[derive(Wipe)]`: wipes every field on drop, prints the name alone (none with
/// `#[wipe(no_debug)]`), and with `#[wipe(duplicate)]` declares `duplicate` (`docs/KEYS.md` §4).
#[proc_macro_derive(Wipe, attributes(wipe))]
pub fn wipe(input: TokenStream) -> TokenStream {
    let item = parse(input);
    let mut duplicate = false;
    let mut debug = true;
    for m in &item.marks {
        if m == "duplicate" {
            duplicate = true;
        } else if m == "no_debug" {
            debug = false;
        } else {
            return format!(
                "compile_error!(\"{}: `wipe({m})` is not a mark; the marks are `wipe(duplicate)` and `wipe(no_debug)`\");",
                item.name
            )
            .parse()
            .unwrap_or_default();
        }
    }
    let name = &item.name;
    let wipe_fields = match_self(&item, &|_, shape| {
        bindings(shape)
            .iter()
            .map(|b| format!("::faraday_crypto::Zeroize::zeroize({b});"))
            .collect()
    });
    let mut out = format!(
        "{} {{ fn zeroize(&mut self) {{ {wipe_fields} }} }}\
         {} {{ fn drop(&mut self) {{ ::faraday_crypto::Zeroize::zeroize(self); }} }}\
         {} {{}}",
        item.header("::faraday_crypto::Zeroize"),
        item.header("::core::ops::Drop"),
        item.header("::faraday_crypto::ZeroizeOnDrop"),
    );
    // `wipe(no_debug)` keeps a type with no `Debug` at all, so a type that holds it cannot derive
    // one either: the compiler refuses it (`Secret<T>`, `docs/KEYS.md` §4).
    if debug {
        out.push_str(&format!(
            "{} {{ fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {{ f.write_str(\"{name}\") }} }}",
            item.header("::core::fmt::Debug"),
        ));
    }
    if duplicate {
        let copy = match_self(&item, &|path, shape| {
            rebuild(path, shape, &|b| {
                format!("::faraday_crypto::Duplicate::duplicate({b})")
            })
        });
        out.push_str(&format!(
            "{} {{ fn duplicate(&self) -> Self {{ {copy} }} }}\
             {} {{ #[doc = \"A second copy, wiped on drop as the first is.\"] #[must_use] pub fn duplicate(&self) -> Self {{ <Self as ::faraday_crypto::Duplicate>::duplicate(self) }} }}",
            item.header("::faraday_crypto::Duplicate"),
            item.header(""),
        ));
    }
    // Code that does not parse would leave the type with no `Drop`: refuse it instead.
    out.parse().unwrap_or_else(|_| {
        "compile_error!(\"Wipe: the derive could not write its impls for this item\");"
            .parse()
            .unwrap_or_default()
    })
}
