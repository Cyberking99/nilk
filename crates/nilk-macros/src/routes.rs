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
//! editing one rebuilds; adding one is seen at the next rebuild.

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
}

/// Plans the pages for `files`, the `.rs` files below the app folder as
/// `/`-separated relative paths. Errors name the file.
pub fn plan(files: &[String]) -> Result<Vec<PagePlan>, String> {
    let mut pages = Vec::new();
    for file in files {
        let parts: Vec<&str> = file.split('/').collect();
        let (dirs, last) = parts.split_at(parts.len() - 1);
        let stem = last[0]
            .strip_suffix(".rs")
            .ok_or_else(|| format!("{file}: pages are .rs files"))?;
        let mut segments = Vec::new();
        let mut module = Vec::new();
        for (i, &part) in dirs.iter().chain([&stem]).enumerate() {
            if i == dirs.len() && part == "index" {
                module.push("index".to_string());
                continue;
            }
            let (segment, name) = segment(part).map_err(|e| format!("{file}: {e}"))?;
            segments.push(segment);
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
        });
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
    Ok(pages)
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

/// A file or folder name as a segment, and its module name.
fn segment(part: &str) -> Result<(Segment, String), String> {
    if let Some(inner) = part.strip_prefix('[').and_then(|p| p.strip_suffix(']')) {
        if inner.starts_with("...") {
            return Err(format!("`{part}`: catch-all routes aren't supported yet"));
        }
        if !is_ident(inner) {
            return Err(format!(
                "`{part}`: a param's name must be a Rust identifier, like `[id]`"
            ));
        }
        return Ok((Segment::Param(inner.into()), format!("param_{inner}")));
    }
    if part.starts_with('_') || part.starts_with('(') {
        return Err(format!(
            "`{part}`: names starting with `_` or `(` are kept for layouts and groups, which aren't supported yet"
        ));
    }
    if part.is_empty()
        || !part
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(format!(
            "`{part}`: use lowercase letters, digits, `-` and `_` in page names"
        ));
    }
    let mut module = part.replace('-', "_");
    if module.starts_with(|c: char| c.is_ascii_digit()) {
        module.insert(0, '_');
    }
    Ok((Segment::Static(part.into()), module))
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
    let root = PathBuf::from(manifest).join(&rel);
    let mut files = Vec::new();
    walk(&root, "", &mut files)
        .map_err(|e| err(format!("routes!: can't read {}: {e}", root.display())))?;
    let pages = plan(&files).map_err(|e| err(format!("routes! in {rel}: {e}")))?;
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
    let modules = module_tree(&root, &pages);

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
            let above = pages
                .iter()
                .zip(&variants)
                .zip(&params)
                .filter(|((a, _), _)| {
                    a.segments.len() < page.segments.len()
                        && a.segments[..] == page.segments[..a.segments.len()]
                })
                .map(|((_, av), aps)| {
                    if aps.is_empty() {
                        quote!(Route::#av)
                    } else {
                        let fields = aps.iter().map(|(n, _)| quote!(#n: #n.clone()));
                        quote!(Route::#av { #(#fields),* })
                    }
                });
            quote!(#pat => ::std::vec![#(#above,)* self.clone()])
        });

    let screens = pages
        .iter()
        .zip(&variants)
        .zip(&params)
        .zip(&fns)
        .map(|(((page, v), ps), f)| {
            let pat = bind(v, ps);
            let module = page.module.iter().map(|m| format_ident!("{m}"));
            let path = quote!(#app::#(#module)::*::Page);
            let screen = if f.component {
                let setters = f.args.iter().map(|(n, _)| quote!(.#n(#n.clone())));
                quote!(::nilk::Widget::from(#path::new() #(#setters)*))
            } else {
                let clones = f.args.iter().map(|(n, _)| quote!(let #n = #n.clone();));
                let args = f.args.iter().map(|(n, _)| quote!(#n.clone()));
                quote!({
                    #(#clones)*
                    ::nilk::component_fn(move || ::nilk::Widget::from(#path(#(#args),*)))
                })
            };
            quote!(#pat => #screen)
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
            ::nilk::Widget::from(
                ::nilk::Navigator::new()
                    .initial(Route::Index)
                    .header(header)
                    .deep_link(|url: &str| Route::from_href(url).map(|r| r.stack()))
                    .builder(|route: &Route| -> ::nilk::Widget {
                        #[allow(unused_variables, clippy::redundant_clone)]
                        match route { #(#screens),* }
                    }),
            )
        }
    })
}

/// `pub mod notes { #[path = ".."] pub mod index; .. }` for the pages.
fn module_tree(root: &Path, pages: &[PagePlan]) -> TokenStream {
    #[derive(Default)]
    struct Node {
        files: Vec<(String, PathBuf)>,
        dirs: BTreeMap<String, Node>,
    }
    let mut tree = Node::default();
    for page in pages {
        let (last, dirs) = page.module.split_last().expect("a page has a module");
        let mut node = &mut tree;
        for d in dirs {
            node = node.dirs.entry(d.clone()).or_default();
        }
        node.files.push((last.clone(), root.join(&page.file)));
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
        let pages = plan(&files(&["index.rs", "users/[user]/posts/[post].rs"])).unwrap();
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

    fn error(list: &[&str]) -> String {
        plan(&files(list)).unwrap_err()
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(error(&["about.rs"]).contains("no index.rs"));
        assert!(error(&["index.rs", "a/[x].rs", "a/[y].rs"]).contains("match the same hrefs"));
        assert!(error(&["index.rs", "notes.rs", "notes/[id].rs"]).contains("notes/index.rs"));
        assert!(error(&["index.rs", "[...rest].rs"]).contains("catch-all"));
        assert!(error(&["index.rs", "_layout.rs"]).contains("layouts"));
        assert!(error(&["index.rs", "(tabs)/home.rs"]).contains("groups"));
        assert!(error(&["index.rs", "About.rs"]).contains("lowercase"));
        assert!(error(&["index.rs", "[Id].rs"]).contains("identifier"));
        assert!(error(&["index.rs", "a-b.rs", "a_b.rs"]).contains("Route::AB"));
    }
}
