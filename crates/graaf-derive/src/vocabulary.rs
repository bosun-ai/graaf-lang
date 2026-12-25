use crate::expansion::implementation;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::{
    ast::{Container, Data, Style, Variant},
    attr::{RenameRule, TagType},
};
use syn::{Error, Result};

pub(super) fn kinds(c: &Container) -> Result<Tokens> {
    vocabulary(c, false)
}

pub(super) fn ports(c: &Container) -> Result<Tokens> {
    vocabulary(c, true)
}

fn vocabulary(c: &Container, ports: bool) -> Result<Tokens> {
    let Data::Enum(variants) = &c.data else {
        return Err(Error::new_spanned(&c.ident, "expected an enum"));
    };
    if !matches!(c.attrs.tag(), TagType::External) {
        return Err(Error::new_spanned(
            &c.ident,
            "expected an externally tagged enum",
        ));
    }
    let mut kinds = Vec::new();
    let mut fields = std::collections::BTreeSet::new();
    let mut arms = Vec::new();
    let mut default = None;
    for variant in variants {
        let role = port_role(variant, ports, default.is_some())?;
        let route_only = role == PortRole::RouteOnly;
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
        if field != attr.name().deserialize_name() && !attr.aliases().contains(field) {
            return Err(Error::new_spanned(
                &variant.ident,
                "serialized variant needs a matching name or alias on input",
            ));
        }
        if !fields.insert(field) {
            return Err(Error::new_spanned(
                &variant.ident,
                "duplicate serialized variant name",
            ));
        }
        let mut name = variant.ident.to_string();
        if !name.is_ascii() || !name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
            return Err(Error::new_spanned(
                &variant.ident,
                "use an ASCII variant starting with an uppercase letter",
            ));
        }
        if ports {
            name = RenameRule::SnakeCase.apply_to_variant(&name);
            let ident = &variant.ident;
            arms.push(quote!(Self::#ident => Some(#name),));
            if role == PortRole::Default {
                default = Some(name.clone());
            }
        }
        kinds.push(quote! { ::graaf::Kind { name: #name, field: #field, unit: #unit, route_only: #route_only } });
    }
    let access = ports.then(|| {
        let fallback = (arms.len() < variants.len()).then(|| quote!(_ => None,));
        let default =
            default.map(|name| quote!(const DEFAULT_PORT: Option<&'static str> = Some(#name);));
        quote! {
            #default
            fn port(&self) -> Option<&'static str> {
                match self { #(#arms)* #fallback }
            }
        }
    });
    let (interface, items) = if ports {
        (quote!(::graaf::Ports), quote!(PORTS))
    } else {
        (quote!(::graaf::NodeKind), quote!(KINDS))
    };
    Ok(implementation(
        c,
        &interface,
        &quote! {
            #access
            const #items: &'static [::graaf::Kind] = &[#(#kinds),*];
        },
    ))
}

#[derive(PartialEq, Eq)]
enum PortRole {
    Named,
    Default,
    RouteOnly,
}

fn port_role(variant: &Variant, ports: bool, already_set: bool) -> Result<PortRole> {
    let mut role = PortRole::Named;
    for attr in variant
        .original
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("graaf"))
    {
        attr.parse_nested_meta(|meta| {
            if !ports
                || !matches!(variant.style, Style::Unit)
                || variant.attrs.skip_serializing()
                || variant.attrs.skip_deserializing()
            {
                return Err(meta.error("expected a named port"));
            }
            if role != PortRole::Named {
                return Err(meta.error("each port has only one role"));
            }
            role = if meta.path.is_ident("route_only") {
                PortRole::RouteOnly
            } else if meta.path.is_ident("default") {
                if already_set {
                    return Err(meta.error("only one port can be the default"));
                }
                PortRole::Default
            } else {
                return Err(meta.error("expected default or route_only"));
            };
            Ok(())
        })?;
    }
    Ok(role)
}
