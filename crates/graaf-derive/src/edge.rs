use crate::{expansion::implementation, roles::Roles};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::ast::Container;
use syn::{Error, Result};

pub(super) fn edge(c: &Container) -> Result<Tokens> {
    let fields = Roles::new(c, &["from", "to", "ports", "kind"])?;
    let from = fields.require("from")?;
    let to = fields.require("to")?;
    let source = &from.member;
    let target = &to.member;
    let left = from.attrs.name().serialize_name();
    let right = to.attrs.name().serialize_name();
    let kind = fields.get("kind");
    let typed = kind.is_some();
    if typed && fields.get("ports").is_some() {
        return Err(Error::new_spanned(
            &c.ident,
            "only one edge kind or ports field is allowed",
        ));
    }
    let field = kind.or_else(|| fields.get("ports"));
    if field.is_some_and(|f| f.attrs.flatten()) {
        return Err(Error::new_spanned(
            &c.ident,
            "edge kind requires a named field",
        ));
    }
    let ports = field.map(|field| {
        let key = field.attrs.name().serialize_name();
        let ty = field.ty;
        let member = &field.member;
        quote! {
            const PORT: Option<&'static str> = Some(#key);
            const DEFAULT_PORT: Option<&'static str> = <#ty as ::graaf::EdgeKind>::DEFAULT_PORT;
            const ALLOWS_CUSTOM: bool = <#ty as ::graaf::EdgeKind>::ALLOWS_CUSTOM;
            const PORTS: &'static [::graaf::EdgeVariant] = <#ty as ::graaf::EdgeKind>::PORTS;
            const KIND_REQUIRED: bool = #typed && <Self as ::graaf::Edge>::DEFAULT_PORT.is_none();
            const IMPLICIT: Option<&'static ::graaf::EdgeVariant> =
                if #typed && !<#ty as ::graaf::EdgeKind>::OPTIONAL { <#ty as ::graaf::EdgeKind>::DEFAULT } else { None };
            fn variant(&self) -> Option<&'static ::graaf::EdgeVariant> { <#ty as ::graaf::EdgeKind>::variant(&self.#member) }
            fn missing_kind(&self) -> bool { #typed && <#ty as ::graaf::EdgeKind>::missing(&self.#member) }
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
