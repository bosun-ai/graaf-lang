use crate::{expansion::implementation, roles::Roles};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::ast::Container;
use syn::{Error, LitStr, Result};

#[derive(Default)]
struct Options {
    name: String,
    header: Vec<String>,
    footer: Vec<String>,
    parameters: Vec<String>,
    reachable: bool,
    acyclic: bool,
    unique: bool,
    check: Option<syn::Path>,
    identity: Option<syn::Path>,
    outcomes: Option<syn::Path>,
}

fn options(c: &Container) -> Result<Options> {
    let mut options = Options {
        name: c.ident.to_string(),
        ..Options::default()
    };
    for attr in c
        .original
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("graaf"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("edge_key") {
                if options.identity.is_some() {
                    return Err(meta.error("duplicate edge key"));
                }
                options.identity = Some(meta.value()?.parse()?);
                return Ok(());
            }
            if meta.path.is_ident("outcomes") {
                if options.outcomes.is_some() {
                    return Err(meta.error("duplicate outcome rule"));
                }
                options.outcomes = Some(meta.value()?.parse()?);
                return Ok(());
            }
            if meta.path.is_ident("check_edge") {
                if options.check.is_some() {
                    return Err(meta.error("duplicate edge rule"));
                }
                options.check = Some(meta.value()?.parse()?);
                return Ok(());
            }
            if meta.path.is_ident("name") {
                let name = meta.value()?.parse::<LitStr>()?.value();
                if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                {
                    return Err(meta.error("expected a graph type identifier"));
                }
                options.name = name;
                return Ok(());
            }
            if !meta.path.is_ident("require") {
                let fields = match meta.path.require_ident()?.to_string().as_str() {
                    "header" => &mut options.header,
                    "footer" => &mut options.footer,
                    "parameters" => &mut options.parameters,
                    _ => return Err(meta.error("unknown graph option")),
                };
                return meta.parse_nested_meta(|item| {
                    let field = item.path.require_ident()?.to_string();
                    if fields.contains(&field) {
                        return Err(item.error("duplicate graph field"));
                    }
                    fields.push(field);
                    Ok(())
                });
            }
            meta.parse_nested_meta(|rule| {
                match rule.path.require_ident()?.to_string().as_str() {
                    "reachable" => options.reachable = true,
                    "acyclic" => options.acyclic = true,
                    "unique_edges" => options.unique = true,
                    _ => return Err(rule.error("unknown graph requirement")),
                }
                Ok(())
            })
        })?;
    }
    if options
        .header
        .iter()
        .any(|key| options.footer.contains(key))
    {
        return Err(Error::new_spanned(&c.ident, "header and footer overlap"));
    }
    if options.unique && options.identity.is_some() {
        return Err(Error::new_spanned(
            &c.ident,
            "choose unique_edges or edge_key",
        ));
    }
    Ok(options)
}

