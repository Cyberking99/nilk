//! `routes!`: file-based routing. Each `.rs` file under the app folder
//! (`src/app` by default) is a page, and its path is its href:
//!
//! ```text
//! src/app/index.rs          /
//! src/app/settings.rs       /settings
//! src/app/notes/index.rs    /notes
//! src/app/notes/[id].rs     /notes/:id
//! ```
//!
//! A `_layout.rs` defines `fn Layout(children: Widget)`: the one in the app
//! folder wraps the whole `Router`, one in a folder wraps each page in it
//! and below. One with `fn tabs() -> TabLayout` instead makes the pages
//! beside it tabs of one screen; a link to one selects it. A `(group)`
//! folder adds nothing to its pages' hrefs.
//!
//! Each page defines `fn Page`, a `#[component]` or a plain function, whose
//! arguments are the page's `[params]` (any `FromStr + Display + Clone +
//! PartialEq + Debug` type; a param the page doesn't take is a `String`).
//!
//! Generates, where it's invoked:
//! - `mod app` with every page file as a module;
//! - `enum Route`, one variant per page (`Index`, `Settings`, `Notes`,
//!   `NotesId { id }`), with `href()`, `from_href(..)` and `stack()` (the
//!   pages above it, then itself), and `Display` as the href;
//! - `Router`, a component: a `Navigator` of `Route` that opens deep links
//!   and `Link` hrefs.
//!
//! The folder is read when the crate compiles. Page files are modules, so
//! editing one rebuilds. Cargo doesn't see a new file, so `cargo nilk`
//! touches the crate root when the folder's files change
//! (`Project::refresh_routes`); with plain `cargo build`, a new page shows
//! at the next build that compiles the crate.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{FnArg, Ident, Item, LitStr, Pat, Type};

/// One part of an href.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Segment {
    Static(String),
    Param(String),
}

/// A page found in the folder, before its file is read.
#[derive(Debug, PartialEq)]
pub struct PagePlan {
    /// Relative to the app folder, `/`-separated: `notes/[id].rs`.
    pub file: String,
    /// The module path below the app module: `["notes", "param_id"]`.
    pub module: Vec<String>,
    pub segments: Vec<Segment>,
    pub variant: String,
    /// The folder it's in, relative and `/`-separated: `notes`, or `` at the
    /// top.
    pub dir: String,
}

/// A `_layout.rs`: it wraps the pages in its folder and below.
#[derive(Debug, PartialEq)]
pub struct LayoutPlan {
    pub file: String,
    pub module: Vec<String>,
    /// Its folder, as [`PagePlan::dir`].
    pub dir: String,
}

/// The module name of a layout file.
const LAYOUT_MODULE: &str = "layout_";

/// Plans the pages for `files`, the `.rs` files below the app folder as
/// `/`-separated relative paths. Errors name the file.
pub fn plan(files: &[String]) -> Result<(Vec<PagePlan>, Vec<LayoutPlan>), String> {
    let mut pages = Vec::new();
    let mut layouts = Vec::new();
    for file in files {
        let parts: Vec<&str> = file.split('/').collect();
        let (dirs, last) = parts.split_at(parts.len() - 1);
        let stem = last[0]
            .strip_suffix(".rs")
            .ok_or_else(|| format!("{file}: pages are .rs files"))?;
        let dir = dirs.join("/");
        let mut segments = Vec::new();
        let mut module = Vec::new();
        for &part in dirs {
            let (segment, name) = segment(part).map_err(|e| format!("{file}: {e}"))?;
            segments.extend(segment);
            module.push(name);
        }
        if stem == "_layout" {
            module.push(LAYOUT_MODULE.into());
            layouts.push(LayoutPlan {
                file: file.clone(),
                module,
                dir,
            });
            continue;
        }
        if stem == "index" {
            module.push("index".into());
        } else {
            if stem.starts_with('(') {
                return Err(format!("{file}: a group is a folder, like `(tabs)/`"));
            }
            let (segment, name) = segment(stem).map_err(|e| format!("{file}: {e}"))?;
            segments.extend(segment);
            module.push(name);
        }
        let variant = if segments.is_empty() {
            "Index".to_string()
        } else {
            segments
                .iter()
                .map(|s| match s {
                    Segment::Static(s) | Segment::Param(s) => camel(s),
                })
                .collect()
        };
        pages.push(PagePlan {
            file: file.clone(),
            module,
            segments,
            variant,
            dir,
        });
    }
    for layout in &layouts {
        let inside = |p: &PagePlan| within(&p.dir, &layout.dir);
        if !pages.iter().any(inside) {
            return Err(format!(
                "{}: there are no pages beside it to wrap",
                layout.file
            ));
        }
    }
    pages.sort_by(|a, b| a.segments.cmp(&b.segments));

    if !pages.iter().any(|p| p.segments.is_empty()) {
        return Err("no index.rs: the app folder needs one, for `/`".into());
    }
    for (i, a) in pages.iter().enumerate() {
        for b in &pages[i + 1..] {
            if a.variant == b.variant {
                return Err(format!(
                    "{} and {} both make Route::{}; rename one",
                    a.file, b.file, a.variant
                ));
            }
            if same_shape(&a.segments, &b.segments) {
                return Err(format!(
                    "{} and {} match the same hrefs; keep one",
                    a.file, b.file
                ));
            }
        }
    }
    // A page module can't share its name with a folder: `notes.rs` beside
    // `notes/`.
    for a in &pages {
        for b in &pages {
            if b.module.len() > a.module.len() && b.module.starts_with(&a.module) {
                return Err(format!(
                    "{} has the name of a folder; move it to {}/index.rs",
                    a.file,
                    a.file.trim_end_matches(".rs")
                ));
            }
        }
    }
    Ok((pages, layouts))
}

