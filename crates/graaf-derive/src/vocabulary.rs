use crate::{edge_options::EdgeOptions, expansion::implementation};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::{
    ast::{Container, Data, Style, Variant},
    attr::{RenameRule, TagType},
};
use std::collections::BTreeSet;
use syn::{Error, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vocabulary {
    Nodes,
    Edges,
    Ports,
}

pub(super) fn kinds(c: &Container) -> Result<Tokens> {
    vocabulary(c, Vocabulary::Nodes)
}
pub(super) fn edge_kinds(c: &Container) -> Result<Tokens> {
    vocabulary(c, Vocabulary::Edges)
}
pub(super) fn ports(c: &Container) -> Result<Tokens> {
    vocabulary(c, Vocabulary::Ports)
}

fn vocabulary(c: &Container, vocabulary: Vocabulary) -> Result<Tokens> {
    let Data::Enum(variants) = &c.data else {
        return Err(Error::new_spanned(&c.ident, "expected an enum"));
    };
    if !matches!(c.attrs.tag(), TagType::External) {
        return Err(Error::new_spanned(
            &c.ident,
            "expected an externally tagged enum",
        ));
    }
    let mut items = Vec::new();
    let mut fields = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut arms = Vec::new();
    let mut default = None;
    for variant in variants {
        let legacy = vocabulary == Vocabulary::Ports;
        let unit = matches!(variant.style, Style::Unit);
        let ident = &variant.ident;
        if !included(variant, vocabulary)? {
            if vocabulary == Vocabulary::Edges {
                // A catch-all value could turn a malformed tagged payload into a route.
                arms.push(quote! { Self::#ident(condition) => {
                    let _: &::std::string::String = condition;
                    None
                }, });
            }
            continue;
        }
        let (pattern, payload) = shape(variant)?;
        let (name, field) = variant_names(variant, &mut fields)?;
        let doc = description(variant);
        if vocabulary == Vocabulary::Nodes {
            let positional = crate::positional::argument(variant)?;
            let aliases = variant
                .attrs
                .aliases()
                .iter()
                .filter(|s| s.as_str() != field);
            arms.push(quote!(#pattern => #name,));
            items.push(quote!{ ::graaf::Kind { positional:#positional, name: #name, field: #field, unit: #unit, route_only: false, description:#doc, payload: ::graaf::Payload::#payload, aliases:&[#(#aliases),*] } });
        } else {
            let name = RenameRule::SnakeCase.apply_to_variant(&name);
            if !names.insert(name.clone()) {
                return Err(Error::new_spanned(ident, "duplicate edge name"));
            }
            let EdgeOptions {
                role,
                default: is_default,
                from,
                to,
            } = EdgeOptions::parse(variant, legacy)?;
            let index = items.len();
            if is_default && default.replace(index).is_some() {
                return Err(Error::new_spanned(
                    ident,
                    "only one edge kind can be the default",
                ));
            }
            arms.push(quote!(#pattern => Some(&<Self as ::graaf::EdgeKind>::PORTS[#index]),));
            items.push(quote! { ::graaf::EdgeVariant::new(
                #name, #field, ::graaf::EdgeRole::#role, ::graaf::Payload::#payload, &[#(#from),*], &[#(#to),*]
            ).described(#doc) });
        }
    }
    if vocabulary == Vocabulary::Edges && items.len() < variants.len() && default.is_none() {
        return Err(Error::new_spanned(
            &c.ident,
            "an untagged route needs a default for plain arrows",
        ));
    }
    let skipped = arms.len() < variants.len();
    if vocabulary == Vocabulary::Nodes {
        let fallback = skipped.then(|| quote!(_ => "",));
        Ok(implementation(
            c,
            &quote!(::graaf::NodeKind),
            &quote! {
                const KINDS: &'static [::graaf::Kind] = &[#(#items),*];
                fn kind_name(&self) -> &'static str { match self { #(#arms)* #fallback } }
            },
        ))
    } else {
        let fallback = skipped.then(|| quote!(_ => None,));
        let custom = vocabulary == Vocabulary::Edges && items.len() < variants.len();
        let default = default.map(|i| quote!(const DEFAULT: Option<&'static ::graaf::EdgeVariant> = Some(&<Self as ::graaf::EdgeKind>::PORTS[#i]);));
        Ok(implementation(
            c,
            &quote!(::graaf::EdgeKind),
            &quote! {
                const ALLOWS_CUSTOM: bool = #custom;
                const PORTS: &'static [::graaf::EdgeVariant] = &[#(#items),*];
                #default
                fn variant(&self) -> Option<&'static ::graaf::EdgeVariant> { match self { #(#arms)* #fallback } }
            },
        ))
    }
}

fn description(variant: &Variant<'_>) -> Tokens {
    let doc = variant
        .original
        .attrs
        .iter()
        .filter_map(|attr| {
            if attr.path().is_ident("doc")
                && let syn::Meta::NameValue(pair) = &attr.meta
                && let syn::Expr::Lit(expr) = &pair.value
                && let syn::Lit::Str(line) = &expr.lit
            {
                return Some(line.value().trim().to_owned());
            }
            None
        })
        .collect::<Vec<_>>()
        .join("\n");
    if doc.is_empty() {
        quote!(None)
    } else {
        quote!(Some(#doc))
    }
}

fn variant_names<'a>(
    variant: &'a Variant<'_>,
    inputs: &mut BTreeSet<&'a str>,
) -> Result<(String, &'a str)> {
    let attr = &variant.attrs;
    let ident = &variant.ident;
    let field = attr.name().serialize_name();
    if field != attr.name().deserialize_name() && !attr.aliases().contains(field) {
        return Err(Error::new_spanned(
            ident,
            "serialized variant needs a matching name or alias on input",
        ));
    }
    for input in attr.aliases() {
        if !inputs.insert(input) {
            return Err(Error::new_spanned(
                ident,
                format!("duplicate input name '{input}'"),
            ));
        }
    }
    let name = ident.to_string();
    if !name.is_ascii() || !name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
        return Err(Error::new_spanned(
            ident,
            "use an ASCII variant starting with an uppercase letter",
        ));
    }
    Ok((name, field))
}

fn shape(variant: &Variant) -> Result<(Tokens, Tokens)> {
    let ident = &variant.ident;
    match variant.style {
        Style::Unit if !variant.attrs.untagged() => Ok((quote!(Self::#ident), quote!(Unit))),
        Style::Newtype if !variant.attrs.untagged() => {
            Ok((quote!(Self::#ident(..)), quote!(Newtype)))
        }
        Style::Struct if !variant.attrs.untagged() => {
            Ok((quote!(Self::#ident{..}), quote!(Record)))
        }
        _ => Err(Error::new_spanned(
            ident,
            "expected an externally tagged unit, newtype or record",
        )),
    }
}

fn included(variant: &Variant, vocabulary: Vocabulary) -> Result<bool> {
    let attr = &variant.attrs;
    let legacy = vocabulary == Vocabulary::Ports;
    let unit = matches!(variant.style, Style::Unit);
    let ident = &variant.ident;
    let skip = attr.skip_serializing() || attr.skip_deserializing() || (legacy && !unit);
    if skip || vocabulary == Vocabulary::Nodes {
        if let Some(a) = variant
            .original
            .attrs
            .iter()
            .find(|a| a.path().is_ident("graaf"))
        {
            return Err(Error::new_spanned(a, "expected a named edge variant"));
        }
        if skip {
            if vocabulary == Vocabulary::Edges {
                return Err(Error::new_spanned(
                    ident,
                    "an edge kind must support both reading and writing",
                ));
            }
            return Ok(false);
        }
    }
    if attr.untagged() && vocabulary == Vocabulary::Edges {
        // A host may encode custom routes in the ordinary edge record.
        EdgeOptions::parse(variant, false)?;
        return Ok(false);
    }
    Ok(true)
}
