//! Derives for Graaf's typed graph contract. Serde owns field and variant names.
use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::{
    Ctxt, Derive,
    ast::{Container, Data, Field, Style},
    attr::RenameRule,
};
use syn::{DeriveInput, Error, Ident, LitStr, Result, Token, Type, parse_macro_input};

macro_rules! derive {
    ($name:ident, $function:ident, $builder:expr) => {
        #[proc_macro_derive($name, attributes(graaf, serde))]
        pub fn $function(input: TokenStream) -> TokenStream {
            let item = parse_macro_input!(input as DeriveInput);
            expand(&item, $builder)
                .unwrap_or_else(Error::into_compile_error)
                .into()
        }
    };
}

derive!(GraphSchema, graph_schema, graph);
derive!(Node, derive_node, node);
derive!(Edge, derive_edge, edge);
derive!(NodeKind, node_kind, |c| vocabulary(c, false));
derive!(Ports, derive_ports, |c| vocabulary(c, true));

fn expand(item: &DeriveInput, build: fn(&Container) -> Result<Tokens>) -> Result<Tokens> {
    let cx = Ctxt::new();
    let parsed = Container::from_ast(&cx, item, Derive::Serialize);
    cx.check()?;
    let container = parsed.ok_or_else(|| Error::new_spanned(item, "unsupported type"))?;
    build(&container)
}