pub(super) fn graph(c: &Container) -> Result<Tokens> {
    let Options {
        name,
        header,
        footer,
        parameters,
        reachable,
        acyclic,
        unique,
        identity,
        check,
        outcomes,
    } = options(c)?;
    let (key_name, get_key) = identity.map_or_else(
        || (quote!(None), Tokens::new()),
        |path| {
            (
                quote!(Some(stringify!(#path))),
                quote! {
                    fn edge_key(edge:&Self::Edge) -> impl ::std::cmp::Eq + ::std::hash::Hash {
                        #path(edge)
                    }
                },
            )
        },
    );
    let (outcome_rule, predict) = outcome_handler(outcomes.as_ref());
    let (edge_rule, check_edge) = edge_handler(check.as_ref());
    let fields = Roles::new(c, &["entry", "nodes", "edges"])?;
    let nodes = fields.require("nodes")?;
    let edges = fields.require("edges")?;
    let left = &nodes.member;
    let right = &edges.member;
    let node_ty = nodes.ty;
    let edge_ty = edges.ty;
    let (node, node_key, access) = if let Some((member, ty)) = fields.nested_nodes() {
        (quote!(#ty), member.to_string(), quote!(&self.#left.#member))
    } else {
        (
            quote!(<#node_ty as IntoIterator>::Item),
            nodes.attrs.name().serialize_name().to_owned(),
            quote!(&self.#left),
        )
    };
    let edge_key = edges.attrs.name().serialize_name();
    let (entry_key, entry) = if let Some(field) = fields.get("entry") {
        let key = field.attrs.name().serialize_name();
        let member = &field.member;
        (quote!(Some(#key)), quote!(Some(self.#member.as_ref())))
    } else if reachable {
        return Err(Error::new_spanned(
            &c.ident,
            "reachable requires #[graaf(entry)]",
        ));
    } else {
        (quote!(None), quote!(None))
    };
    let generated = implementation(
        c,
        &quote!(::graaf::GraphSchema),
        &quote! {
            type Node = #node;
            type Edge = <#edge_ty as IntoIterator>::Item;
            const SCHEMA: ::graaf::Schema = ::graaf::Schema {
                header: &[#(#header),*], footer: &[#(#footer),*], parameters: &[#(#parameters),*],
                name: #name, entry: #entry_key, nodes: #node_key, edges: #edge_key,
                id: <Self::Node as ::graaf::Node>::ID,
                action: <Self::Node as ::graaf::Node>::ACTION,
                kinds: <Self::Node as ::graaf::Node>::KINDS,
                from: <Self::Edge as ::graaf::Edge>::FROM,
                to: <Self::Edge as ::graaf::Edge>::TO,
                port: <Self::Edge as ::graaf::Edge>::PORT,
                ports: <Self::Edge as ::graaf::Edge>::PORTS,
                allows_custom: <Self::Edge as ::graaf::Edge>::ALLOWS_CUSTOM,
                kind_required: <Self::Edge as ::graaf::Edge>::KIND_REQUIRED,
                implicit: <Self::Edge as ::graaf::Edge>::IMPLICIT,
                requires: <Self::Node as ::graaf::Node>::REQUIRES,
                default_port: <Self::Edge as ::graaf::Edge>::DEFAULT_PORT,
                rules: ::graaf::Rules { reachable: #reachable, acyclic: #acyclic, unique_edges: #unique, edge_key: #key_name, edge_rule: #edge_rule, outcome_rule: #outcome_rule }
            }.check_kinds();
            #get_key
            #predict
            #check_edge
            fn entry(&self) -> Option<&str> { #entry }
            fn nodes(&self) -> &[Self::Node] { #access }
            fn edges(&self) -> &[Self::Edge] { &self.#right }
        },
    );
    let ident = &c.ident;
    let check = c.generics.params.is_empty().then(|| {
        quote! {
            const _: () = { let _ = <#ident as ::graaf::GraphSchema>::SCHEMA; };
        }
    });
    Ok(quote!(#generated #check))
}

fn outcome_handler(outcomes: Option<&syn::Path>) -> (Tokens, Tokens) {
    if let Some(handler) = outcomes {
        (
            quote!(Some(stringify!(#handler))),
            quote! {
                fn outcomes(&self) -> ::std::result::Result<::std::vec::Vec<::graaf::Outcomes>, ::graaf::Violation> {
                    #handler(self)
                }
            },
        )
    } else {
        (quote!(None), Tokens::new())
    }
}
fn edge_handler(check: Option<&syn::Path>) -> (Tokens, Tokens) {
    if let Some(handler) = check {
        (
            quote!(Some(stringify!(#handler))),
            quote! {
                fn check_edge(index: usize, from: &Self::Node, edge: &Self::Edge, to: &Self::Node) -> ::std::result::Result<(), ::graaf::Violation> {
                    #handler(from, edge, to).map_err(|why: ::graaf::Violation| {
                        why.under(format!("{}[{}]",Self::SCHEMA.edges,index))
                    })
                }
            },
        )
    } else {
        (quote!(None), Tokens::new())
    }
}
