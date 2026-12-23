//! The application kernel's derive crate: `Message`, `Public`, `AtLock` and `CarryValue` (03 §1, §2.3,
//! §3; 05 §7.3).
//!
//! The derives read the item's name, generics and where clause from the token stream (the
//! workspace takes no outside dependency, so there is no `syn`) and write impls from the fields
//! and variants they read. `Public` writes `Clone` and `Debug` as well, since `Public` needs both
//! and the sketches derive it beside `Copy` alone (03 §3.3). `Message` writes a `Debug` that
//! names the variant and leaves its fields out, since a message's fields are not yet held to
//! `Public` (the check of 03 §3.1 is not built).

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

use proc_macro::{Delimiter, TokenStream, TokenTree};

/// What a derive needs of the item it is on: its name, its generics as written (bounds kept,
/// defaults dropped), the generics' arguments and its where clause.
/// One field of a struct or a variant: its name (none in a tuple) and its `#[lock(..)]` mark.
struct Field {
    name: Option<String>,
    lock: Option<String>,
    /// Its `#[carry(..)]` mark.
    carry: Option<String>,
    /// The field's type as written.
    ty: String,
}

/// What a struct or a variant holds.
enum Shape {
    Unit,
    Tuple(Vec<Field>),
    Named(Vec<Field>),
}

struct Variant {
    name: String,
    withheld: bool,
    /// A `carry` mark on the variant itself, which says nothing the derive knows.
    carry: Option<String>,
    shape: Shape,
}

enum Body {
    Struct(Shape),
    Enum(Vec<Variant>),
}

/// What a derive needs of the item it is on: its name, its generics as written (bounds kept,
/// defaults dropped), the generics' arguments, its where clause and its body.
struct Item {
    name: String,
    decl: String,
    args: String,
    wher: String,
    body: Body,
    /// The item's own `#[carry(..)]` mark.
    carry: Option<String>,
}

/// The impls a derive wrote. A derive whose text is no Rust, or whose item it could not read, fails
/// the build at the item and never writes nothing (05 R28).
fn written(derive: &str, item: &Item, code: &str) -> TokenStream {
    let failed = |why: &str| {
        format!(
            "compile_error!(\"{derive} on `{}`: {why} (05 R28)\");",
            item.name
        )
        .parse()
        .unwrap_or_default()
    };
    if item.name.is_empty() {
        return failed("the derive reads structs and enums alone");
    }
    match code.parse::<TokenStream>() {
        Ok(out) if !out.is_empty() => out,
        _ => failed("the derive could not write its impl"),
    }
}