fn implementation(c: &Container, interface: &Tokens, body: &Tokens) -> Tokens {
    let name = &c.ident;
    let (params, args, clause) = c.generics.split_for_impl();
    quote! { impl #params #interface for #name #args #clause { #body } }
}

fn vocabulary(c: &Container, ports: bool) -> Result<Tokens> {
    let Data::Enum(variants) = &c.data else {
        return Err(Error::new_spanned(&c.ident, "expected an enum"));
    };
    let mut kinds = Vec::new();
    for variant in variants {
        let attr = &variant.attrs;
        if attr.skip_serializing() || attr.skip_deserializing() {
            continue;
        }
        let unit = matches!(variant.style, Style::Unit);
        if ports && !unit {
            continue;
        }
        if attr.untagged() || matches!(variant.style, Style::Tuple) {
            return Err(Error::new_spanned(
                &variant.ident,
                "expected an externally tagged unit, newtype or record",
            ));
        }
        let field = attr.name().serialize_name();
        let mut name = variant.ident.to_string();
        if ports {
            name = RenameRule::SnakeCase.apply_to_variant(&name);
        }
        kinds.push(quote! { ::graaf::Kind { name: #name, field: #field, unit: #unit } });
    }
    let (interface, items) = if ports {
        (quote!(::graaf::Ports), quote!(PORTS))
    } else {
        (quote!(::graaf::NodeKind), quote!(KINDS))
    };
    Ok(implementation(
        c,
        &interface,
        &quote! {
            const #items: &'static [::graaf::Kind] = &[#(#kinds),*];
        },
    ))
}

type Role<'a> = (&'a Field<'a>, Option<(Ident, Type)>);

struct Roles<'a> {
    container: &'a Container<'a>,
    fields: std::collections::BTreeMap<String, Role<'a>>,
}

impl<'a> Roles<'a> {
    fn new(container: &'a Container, allowed: &[&str]) -> Result<Self> {
        let Data::Struct(Style::Struct, fields) = &container.data else {
            return Err(Error::new_spanned(
                &container.ident,
                "expected a struct with named fields",
            ));
        };
        let mut roles = Self {
            container,
            fields: std::collections::BTreeMap::new(),
        };
        for field in fields {
            for attr in field
                .original
                .attrs
                .iter()
                .filter(|a| a.path().is_ident("graaf"))
            {
                attr.parse_nested_meta(|meta| {
                    let role = meta.path.require_ident()?.to_string();
                    if !allowed.contains(&role.as_str()) {
                        return Err(meta.error("unexpected graph role"));
                    }
                    let nested = if role == "nodes" && meta.input.peek(syn::token::Paren) {
                        let group;
                        syn::parenthesized!(group in meta.input);
                        let member = group.parse()?;
                        group.parse::<Token![:]>()?;
                        Some((member, group.parse()?))
                    } else {
                        None
                    };
                    if roles.fields.insert(role, (field, nested)).is_some() {
                        return Err(meta.error("duplicate graph role"));
                    }
                    Ok(())
                })?;
            }
        }
        Ok(roles)
    }

    fn get(&self, role: &str) -> Option<&'a Field<'a>> {
        self.fields.get(role).map(|p| p.0)
    }

    fn require(&self, role: &str) -> Result<&'a Field<'a>> {
        self.get(role).ok_or_else(|| {
            Error::new_spanned(
                &self.container.ident,
                format!("missing #[graaf({role})] field"),
            )
        })
    }
}

fn node(c: &Container) -> Result<Tokens> {
    let fields = Roles::new(c, &["kind", "id"])?;
    let id = fields.require("id")?;
    let member = &id.member;
    let key = id.attrs.name().serialize_name();
    let kind = fields.require("kind")?;
    let ty = kind.ty;
    let name = kind.attrs.name().serialize_name();
    let action = if kind.attrs.flatten() {
        quote!(None)
    } else {
        quote!(Some(#name))
    };
    Ok(implementation(
        c,
        &quote!(::graaf::Node),
        &quote! {
            const ID: &'static str = #key;
            const ACTION: Option<&'static str> = #action;
            const KINDS: &'static [::graaf::Kind] = <#ty as ::graaf::NodeKind>::KINDS;
            fn id(&self) -> &str { self.#member.as_ref() }
        },
    ))
}

fn edge(c: &Container) -> Result<Tokens> {
    let fields = Roles::new(c, &["from", "to", "ports"])?;
    let from = fields.require("from")?;
    let to = fields.require("to")?;
    let source = &from.member;
    let target = &to.member;
    let left = from.attrs.name().serialize_name();
    let right = to.attrs.name().serialize_name();
    let ports = fields.get("ports").map(|field| {
        let key = field.attrs.name().serialize_name();
        let ty = field.ty;
        quote! {
            const PORT: Option<&'static str> = Some(#key);
            const PORTS: &'static [::graaf::Kind] = <#ty as ::graaf::Ports>::PORTS;
        }
    });
    Ok(implementation(
        c,
        &quote!(::graaf::Edge),
        &quote! {
            const FROM: &'static str = #left;
            const TO: &'static str = #right;
            #ports
            fn source_id(&self) -> &str { self.#source.as_ref() }
            fn target_id(&self) -> &str { self.#target.as_ref() }
        },
    ))
}

fn graph(c: &Container) -> Result<Tokens> {
    let mut header = Vec::new();
    let mut footer = Vec::new();
    let mut parameters = Vec::new();
    let mut name = c.ident.to_string();
    let mut reachable = false;
    let mut acyclic = false;
    let mut unique = false;
    for attr in c
        .original
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("graaf"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("name") {
                name = meta.value()?.parse::<LitStr>()?.value();
                return Ok(());
            }
            if !meta.path.is_ident("require") {
                let fields = match meta.path.require_ident()?.to_string().as_str() {
                    "header" => &mut header,
                    "footer" => &mut footer,
                    "parameters" => &mut parameters,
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
                    "reachable" => reachable = true,
                    "acyclic" => acyclic = true,
                    "unique_edges" => unique = true,
                    _ => return Err(rule.error("unknown graph requirement")),
                }
                Ok(())
            })
        })?;
    }
    if header.iter().any(|key| footer.contains(key)) {
        return Err(Error::new_spanned(&c.ident, "header and footer overlap"));
    }
    let fields = Roles::new(c, &["entry", "nodes", "edges"])?;
    let nodes = fields.require("nodes")?;
    let edges = fields.require("edges")?;
    let left = &nodes.member;
    let right = &edges.member;
    let node_ty = nodes.ty;
    let edge_ty = edges.ty;
    let (node, node_key, access) = if let Some((member, ty)) = &fields.fields["nodes"].1 {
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
    Ok(implementation(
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
                rules: ::graaf::Rules { reachable: #reachable, acyclic: #acyclic, unique_edges: #unique }
            };
            fn entry(&self) -> Option<&str> { #entry }
            fn nodes(&self) -> &[Self::Node] { #access }
            fn edges(&self) -> &[Self::Edge] { &self.#right }
        },
    ))
}
