//! Read the public Rust names and their documentation for package generation.
//!
//! The registry owns portable data shapes. The Rust modules own the spelling
//! and location of each operation, including methods with no request of their
//! own, such as `Document::edge`. Read all feature branches on stable Rust.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::{
    Attribute, Expr, FnArg, ImplItem, Item, Lit, Meta, Pat, Signature, TraitItem, Type, UseTree,
    Visibility,
};

#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("{path}: cannot read Rust source: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: cannot parse Rust source: {source}")]
    Parse { path: PathBuf, source: syn::Error },
}

#[derive(Serialize)]
pub(super) struct Method {
    doc: String,
    params: Vec<String>,
}

impl Method {
    fn new(attrs: &[Attribute], signature: &Signature) -> Self {
        let params = signature
            .inputs
            .iter()
            .filter_map(|arg| {
                let FnArg::Typed(arg) = arg else { return None };
                let Pat::Ident(name) = &*arg.pat else {
                    return None;
                };
                Some(name.ident.to_string())
            })
            .collect();
        Self {
            doc: summary(attrs),
            params,
        }
    }
}

fn summary(attrs: &[Attribute]) -> String {
    attrs
        .iter()
        .filter_map(|attr| {
            let Meta::NameValue(meta) = &attr.meta else {
                return None;
            };
            let Expr::Lit(expr) = &meta.value else {
                return None;
            };
            let Lit::Str(text) = &expr.lit else {
                return None;
            };
            meta.path
                .is_ident("doc")
                .then(|| text.value().trim().to_owned())
        })
        .take_while(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn source(path: &Path) -> Result<Vec<Item>, Error> {
    let code = std::fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.into(),
        source,
    })?;
    syn::parse_file(&code)
        .map(|file| file.items)
        .map_err(|source| Error::Parse {
            path: path.into(),
            source,
        })
}

fn exported_names(tree: &UseTree, names: &mut BTreeSet<String>) {
    match tree {
        UseTree::Group(group) => {
            for item in &group.items {
                exported_names(item, names);
            }
        }
        UseTree::Path(path) => exported_names(&path.tree, names),
        UseTree::Name(name) => {
            names.insert(name.ident.to_string());
        }
        UseTree::Rename(name) => {
            names.insert(name.ident.to_string());
        }
        UseTree::Glob(_) => {}
    }
}

fn exports(items: &[Item]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in items {
        if let Item::Use(import) = item
            && matches!(import.vis, Visibility::Public(_))
        {
            exported_names(&import.tree, &mut names);
        }
    }
    names
}

struct Module<'a> {
    name: &'a str,
    exports: BTreeSet<String>,
    root: &'a BTreeSet<String>,
}

impl Module<'_> {
    fn collect(&self, item: &Item, methods: &mut BTreeMap<String, Method>) {
        match item {
            Item::Fn(f)
                if self.exports.contains(&f.sig.ident.to_string())
                    && matches!(f.vis, Visibility::Public(_)) =>
            {
                let name = &f.sig.ident;
                let scope = if self.name == "diff" {
                    "diff".to_owned()
                } else if self.name != "schemars" && self.root.contains(&name.to_string()) {
                    "graaf".to_owned()
                } else {
                    format!("graaf_{}", self.name)
                };
                methods.insert(format!("{scope}::{name}"), Method::new(&f.attrs, &f.sig));
            }
            Item::Impl(block) => {
                let Type::Path(ty) = &*block.self_ty else {
                    return;
                };
                let Some(segment) = ty.path.segments.last() else {
                    return;
                };
                let owner = segment.ident.to_string();
                if !self.exports.contains(&owner) {
                    return;
                }
                let from_str = block
                    .trait_
                    .as_ref()
                    .is_some_and(|(_, path, _)| path.is_ident("FromStr"));
                if self.name == "runtime"
                    && owner == "Schema"
                    && block.trait_.as_ref().is_some_and(|(_, path, _)| {
                        path.segments.last().is_some_and(|s| s.ident == "Display")
                    })
                {
                    methods.insert(
                        "runtime::Schema::to_string".into(),
                        Method {
                            doc: summary(&block.attrs),
                            params: vec![],
                        },
                    );
                }
                if block.trait_.is_some() && !from_str {
                    return;
                }
                let scope = match self.name {
                    "diff" => "diff::",
                    "runtime" => "runtime::",
                    _ => "",
                };
                for member in &block.items {
                    if let ImplItem::Fn(f) = member
                        && (matches!(f.vis, Visibility::Public(_)) || from_str)
                    {
                        methods.insert(
                            format!("{scope}{owner}::{}", f.sig.ident),
                            Method::new(&f.attrs, &f.sig),
                        );
                    }
                }
            }
            Item::Trait(t) if self.exports.contains(&t.ident.to_string()) => {
                for member in &t.items {
                    if let TraitItem::Fn(f) = member {
                        methods.insert(
                            format!("{}::{}", t.ident, f.sig.ident),
                            Method::new(&f.attrs, &f.sig),
                        );
                    }
                }
            }
            Item::Macro(mac) if mac.ident.as_ref().is_some_and(|name| name == "schema_for") => {
                methods.insert(
                    "graaf::schema_for".into(),
                    Method {
                        doc: summary(&mac.attrs),
                        params: vec![],
                    },
                );
            }
            _ => {}
        }
    }
}

pub(super) fn read() -> Result<BTreeMap<String, Method>, Error> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let root = exports(&source(&workspace.join("src/lib.rs"))?);
    let mut methods = BTreeMap::new();
    for name in [
        "core",
        "analysis",
        "contracts",
        "edit",
        "format",
        "runtime",
        "schema",
        "schemars",
        "diff",
        "bindings",
    ] {
        let (dir, root_file) = if name == "runtime" {
            (workspace.join("crates/graaf-format/src/runtime"), "mod.rs")
        } else {
            (workspace.join(format!("crates/graaf-{name}/src")), "lib.rs")
        };
        let items = source(&dir.join(root_file))?;
        let module = Module {
            name,
            exports: exports(&items),
            root: &root,
        };
        for item in &items {
            if let Item::Mod(child) = item
                && !(name == "format" && child.ident == "runtime")
            {
                let path = dir.join(format!("{}.rs", child.ident));
                for member in source(&path)? {
                    module.collect(&member, &mut methods);
                }
            }
        }
    }
    Ok(methods)
}