/// Whether folder `dir` is `outer` or inside it.
fn within(dir: &str, outer: &str) -> bool {
    outer.is_empty()
        || dir == outer
        || dir
            .strip_prefix(outer)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether two hrefs match the same paths: same length, same statics, a
/// param wherever the other has one.
fn same_shape(a: &[Segment], b: &[Segment]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| match (a, b) {
            (Segment::Static(a), Segment::Static(b)) => a == b,
            (Segment::Param(_), Segment::Param(_)) => true,
            _ => false,
        })
}

/// A file or folder name as a segment (none for a group), and its module
/// name.
fn segment(part: &str) -> Result<(Option<Segment>, String), String> {
    if let Some(inner) = part.strip_prefix('(').and_then(|p| p.strip_suffix(')')) {
        if !is_name(inner) {
            return Err(format!(
                "`{part}`: use lowercase letters, digits, `-` and `_` in group names"
            ));
        }
        return Ok((None, format!("group_{}", inner.replace('-', "_"))));
    }
    if let Some(inner) = part.strip_prefix('[').and_then(|p| p.strip_suffix(']')) {
        if inner.starts_with("...") {
            return Err(format!("`{part}`: catch-all routes aren't supported yet"));
        }
        if !is_ident(inner) {
            return Err(format!(
                "`{part}`: a param's name must be a Rust identifier, like `[id]`"
            ));
        }
        return Ok((Some(Segment::Param(inner.into())), format!("param_{inner}")));
    }
    if part.starts_with('_') {
        return Err(format!(
            "`{part}`: names starting with `_` are kept; the only one is `_layout.rs`"
        ));
    }
    if part.starts_with('(') {
        return Err(format!(
            "`{part}`: a group's name is in brackets, like `(tabs)`"
        ));
    }
    if !is_name(part) {
        return Err(format!(
            "`{part}`: use lowercase letters, digits, `-` and `_` in page names"
        ));
    }
    let mut module = part.replace('-', "_");
    if module.starts_with(|c: char| c.is_ascii_digit()) {
        module.insert(0, '_');
    }
    Ok((Some(Segment::Static(part.into())), module))
}

fn is_name(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && syn::parse_str::<Ident>(s).is_ok()
}

/// `user-settings` → `UserSettings`; `404` → `R404`.
fn camel(s: &str) -> String {
    let mut out = String::new();
    for word in s.split(['-', '_']).filter(|w| !w.is_empty()) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'R');
    }
    out
}

/// A page's `fn Page`: whether it's a `#[component]`, and its arguments.
struct PageFn {
    component: bool,
    args: Vec<(Ident, Type)>,
}

fn page_fn(path: &Path, rel: &str) -> Result<PageFn, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{rel}: can't read it: {e}"))?;
    let file = syn::parse_file(&source).map_err(|e| format!("{rel}: {e}"))?;
    let f = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fn(f) if f.sig.ident == "Page" => Some(f),
            _ => None,
        })
        .ok_or_else(|| format!("{rel}: a page needs `pub fn Page() -> Widget`"))?;
    let component = f.attrs.iter().any(|a| {
        a.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "component")
    });
    let mut args = Vec::new();
    for arg in &f.sig.inputs {
        let FnArg::Typed(arg) = arg else {
            return Err(format!("{rel}: `Page` can't take `self`"));
        };
        let Pat::Ident(name) = &*arg.pat else {
            return Err(format!("{rel}: `Page`'s arguments must be plain names"));
        };
        args.push((name.ident.clone(), (*arg.ty).clone()));
    }
    Ok(PageFn { component, args })
}