/// The text of an attribute group's inside, such as `lock(kept)`, without spaces.
fn attr_text(g: &proc_macro::Group) -> String {
    g.stream()
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The attributes and the first name found in one comma-separated piece (a field or a variant).
struct Piece {
    attrs: Vec<String>,
    name: Option<String>,
    group: Option<(Delimiter, TokenStream)>,
    /// Every token of the piece after its attributes, for a field's type.
    toks: Vec<TokenTree>,
}

/// Splits a body at its top-level commas (angle brackets count as a level) and reads each piece.
fn pieces(body: TokenStream) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut cur = Piece {
        attrs: Vec::new(),
        name: None,
        group: None,
        toks: Vec::new(),
    };
    let mut seen = false;
    let mut depth = 0i32;
    let mut after_dash = false;
    let mut it = body.into_iter().peekable();
    while let Some(t) = it.next() {
        let apart = matches!(&t, TokenTree::Punct(p)
            if (p.as_char() == '#' && cur.name.is_none()) || (p.as_char() == ',' && depth == 0));
        if !apart {
            cur.toks.push(t.clone());
        }
        match &t {
            TokenTree::Punct(p) if p.as_char() == '#' && cur.name.is_none() => {
                if let Some(TokenTree::Group(g)) = it.peek() {
                    if g.delimiter() == Delimiter::Bracket {
                        cur.attrs.push(attr_text(g));
                    }
                    it.next();
                }
                seen = true;
                continue;
            }
            TokenTree::Punct(p) => {
                match p.as_char() {
                    '<' => depth += 1,
                    '>' if !after_dash => depth -= 1,
                    ',' if depth == 0 => {
                        out.push(core::mem::replace(
                            &mut cur,
                            Piece {
                                attrs: Vec::new(),
                                name: None,
                                group: None,
                                toks: Vec::new(),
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
                if cur.name.is_some() && cur.group.is_none() && depth == 0 {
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

/// What the attribute that opens with `name` (`lock(`, `carry(`) says, if there is one.
fn mark(attrs: &[String], name: &str) -> Option<String> {
    attrs.iter().find_map(|a| {
        a.strip_prefix(name)
            .and_then(|r| r.strip_suffix(')'))
            .map(String::from)
    })
}

/// What the `carry` attribute among `attrs` says inside its brackets. One in another form (a bare
/// `carry`, `carry = ".."`) or a second one is given back as it is written, which no reader of the
/// mark knows, so the derive refuses it.
fn carry_mark(attrs: &[String]) -> Option<String> {
    let mut all = attrs.iter().filter(|a| {
        a.strip_prefix("carry")
            .is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':'))
    });
    let first = all.next()?;
    if let Some(second) = all.next() {
        return Some(format!("{first} {second}"));
    }
    let inside = first
        .strip_prefix("carry(")
        .and_then(|r| r.strip_suffix(')'));
    Some(inside.unwrap_or(first).to_string())
}

/// The type of a field from the tokens after its attributes: past the name and its `:` in a
/// named field, past `pub` and its `(..)` in a tuple field.
fn field_type(toks: &[TokenTree], named: bool) -> String {
    let from = if named {
        toks.iter()
            .position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ':' && p.spacing() == proc_macro::Spacing::Alone))
            .map_or(0, |i| i + 1)
    } else {
        let mut i = 0;
        if matches!(toks.first(), Some(TokenTree::Ident(id)) if id.to_string() == "pub") {
            i = 1;
            if matches!(toks.get(1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
            {
                i = 2;
            }
        }
        i
    };
    toks.iter()
        .skip(from)
        .cloned()
        .collect::<TokenStream>()
        .to_string()
}

/// The fields of a braced body (named) or a parenthesised one (tuple).
fn fields(body: TokenStream, named: bool) -> Vec<Field> {
    let mut out = Vec::new();
    for (n, piece) in pieces(body).into_iter().enumerate() {
        let name = if named {
            piece.name
        } else {
            Some(n.to_string())
        };
        out.push(Field {
            name,
            lock: mark(&piece.attrs, "lock("),
            carry: carry_mark(&piece.attrs),
            ty: field_type(&piece.toks, named),
        });
    }
    out
}

fn shape_of(group: Option<(Delimiter, TokenStream)>) -> Shape {
    match group {
        Some((Delimiter::Parenthesis, s)) => Shape::Tuple(fields(s, false)),
        Some((Delimiter::Brace, s)) => Shape::Named(fields(s, true)),
        _ => Shape::Unit,
    }
}

fn variants(body: TokenStream) -> Vec<Variant> {
    pieces(body)
        .into_iter()
        .filter_map(|p| {
            Some(Variant {
                withheld: p.attrs.iter().any(|a| a == "withheld"),
                carry: carry_mark(&p.attrs),
                name: p.name?,
                shape: shape_of(p.group),
            })
        })
        .collect()
}

impl Item {
    /// `impl<..> Trait for Name<..> where ..` up to the body.
    fn header(&self, trait_path: &str, extra: &str) -> String {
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
        let mut bounds: Vec<&str> = Vec::new();
        if !extra.is_empty() {
            bounds.push(extra);
        }
        if !self.wher.is_empty() {
            bounds.push(&self.wher);
        }
        let wher = if bounds.is_empty() {
            String::new()
        } else {
            format!("where {}", bounds.join(", "))
        };
        format!("impl{decl} {trait_path} for {}{args} {wher}", self.name)
    }
}

/// The pattern that matches a variant (or the struct) and binds each field to `f0`, `f1`, ..
/// (the binding of field `n`, named or not).
fn pattern(path: &str, shape: &Shape) -> String {
    match shape {
        Shape::Unit => path.to_string(),
        Shape::Tuple(fs) => {
            let b: Vec<String> = (0..fs.len()).map(|n| format!("f{n}")).collect();
            format!("{path}({})", b.join(", "))
        }
        Shape::Named(fs) => {
            let b: Vec<String> = fs
                .iter()
                .enumerate()
                .map(|(n, f)| format!("{}: f{n}", f.name.clone().unwrap_or_default()))
                .collect();
            format!("{path} {{ {} }}", b.join(", "))
        }
    }
}

/// The same value built from the bindings, each passed through `wrap`.
fn rebuild(path: &str, shape: &Shape, wrap: &dyn Fn(&str) -> String) -> String {
    match shape {
        Shape::Unit => path.to_string(),
        Shape::Tuple(fs) => {
            let b: Vec<String> = (0..fs.len()).map(|n| wrap(&format!("f{n}"))).collect();
            format!("{path}({})", b.join(", "))
        }
        Shape::Named(fs) => {
            let b: Vec<String> = fs
                .iter()
                .enumerate()
                .map(|(n, f)| {
                    format!(
                        "{}: {}",
                        f.name.clone().unwrap_or_default(),
                        wrap(&format!("f{n}"))
                    )
                })
                .collect();
            format!("{path} {{ {} }}", b.join(", "))
        }
    }
}

/// A `match self` over every shape of the item, one arm each, from `arm(path, name, shape)`.
fn match_self(item: &Item, bind: bool, arm: &dyn Fn(&str, &str, &Shape) -> String) -> String {
    let pat = |path: &str, shape: &Shape| {
        if bind {
            pattern(path, shape)
        } else {
            pattern_any(path, shape)
        }
    };
    match &item.body {
        Body::Struct(shape) => {
            let p = pat("Self", shape);
            format!(
                "match self {{ {p} => {{ {} }} }}",
                arm("Self", &item.name, shape)
            )
        }
        Body::Enum(vs) if vs.is_empty() => String::from("match *self {}"),
        Body::Enum(vs) => {
            let arms: Vec<String> = vs
                .iter()
                .map(|v| {
                    let path = format!("Self::{}", v.name);
                    format!(
                        "{} => {{ {} }}",
                        pat(&path, &v.shape),
                        arm(&path, &v.name, &v.shape)
                    )
                })
                .collect();
            format!("match self {{ {} }}", arms.join(", "))
        }
    }
}

fn parse(input: TokenStream) -> Item {
    let mut it = input.into_iter().peekable();
    let mut name = String::new();
    let mut is_enum = false;
    let mut outer: Vec<String> = Vec::new();
    while let Some(t) = it.next() {
        if let TokenTree::Group(g) = &t
            && g.delimiter() == Delimiter::Bracket
        {
            outer.push(attr_text(g));
        }
        if let TokenTree::Ident(i) = &t {
            let s = i.to_string();
            if s == "struct" || s == "enum" {
                is_enum = s == "enum";
                if let Some(TokenTree::Ident(n)) = it.next() {
                    name = n.to_string();
                }
                break;
            }
        }
    }
    let mut decl = String::new();
    let mut args: Vec<String> = Vec::new();
    if matches!(it.peek(), Some(TokenTree::Punct(p)) if p.as_char() == '<') {
        it.next();
        let mut depth = 1;
        let mut at_start = true;
        let mut in_default = false;
        let mut arg = String::new();
        for t in it.by_ref() {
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
            if !matches!(&t, TokenTree::Punct(p) if p.spacing() == proc_macro::Spacing::Joint) {
                decl.push(' ');
            }
        }
        if !arg.is_empty() {
            args.push(arg);
        }
    }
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
                    Body::Enum(variants(g.stream()))
                } else {
                    Body::Struct(Shape::Named(fields(g.stream(), true)))
                };
                break;
            }
            TokenTree::Group(g)
                if g.delimiter() == Delimiter::Parenthesis && !is_enum && !in_where =>
            {
                body = Body::Struct(Shape::Tuple(fields(g.stream(), false)));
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
        carry: carry_mark(&outer),
    }
}

/// The debug text of a shape: its name and, where `fields` is set, each field's `Debug`.
fn debug_arm(name: &str, shape: &Shape, with_fields: bool) -> String {
    match shape {
        Shape::Unit => format!("f.write_str(\"{name}\")"),
        _ if !with_fields => format!("f.debug_struct(\"{name}\").finish_non_exhaustive()"),
        Shape::Tuple(fs) => {
            let mut s = format!("f.debug_tuple(\"{name}\")");
            for n in 0..fs.len() {
                s.push_str(&format!(".field(f{n})"));
            }
            s.push_str(".finish()");
            s
        }
        Shape::Named(fs) => {
            let mut s = format!("f.debug_struct(\"{name}\")");
            for (n, fd) in fs.iter().enumerate() {
                s.push_str(&format!(
                    ".field(\"{}\", f{n})",
                    fd.name.clone().unwrap_or_default()
                ));
            }
            s.push_str(".finish()");
            s
        }
    }
}

/// `#[derive(Message)]`: every variant is public unless marked `#[withheld]` (03 §3.1).
#[proc_macro_derive(Message, attributes(withheld))]
pub fn message(input: TokenStream) -> TokenStream {
    let item = parse(input);
    let header = item.header("::faraday_kernel::Message", "");
    let debug = item.header("::core::fmt::Debug", "");
    let (kind, public, shown) = match &item.body {
        Body::Struct(_) => (
            format!("concat!(env!(\"CARGO_PKG_NAME\"), \".{}\")", item.name),
            String::from("::core::option::Option::Some(self)"),
            match_self(&item, false, &|_, name, shape| {
                debug_arm(name, shape, false)
            }),
        ),
        Body::Enum(vs) if vs.is_empty() => (
            String::from("match *self {}"),
            String::from("match *self {}"),
            String::from("match *self {}"),
        ),
        Body::Enum(vs) => {
            let kinds: Vec<String> = vs
                .iter()
                .map(|v| {
                    format!(
                        "{} => concat!(env!(\"CARGO_PKG_NAME\"), \".{}\")",
                        pattern_any(&format!("Self::{}", v.name), &v.shape),
                        v.name
                    )
                })
                .collect();
            let publics: Vec<String> = vs
                .iter()
                .map(|v| {
                    let out = if v.withheld {
                        "::core::option::Option::None"
                    } else {
                        "::core::option::Option::Some(self)"
                    };
                    format!(
                        "{} => {out}",
                        pattern_any(&format!("Self::{}", v.name), &v.shape)
                    )
                })
                .collect();
            (
                format!("match self {{ {} }}", kinds.join(", ")),
                format!("match self {{ {} }}", publics.join(", ")),
                match_self(&item, false, &|_, name, shape| {
                    debug_arm(name, shape, false)
                }),
            )
        }
    };
    let code = format!(
        "{header} {{
            fn kind(&self) -> &'static str {{ {kind} }}
            fn public(&self) -> ::core::option::Option<&dyn ::core::fmt::Debug> {{ {public} }}
        }}
        {debug} {{
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {{ {shown} }}
        }}"
    );
    written("Message", &item, &code)
}

/// A pattern that matches the variant whatever it holds.
fn pattern_any(path: &str, shape: &Shape) -> String {
    match shape {
        Shape::Unit => path.to_string(),
        Shape::Tuple(_) => format!("{path}(..)"),
        Shape::Named(_) => format!("{path} {{ .. }}"),
    }
}

/// `#[derive(Public)]`: `Public` and its sealing, with the `Clone` and `Debug` it needs (03 §3).
#[proc_macro_derive(Public)]
pub fn public(input: TokenStream) -> TokenStream {
    let item = parse(input);
    let sealed = item.header("::faraday_kernel::__private::Sealed", "");
    let public = item.header("::faraday_kernel::Public", "");
    let clone = item.header("::core::clone::Clone", "");
    let debug = item.header("::core::fmt::Debug", "");
    let cloned = match_self(&item, true, &|path, _, shape| {
        rebuild(path, shape, &|b| {
            format!("::core::clone::Clone::clone({b})")
        })
    });
    let shown = match_self(&item, true, &|_, name, shape| debug_arm(name, shape, true));
    // Every field's type must be `Public` (03 §3.1); the function's name is what the error shows.
    let mut checks = String::new();
    let mut check = |owner: &str, shape: &Shape| {
        if let Shape::Named(fs) | Shape::Tuple(fs) = shape {
            for f in fs {
                let n = f.name.clone().unwrap_or_default();
                let at = if owner.is_empty() {
                    n
                } else {
                    format!("{owner}_{n}")
                };
                checks.push_str(&format!(
                    "fn public_field_{at}_must_have_a_public_type<T: ::faraday_kernel::Public>() {{}} public_field_{at}_must_have_a_public_type::<{}>();",
                    f.ty
                ));
            }
        }
    };
    match &item.body {
        Body::Struct(shape) => check("", shape),
        Body::Enum(vs) => {
            for v in vs {
                check(&v.name, &v.shape);
            }
        }
    }
    let code = format!(
        "{sealed} {{}}
        {public} {{}}
        {clone} {{ fn clone(&self) -> Self {{ {checks} {cloned} }} }}
        {debug} {{
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {{ {shown} }}
        }}"
    );
    written("Public", &item, &code)
}

/// `#[derive(AtLock)]`: `holds`, `hide` and `at_lock` from each field's `#[lock(..)]` mark
/// (03 §2.3). A field marked `kept`, `typed`, `session` or `shown` is itself an `AtLock` (a
/// child's state): `holds` reads it, `hide` and `at_lock` reach it. A `public` field is left
/// and its type must be `Public` (a check the derive writes, naming the field). A field with no
/// mark, or a mark that is none of these, is a compile error naming the field.
#[proc_macro_derive(AtLock, attributes(lock))]
pub fn at_lock(input: TokenStream) -> TokenStream {
    let item = parse(input);
    let header = item.header("::faraday_kernel::AtLock", "");
    let mut marked: Vec<String> = Vec::new();
    let mut public: Vec<(String, String)> = Vec::new();
    let mut errors = String::new();
    if matches!(item.body, Body::Enum(_)) {
        errors.push_str(&format!(
            "compile_error!(\"{}: AtLock is derived on a struct; an enum writes its impl by hand (03 §2.3)\");",
            item.name
        ));
    }
    if let Body::Struct(Shape::Named(fs)) | Body::Struct(Shape::Tuple(fs)) = &item.body {
        for f in fs {
            let name = f.name.clone().unwrap_or_default();
            match f.lock.as_deref() {
                Some("public") => public.push((name, f.ty.clone())),
                Some("kept" | "typed" | "session" | "shown") => marked.push(name),
                Some(other) => errors.push_str(&format!(
                    "compile_error!(\"{}: field `{name}` has the unknown mark `lock({other})`; the marks are kept, typed, session, shown and public (03 §2.3)\");",
                    item.name
                )),
                None => errors.push_str(&format!(
                    "compile_error!(\"{}: field `{name}` has no `#[lock(..)]` mark; say what a lock does to it: kept, typed, session, shown or public (03 §2.3)\");",
                    item.name
                )),
            }
        }
    }
    if !errors.is_empty() {
        return written("AtLock", &item, &errors);
    }
    let mut holds = String::from(
        "let mut h = ::faraday_kernel::Holds { kept: false, typed: false, session: false, asks_first: ::faraday_kernel::Losses::NONE, holds_idle_off: false };",
    );
    let mut hide = String::new();
    let mut wipe = String::new();
    let mut held = String::new();
    let mut backups = String::new();
    let mut arrived = String::new();
    let mut moved = String::from("let l = ::faraday_kernel::Losses::NONE;");
    for (n, ty) in &public {
        // The function's name is what the compiler's error shows; the call names the type and
        // does not read the field.
        holds.push_str(&format!(
            "fn lock_public_field_{n}_must_have_a_public_type<T: ::faraday_kernel::Public>() {{}} lock_public_field_{n}_must_have_a_public_type::<{ty}>();"
        ));
    }
    for n in &marked {
        let f = format!("self.{n}");
        holds.push_str(&format!(
            "let c = ::faraday_kernel::AtLock::holds(&{f}); h.kept |= c.kept; h.typed |= c.typed; h.session |= c.session; h.asks_first = h.asks_first.merge(c.asks_first); h.holds_idle_off |= c.holds_idle_off;"
        ));
        hide.push_str(&format!("::faraday_kernel::AtLock::hide(&mut {f});"));
        wipe.push_str(&format!("::faraday_kernel::AtLock::at_lock(&mut {f});"));
        arrived.push_str(&format!(
            "::faraday_kernel::AtLock::stick_arrived(&mut {f});"
        ));
        held.push_str(&format!(
            "::faraday_kernel::AtLock::held_files(&{f}, into);"
        ));
        backups.push_str(&format!("::faraday_kernel::AtLock::backups(&{f}, into);"));
        moved.push_str(&format!(
            "let l = l.merge(::faraday_kernel::AtLock::lost_by_move(&{f}));"
        ));
    }
    let code = format!(
        "{header} {{
            fn holds(&self) -> ::faraday_kernel::Holds {{ {holds} h }}
            fn hide(&mut self) {{ {hide} }}
            fn at_lock(&mut self) {{ {wipe} }}
            fn stick_arrived(&mut self) {{ {arrived} }}
            fn held_files(&self, into: &mut ::faraday_kernel::shared::HeldFiles) {{ {held} }}
            fn backups(&self, into: &mut ::faraday_kernel::shared::Backups) {{ {backups} }}
            fn lost_by_move(&self) -> ::faraday_kernel::Losses {{ {moved} l }}
        }}"
    );
    written("AtLock", &item, &code)
}

/// The writes of a shape's fields, bound `f0`, `f1`..; a skipped field is not written.
fn carry_puts(shape: &Shape) -> String {
    let (Shape::Tuple(fs) | Shape::Named(fs)) = shape else {
        return String::new();
    };
    fs.iter()
        .enumerate()
        .map(|(n, f)| match f.carry {
            Some(_) => format!("let _ = f{n};"),
            None => format!("::faraday_kernel::CarryField::put(f{n}, out);"),
        })
        .collect()
}

/// `path` built from what is read, field by field in the order declared.
fn carry_takes(path: &str, shape: &Shape) -> String {
    let (Shape::Tuple(fs) | Shape::Named(fs)) = shape else {
        return path.to_string();
    };
    let reads: String = fs
        .iter()
        .enumerate()
        .map(|(n, f)| match f.carry {
            Some(_) => format!("let f{n}: {} = ::core::default::Default::default();", f.ty),
            None => format!(
                "let f{n} = <{} as ::faraday_kernel::CarryField>::take(bytes)?;",
                f.ty
            ),
        })
        .collect();
    format!("{{ {reads} {} }}", rebuild(path, shape, &|b| b.to_string()))
}

/// `#[derive(CarryValue)]`: a record a lock carries, and the `CarryField` that lets one stand
/// inside another (05 §7.3, R28). The fields are written in the order they are declared, an enum's
/// variant as its place in one byte first, and a struct with no field as one byte. A field marked
/// `#[carry(skip)]` is not carried and comes back as its default. `#[carry(check = name)]` on the
/// item names its own `fn name(self) -> Option<Self>`, which a record read must pass.
#[proc_macro_derive(CarryValue, attributes(carry))]
pub fn carry_value(input: TokenStream) -> TokenStream {
    let item = parse(input);
    let mut errors = String::new();
    let mut refuse = |why: &str| {
        errors.push_str(&format!(
            "compile_error!(\"CarryValue on `{}`: {why} (05 R28)\");",
            item.name
        ));
    };
    let check = match item.carry.as_deref() {
        None => String::new(),
        Some(said) => match said.strip_prefix("check=") {
            Some(name) => format!(".and_then(Self::{name})"),
            None => {
                refuse("the item's mark is `carry(check = name)`");
                String::new()
            }
        },
    };
    let shapes: Vec<&Shape> = match &item.body {
        Body::Struct(shape) => vec![shape],
        Body::Enum(vs) => vs.iter().map(|v| &v.shape).collect(),
    };
    for shape in &shapes {
        if let Shape::Tuple(fs) | Shape::Named(fs) = shape
            && fs
                .iter()
                .any(|f| f.carry.as_deref().is_some_and(|c| c != "skip"))
        {
            refuse("a field's mark is `carry(skip)`");
        }
    }
    if let Body::Enum(vs) = &item.body
        && vs.iter().any(|v| v.carry.is_some())
    {
        refuse("a variant takes no `carry` mark");
    }
    let (put, take) = match &item.body {
        Body::Struct(Shape::Unit) => (
            String::from("out.push(1);"),
            String::from(
                "match <u8 as ::faraday_kernel::CarryField>::take(bytes)? { 1 => ::core::option::Option::Some(Self), _ => ::core::option::Option::None }",
            ),
        ),
        Body::Struct(shape) => (
            match_self(&item, true, &|_, _, shape| carry_puts(shape)),
            format!(
                "::core::option::Option::Some({})",
                carry_takes("Self", shape)
            ),
        ),
        Body::Enum(vs) => {
            if vs.is_empty() || vs.len() > 256 {
                refuse("an enum has from 1 to 256 variants");
            }
            let tag = |name: &str| vs.iter().position(|v| v.name == name).unwrap_or_default();
            let arms: String = vs
                .iter()
                .enumerate()
                .map(|(n, v)| {
                    let path = format!("Self::{}", v.name);
                    format!(
                        "{n} => ::core::option::Option::Some({}),",
                        carry_takes(&path, &v.shape)
                    )
                })
                .collect();
            (
                match_self(&item, true, &|_, name, shape| {
                    format!("out.push({}); {}", tag(name), carry_puts(shape))
                }),
                format!(
                    "match <u8 as ::faraday_kernel::CarryField>::take(bytes)? {{ {arms} _ => ::core::option::Option::None }}"
                ),
            )
        }
    };
    if !errors.is_empty() {
        return written("CarryValue", &item, &errors);
    }
    let field = item.header("::faraday_kernel::CarryField", "");
    let value = item.header("::faraday_kernel::CarryValue", "");
    let code = format!(
        "{field} {{
            fn put(&self, out: &mut ::std::vec::Vec<u8>) {{ {put} }}
            fn take(bytes: &mut &[u8]) -> ::core::option::Option<Self> {{
                let read: ::core::option::Option<Self> = {{ {take} }};
                read{check}
            }}
        }}
        {value} {{
            fn encode(&self) -> ::faraday_kernel::__private::Bytes {{
                let mut out = ::std::vec::Vec::new();
                ::faraday_kernel::CarryField::put(self, &mut out);
                ::faraday_kernel::__private::Bytes::new(out)
            }}
            fn decode(bytes: &[u8]) -> ::core::option::Option<Self> {{
                let mut left = bytes;
                let read = <Self as ::faraday_kernel::CarryField>::take(&mut left)?;
                left.is_empty().then_some(read)
            }}
        }}"
    );
    written("CarryValue", &item, &code)
}

#[cfg(test)]
mod tests {
    use super::carry_mark;

    fn read(attrs: &[&str]) -> Option<String> {
        carry_mark(&attrs.iter().map(|a| (*a).to_string()).collect::<Vec<_>>())
    }

    /// Invariant: A `carry` mark is read in its own form alone; in any other, or given twice, it is none the derive knows, never no mark at all.
    /// Regression: `#[carry]` or `#[carry = "skip"]` was passed over in silence and the field it stands on was written across the lock.
    /// Owner: app
    #[test]
    fn a_carry_mark_in_another_form_is_not_passed_over() {
        assert_eq!(read(&["carry(skip)"]).as_deref(), Some("skip"));
        assert_eq!(
            read(&["carry(check=sound)"]).as_deref(),
            Some("check=sound")
        );
        assert_eq!(read(&["lock(public)", "carrying"]), None);
        for wrong in [
            &["carry"][..],
            &["carry=\"skip\""],
            &["carry[skip]"],
            &["carry(skip)", "carry(skip)"],
        ] {
            let said = read(wrong);
            assert!(
                said.is_some_and(|s| s != "skip" && !s.starts_with("check=")),
                "{wrong:?}"
            );
        }
    }
}