/// What a `_layout.rs` is.
#[derive(Clone, Copy, PartialEq)]
enum LayoutKind {
    /// `fn Layout(children: Widget)`; whether it's a `#[component]`.
    Wrap(bool),
    /// `fn tabs() -> TabLayout`: its folder's pages are tabs.
    Tabs,
}

fn layout_fn(path: &Path, rel: &str) -> Result<LayoutKind, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{rel}: can't read it: {e}"))?;
    let file = syn::parse_file(&source).map_err(|e| format!("{rel}: {e}"))?;
    let usage = "a layout needs `pub fn Layout(children: Widget) -> Widget`, \
        or `pub fn tabs() -> TabLayout` for tabs";
    let find = |name: &str| {
        file.items.iter().find_map(|item| match item {
            Item::Fn(f) if f.sig.ident == name => Some(f),
            _ => None,
        })
    };
    let (wrap, tabs) = (find("Layout"), find("tabs"));
    if wrap.is_some() && tabs.is_some() {
        return Err(format!(
            "{rel}: a layout is `Layout` or `tabs`, not both; wrap the tabs in a layout one folder up"
        ));
    }
    if let Some(tabs) = tabs {
        if !tabs.sig.inputs.is_empty() {
            return Err(format!("{rel}: `tabs` takes no arguments"));
        }
        return Ok(LayoutKind::Tabs);
    }
    let f = wrap.ok_or_else(|| format!("{rel}: {usage}"))?;
    let args: Vec<_> = f.sig.inputs.iter().collect();
    let takes_children = matches!(
        args.as_slice(),
        [FnArg::Typed(arg)] if matches!(&*arg.pat, Pat::Ident(p) if p.ident == "children")
    );
    if !takes_children {
        return Err(format!("{rel}: {usage}"));
    }
    Ok(LayoutKind::Wrap(f.attrs.iter().any(|a| {
        a.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "component")
    })))
}

/// The names a tabs layout's `tabs()` gives as string literals:
/// `.tab("settings", ..)` gives `settings`. Others are checked at runtime.
fn tab_names(path: &Path) -> Vec<String> {
    fn expr(e: &syn::Expr, out: &mut Vec<String>) {
        match e {
            syn::Expr::MethodCall(call) => {
                expr(&call.receiver, out);
                if call.method == "tab"
                    && let Some(syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(name),
                        ..
                    })) = call.args.first()
                {
                    out.push(name.value());
                }
                for arg in &call.args {
                    expr(arg, out);
                }
            }
            syn::Expr::Block(b) => block(&b.block, out),
            syn::Expr::Paren(p) => expr(&p.expr, out),
            syn::Expr::Return(r) => {
                if let Some(e) = &r.expr {
                    expr(e, out);
                }
            }
            _ => {}
        }
    }
    fn block(b: &syn::Block, out: &mut Vec<String>) {
        for stmt in &b.stmts {
            match stmt {
                syn::Stmt::Expr(e, _) => expr(e, out),
                syn::Stmt::Local(l) => {
                    if let Some(init) = &l.init {
                        expr(&init.expr, out);
                    }
                }
                _ => {}
            }
        }
    }
    let Ok(source) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(file) = syn::parse_file(&source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in &file.items {
        if let Item::Fn(f) = item
            && f.sig.ident == "tabs"
        {
            block(&f.block, &mut out);
        }
    }
    out
}

/// Every `.rs` file below `dir`, relative and `/`-separated, sorted.
fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        if entry.file_type()?.is_dir() {
            walk(&entry.path(), &path, out)?;
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
    Ok(())
}

pub fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let lit: Option<LitStr> = if input.is_empty() {
        None
    } else {
        Some(syn::parse2(input)?)
    };
    let span = lit.as_ref().map_or(Span::call_site(), |l| l.span());
    let rel = lit.as_ref().map_or("src/app".to_string(), |l| l.value());
    let err = |msg: String| syn::Error::new(span, msg);

    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| err("routes!: CARGO_MANIFEST_DIR is not set".into()))?;
    expand_dir(PathBuf::from(manifest).join(&rel), &rel, span)
}

/// `routes!` for the app folder at `root`, called `rel` in errors.
fn expand_dir(root: PathBuf, rel: &str, span: Span) -> syn::Result<TokenStream> {
    let err = |msg: String| syn::Error::new(span, msg);
    let mut files = Vec::new();
    walk(&root, "", &mut files)
        .map_err(|e| err(format!("routes!: can't read {}: {e}", root.display())))?;
    let (pages, layouts) = plan(&files).map_err(|e| err(format!("routes! in {rel}: {e}")))?;
    let mut kinds = Vec::new();
    for layout in &layouts {
        kinds.push(
            layout_fn(&root.join(&layout.file), &format!("{rel}/{}", layout.file)).map_err(err)?,
        );
    }
    // The tabs layouts, and for each page the tabs it is one of, by index
    // among them, and its name there.
    let tab_layouts: Vec<&LayoutPlan> = layouts
        .iter()
        .zip(&kinds)
        .filter(|(_, k)| **k == LayoutKind::Tabs)
        .map(|(l, _)| l)
        .collect();
    let tab_of: Vec<Option<(usize, String)>> = pages
        .iter()
        .map(|p| {
            let g = tab_layouts.iter().position(|l| l.dir == p.dir)?;
            let name = p.file.rsplit('/').next()?.trim_end_matches(".rs");
            Some((g, name.to_string()))
        })
        .collect();
    // The tabs a layout names must be pages beside it.
    for (g, layout) in tab_layouts.iter().enumerate() {
        let here: Vec<&str> = tab_of
            .iter()
            .filter_map(|t| t.as_ref().filter(|(h, _)| *h == g).map(|(_, n)| n.as_str()))
            .collect();
        let mut seen = Vec::new();
        for name in tab_names(&root.join(&layout.file)) {
            if !here.contains(&name.as_str()) {
                return Err(err(format!(
                    "routes! in {rel}: {}: there is no page `{name}.rs` beside it for `.tab(\"{name}\", ..)`; \
                     its pages are: {}",
                    layout.file,
                    here.join(", ")
                )));
            }
            if seen.contains(&name) {
                return Err(err(format!(
                    "routes! in {rel}: {}: the tab `{name}` is given twice",
                    layout.file
                )));
            }
            seen.push(name);
        }
    }
    for (page, tab) in pages.iter().zip(&tab_of) {
        if tab.is_some() && page.segments.iter().any(|s| matches!(s, Segment::Param(_))) {
            return Err(err(format!(
                "routes! in {rel}: {}: a tab can't take params; put it in a folder below the tabs",
                page.file
            )));
        }
    }
    let mut fns = Vec::new();
    for page in &pages {
        fns.push(page_fn(&root.join(&page.file), &format!("{rel}/{}", page.file)).map_err(err)?);
    }

    // The param types: from `Page`'s arguments, else `String`.
    let mut params: Vec<Vec<(Ident, Type)>> = Vec::new();
    for (page, f) in pages.iter().zip(&fns) {
        let names: Vec<&str> = page
            .segments
            .iter()
            .filter_map(|s| match s {
                Segment::Param(p) => Some(p.as_str()),
                Segment::Static(_) => None,
            })
            .collect();
        for (arg, _) in &f.args {
            if !names.contains(&arg.to_string().as_str()) {
                return Err(err(format!(
                    "routes!: {rel}/{}: `Page` takes `{arg}`, which isn't one of its params ({})",
                    page.file,
                    if names.is_empty() {
                        "it has none".to_string()
                    } else {
                        names.join(", ")
                    }
                )));
            }
        }
        params.push(
            names
                .iter()
                .map(|n| {
                    let ty = f.args.iter().find(|(a, _)| a == n).map_or_else(
                        || syn::parse_quote!(::std::string::String),
                        |(_, t)| t.clone(),
                    );
                    (format_ident!("{n}"), ty)
                })
                .collect(),
        );
    }

    let app = format_ident!(
        "{}",
        Path::new(&rel)
            .file_name()
            .map(|n| n.to_string_lossy().replace('-', "_"))
            .filter(|n| is_ident(n))
            .unwrap_or_else(|| "app".into())
    );
    let modules = module_tree(
        &root,
        pages
            .iter()
            .map(|p| (&p.module, &p.file))
            .chain(layouts.iter().map(|l| (&l.module, &l.file))),
    );
    let layout_path = |l: &LayoutPlan| {
        let module = l.module.iter().map(|m| format_ident!("{m}"));
        quote!(#app::#(#module)::*::Layout)
    };

    let variants: Vec<Ident> = pages
        .iter()
        .map(|p| format_ident!("{}", p.variant))
        .collect();
    let defs = variants.iter().zip(&params).map(|(v, ps)| {
        if ps.is_empty() {
            quote!(#v)
        } else {
            let fields = ps.iter().map(|(n, t)| quote!(#n: #t));
            quote!(#v { #(#fields),* })
        }
    });
    let bind = |v: &Ident, ps: &[(Ident, Type)]| {
        if ps.is_empty() {
            quote!(Route::#v)
        } else {
            let names = ps.iter().map(|(n, _)| n);
            quote!(Route::#v { #(#names),* })
        }
    };

    // href(): "/notes/" + id...
    let hrefs = pages
        .iter()
        .zip(&variants)
        .zip(&params)
        .map(|((page, v), ps)| {
            let pat = bind(v, ps);
            if page.segments.is_empty() {
                return quote!(#pat => ::std::string::String::from("/"));
            }
            let parts = page.segments.iter().map(|s| match s {
                Segment::Static(s) => quote!(__href.push_str(#s);),
                Segment::Param(p) => {
                    let p = format_ident!("{p}");
                    quote!(__href.push_str(&::nilk::__private::encode_segment(&#p.to_string()));)
                }
            });
            quote!(#pat => {
                let mut __href = ::std::string::String::new();
                #( __href.push('/'); #parts )*
                __href
            })
        });

    // from_href(): statics before params, so `/notes/new` beats `/notes/[id]`.
    let matches = pages
        .iter()
        .zip(&variants)
        .zip(&params)
        .map(|((page, v), ps)| {
            let slots = page.segments.iter().map(|s| match s {
                Segment::Static(s) => quote!(#s),
                Segment::Param(p) => {
                    let p = format_ident!("{p}");
                    quote!(#p)
                }
            });
            let parse = ps.iter().map(|(n, t)| {
                quote! {
                    let ::std::option::Option::Some(#n) = ::nilk::__private::decode_segment(#n)
                        .and_then(|s| s.parse::<#t>().ok()) else { break 'page; };
                }
            });
            let value = bind(v, ps);
            quote! {
                'page: {
                    if let [#(#slots),*] = segments.as_slice() {
                        #(#parse)*
                        return ::std::option::Option::Some(#value);
                    }
                }
            }
        });

    // stack(): the pages whose hrefs start this one's, then itself.
    let stacks = pages
        .iter()
        .zip(&variants)
        .zip(&params)
        .map(|((page, v), ps)| {
            let pat = bind(v, ps);
            let mut chain: Vec<usize> = (0..pages.len())
                .filter(|&a| {
                    let a = &pages[a].segments;
                    a.len() < page.segments.len() && a[..] == page.segments[..a.len()]
                })
                .collect();
            chain.sort_by_key(|&a| pages[a].segments.len());
            let me = pages
                .iter()
                .position(|p| std::ptr::eq(p, page))
                .expect("a page");
            // One screen per tabs layout: the last of its tabs.
            let mut later: Vec<usize> = tab_of[me].iter().map(|(g, _)| *g).collect();
            let mut kept = Vec::new();
            for &a in chain.iter().rev() {
                match &tab_of[a] {
                    Some((g, _)) if later.contains(g) => {}
                    Some((g, _)) => {
                        later.push(*g);
                        kept.push(a);
                    }
                    None => kept.push(a),
                }
            }
            kept.reverse();
            let above = kept
                .into_iter()
                .map(|a| (&variants[a], &params[a]))
                .map(|(av, aps)| {
                    if aps.is_empty() {
                        quote!(Route::#av)
                    } else {
                        let fields = aps.iter().map(|(n, _)| quote!(#n: #n.clone()));
                        quote!(Route::#av { #(#fields),* })
                    }
                });
            quote!(#pat => ::std::vec![#(#above,)* self.clone()])
        });

    // Each page's widget, borrowing its params.
    let page_widgets: Vec<TokenStream> = pages
        .iter()
        .zip(&fns)
        .map(|(page, f)| {
            let module = page.module.iter().map(|m| format_ident!("{m}"));
            let path = quote!(#app::#(#module)::*::Page);
            if f.component {
                let setters = f.args.iter().map(|(n, _)| quote!(.#n(#n.clone())));
                quote!(::nilk::Widget::from(#path::new() #(#setters)*))
            } else {
                let clones = f.args.iter().map(|(n, _)| quote!(let #n = #n.clone();));
                let args = f.args.iter().map(|(n, _)| quote!(#n.clone()));
                quote!({
                    #(#clones)*
                    ::nilk::component_fn(move || ::nilk::Widget::from(#path(#(#args),*)))
                })
            }
        })
        .collect();

    let screens = pages
        .iter()
        .zip(&variants)
        .zip(&params)
        .zip(&tab_of)
        .enumerate()
        .map(|(i, (((page, v), ps), tab))| {
            let pat = bind(v, ps);
            let screen = match tab {
                None => page_widgets[i].clone(),
                // The tabs screen, showing this tab.
                Some((g, name)) => {
                    let tabs = tab_layouts[*g];
                    let module = tabs.module.iter().map(|m| format_ident!("{m}"));
                    let siblings = pages
                        .iter()
                        .zip(&tab_of)
                        .zip(&page_widgets)
                        .filter(|((_, t), _)| t.as_ref().is_some_and(|(h, _)| h == g))
                        .map(|((_, t), w)| {
                            let n = &t.as_ref().expect("a tab").1;
                            quote! {
                                (#n, ::std::rc::Rc::new(|| #w) as ::std::rc::Rc<dyn Fn() -> ::nilk::Widget>)
                            }
                        });
                    let g = *g;
                    quote!(::nilk::__private::tab_screen(
                        #app::#(#module)::*::tabs(),
                        ::std::vec![#(#siblings),*],
                        #name,
                        __tabs[#g].clone(),
                    ))
                }
            };
            // Wrapped in the layouts of its folders, innermost first.
            let mut around: Vec<(&LayoutPlan, bool)> = layouts
                .iter()
                .zip(&kinds)
                .filter_map(|(l, k)| match k {
                    LayoutKind::Wrap(component) => Some((l, *component)),
                    LayoutKind::Tabs => None,
                })
                .filter(|(l, _)| !l.dir.is_empty() && within(&page.dir, &l.dir))
                .collect();
            around.sort_by_key(|(l, _)| std::cmp::Reverse(l.dir.len()));
            let mut screen = screen;
            for (layout, component) in around {
                let path = layout_path(layout);
                screen = if component {
                    quote!(::nilk::Widget::from(#path::new().children([#screen])))
                } else {
                    let clones = ps.iter().map(|(n, _)| quote!(let #n = #n.clone();));
                    quote!({
                        #(#clones)*
                        ::nilk::component_fn(move || ::nilk::Widget::from(#path(#screen)))
                    })
                };
            }
            quote!(#pat => #screen)
        });

    // The root layout wraps the whole navigator.
    let router = quote!(__router);
    let wrapped = match layouts.iter().zip(&kinds).find(|(l, _)| l.dir.is_empty()) {
        None | Some((_, LayoutKind::Tabs)) => router,
        Some((layout, LayoutKind::Wrap(true))) => {
            let path = layout_path(layout);
            quote!(::nilk::Widget::from(#path::new().children([#router])))
        }
        Some((layout, LayoutKind::Wrap(false))) => {
            let path = layout_path(layout);
            quote!(::nilk::Widget::from(#path(#router)))
        }
    };
    let tab_count = tab_layouts.len();
    let tab_arms = variants
        .iter()
        .zip(&params)
        .zip(&tab_of)
        .filter_map(|((v, ps), tab)| {
            let (g, name) = tab.as_ref()?;
            let pat = bind(v, ps);
            Some(quote!(#pat => ::std::option::Option::Some((#g, #name))))
        });

    Ok(quote! {
        #[allow(non_snake_case, clippy::module_inception)]
        pub mod #app { #modules }

        /// The app's pages, from its files (`routes!`).
        #[derive(Clone, Debug, PartialEq)]
        pub enum Route { #(#defs),* }

        #[allow(unused_variables, clippy::redundant_clone)]
        impl Route {
            /// The page's href: `/notes/3`.
            pub fn href(&self) -> ::std::string::String {
                match self { #(#hrefs),* }
            }

            /// The page an href (or deep-link URL) is for, if any.
            #[allow(unused_labels)]
            pub fn from_href(href: &str) -> ::std::option::Option<Route> {
                let segments: ::std::vec::Vec<&str> = ::nilk::link_path(href)
                    .split('/')
                    .filter(|s| !s.is_empty())
                    .collect();
                #(#matches)*
                ::std::option::Option::None
            }

            /// The pages a deep link to this page opens: those whose hrefs
            /// begin this one's, then this page.
            pub fn stack(&self) -> ::std::vec::Vec<Route> {
                match self { #(#stacks),* }
            }

            /// The tabs layout this page is a tab of, and its name there.
            #[doc(hidden)]
            pub fn __tab(&self) -> ::std::option::Option<(usize, &'static str)> {
                #[allow(unreachable_patterns)]
                match self {
                    #(#tab_arms,)*
                    _ => ::std::option::Option::None,
                }
            }
        }

        impl ::std::fmt::Display for Route {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&self.href())
            }
        }

        /// The app's pages in a stack, starting at `/`. Opens deep links and
        /// `Link` hrefs.
        #[::nilk::component]
        pub fn Router(
            #[props(default)]
            header: bool,
        ) -> ::nilk::Widget {
            let __tabs: ::std::vec::Vec<::nilk::__private::TabRegistry> =
                ::nilk::use_hook(|| ::std::vec![::std::default::Default::default(); #tab_count]);
            let __links = __tabs.clone();
            let __router = ::nilk::Widget::from(
                ::nilk::Navigator::new()
                    .initial(Route::Index)
                    .header(header)
                    .deep_link(|url: &str| Route::from_href(url).map(|r| r.stack()))
                    // A link to a tab goes back to its tabs and selects it.
                    .open_link(move |nav, route: Route, replace| {
                        if let ::std::option::Option::Some((g, name)) = route.__tab() {
                            let routes = nav.routes();
                            let at = routes
                                .iter()
                                .rposition(|r| r.__tab().is_some_and(|(h, _)| h == g));
                            if let ::std::option::Option::Some(at) = at {
                                for _ in at + 1..routes.len() {
                                    nav.pop();
                                }
                                if __links[g].select(name) {
                                    return;
                                }
                            }
                        }
                        if replace { nav.replace(route) } else { nav.push(route) }
                    })
                    .builder(move |route: &Route| -> ::nilk::Widget {
                        #[allow(unused_variables, clippy::redundant_clone)]
                        match route { #(#screens),* }
                    }),
            );
            #wrapped
        }
    })
}

/// `pub mod notes { #[path = ".."] pub mod index; .. }` for the pages and
/// layouts: `(module path, file)`.
fn module_tree<'a>(
    root: &Path,
    files: impl Iterator<Item = (&'a Vec<String>, &'a String)>,
) -> TokenStream {
    #[derive(Default)]
    struct Node {
        files: Vec<(String, PathBuf)>,
        dirs: BTreeMap<String, Node>,
    }
    let mut tree = Node::default();
    for (module, file) in files {
        let (last, dirs) = module.split_last().expect("a file has a module");
        let mut node = &mut tree;
        for d in dirs {
            node = node.dirs.entry(d.clone()).or_default();
        }
        node.files.push((last.clone(), root.join(file)));
    }
    fn emit(node: &Node) -> TokenStream {
        let files = node.files.iter().map(|(name, path)| {
            let name = format_ident!("{name}");
            let path = path.to_string_lossy();
            quote!(#[path = #path] pub mod #name;)
        });
        let dirs = node.dirs.iter().map(|(name, child)| {
            let name = format_ident!("{name}");
            let inner = emit(child);
            quote!(pub mod #name { #inner })
        });
        quote!(#(#files)* #(#dirs)*)
    }
    emit(&tree)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn shapes(list: &[&str]) -> Vec<(String, String)> {
        plan(&files(list))
            .unwrap()
            .0
            .into_iter()
            .map(|p| (p.variant, p.module.join("::")))
            .collect()
    }

    #[test]
    fn pages_become_variants_and_modules() {
        assert_eq!(
            shapes(&[
                "index.rs",
                "notes/[id].rs",
                "notes/index.rs",
                "notes/new.rs",
                "user-settings.rs",
                "404.rs",
            ]),
            [
                ("Index".into(), "index".into()),
                ("R404".into(), "_404".into()),
                ("Notes".into(), "notes::index".into()),
                ("NotesNew".into(), "notes::new".into()),
                ("NotesId".into(), "notes::param_id".into()),
                ("UserSettings".into(), "user_settings".into()),
            ]
        );
    }

    #[test]
    fn params_are_folders_too() {
        let (pages, _) = plan(&files(&["index.rs", "users/[user]/posts/[post].rs"])).unwrap();
        assert_eq!(pages[1].variant, "UsersUserPostsPost");
        assert_eq!(
            pages[1].segments,
            [
                Segment::Static("users".into()),
                Segment::Param("user".into()),
                Segment::Static("posts".into()),
                Segment::Param("post".into()),
            ]
        );
    }

    #[test]
    fn groups_add_no_segment() {
        assert_eq!(
            shapes(&["(tabs)/index.rs", "(tabs)/settings.rs", "(auth)/sign-in.rs"]),
            [
                ("Index".into(), "group_tabs::index".into()),
                ("Settings".into(), "group_tabs::settings".into()),
                ("SignIn".into(), "group_auth::sign_in".into()),
            ]
        );
    }

    #[test]
    fn layouts_wrap_their_folder() {
        let (pages, layouts) = plan(&files(&[
            "_layout.rs",
            "index.rs",
            "notes/_layout.rs",
            "notes/[id].rs",
            "notes-archive.rs",
        ]))
        .unwrap();
        let dirs: Vec<_> = layouts
            .iter()
            .map(|l| (l.dir.as_str(), l.module.join("::")))
            .collect();
        assert_eq!(
            dirs,
            [("", "layout_".into()), ("notes", "notes::layout_".into())]
        );
        let notes = pages.iter().find(|p| p.variant == "NotesId").unwrap();
        assert!(within(&notes.dir, "notes"));
        let archive = pages.iter().find(|p| p.variant == "NotesArchive").unwrap();
        assert!(!within(&archive.dir, "notes"));
        assert!(!within("notes-archive", "notes"));
        assert!(within("notes/[id]", "notes"));
    }

    /// Runs `routes!` over an app folder made of `files` (path, source).
    fn expand_files(name: &str, files: &[(&str, &str)]) -> Result<(), String> {
        let root = std::env::temp_dir().join(format!("nilk-routes-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, source) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, source).unwrap();
        }
        let out = expand_dir(root.clone(), "src/app", Span::call_site())
            .map(|_| ())
            .map_err(|e| e.to_string());
        std::fs::remove_dir_all(&root).unwrap();
        out
    }

    const PAGE: &str = "pub fn Page() -> Widget { todo!() }";

    fn tabs_app(name: &str, tabs: &str) -> Result<(), String> {
        let layout = format!("pub fn tabs() -> TabLayout {{ {tabs} }}");
        expand_files(
            name,
            &[
                ("(tabs)/_layout.rs", &layout),
                ("(tabs)/index.rs", PAGE),
                ("(tabs)/settings.rs", PAGE),
            ],
        )
    }

    #[test]
    fn tab_names_are_checked_against_the_pages() {
        tabs_app(
            "ok",
            r#"TabLayout::new().tab("index", Tab::new()).tab("settings", Tab::new())"#,
        )
        .unwrap();
        let typo = tabs_app(
            "typo",
            r#"TabLayout::new().tab("index", Tab::new()).tab("setings", Tab::new())"#,
        )
        .unwrap_err();
        assert!(typo.contains("no page `setings.rs`"), "{typo}");
        assert!(typo.contains("its pages are: index, settings"), "{typo}");
        let twice = tabs_app(
            "twice",
            r#"TabLayout::new().tab("index", Tab::new()).tab("index", Tab::new())"#,
        )
        .unwrap_err();
        assert!(twice.contains("given twice"), "{twice}");
        // Through a `let`, and a name that isn't a literal: only literals are
        // checked here.
        tabs_app(
            "let",
            r#"let name = "nowhere"; let l = TabLayout::new().tab("settings", Tab::new()); l.tab(name, Tab::new())"#,
        )
        .unwrap();
        let in_let = tabs_app(
            "let-typo",
            r#"let l = TabLayout::new().tab("nope", Tab::new()); l"#,
        )
        .unwrap_err();
        assert!(in_let.contains("no page `nope.rs`"), "{in_let}");
    }

    fn error(list: &[&str]) -> String {
        plan(&files(list)).unwrap_err()
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(error(&["about.rs"]).contains("no index.rs"));
        assert!(error(&["index.rs", "a/[x].rs", "a/[y].rs"]).contains("match the same hrefs"));
        assert!(error(&["index.rs", "notes.rs", "notes/[id].rs"]).contains("notes/index.rs"));
        assert!(error(&["index.rs", "[...rest].rs"]).contains("catch-all"));
        assert!(error(&["index.rs", "_other.rs"]).contains("_layout.rs"));
        assert!(error(&["index.rs", "(Tabs)/home.rs"]).contains("group names"));
        assert!(error(&["index.rs", "(tabs).rs"]).contains("a group is a folder"));
        assert!(error(&["index.rs", "a/_layout.rs"]).contains("no pages"));
        assert!(error(&["index.rs", "(a)/x.rs", "(b)/x.rs"]).contains("both make Route::X"));
        assert!(error(&["index.rs", "About.rs"]).contains("lowercase"));
        assert!(error(&["index.rs", "[Id].rs"]).contains("identifier"));
        assert!(error(&["index.rs", "a-b.rs", "a_b.rs"]).contains("Route::AB"));
    }
}
