use crate::{expansion::implementation, roles::Roles};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::ast::Container;
use syn::Result;

pub(super) fn edge(c: &Container) -> Result<Tokens> {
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
        let member = &field.member;
        quote! {
            const PORT: Option<&'static str> = Some(#key);
            const DEFAULT_PORT: Option<&'static str> = <#ty as ::graaf::Ports>::DEFAULT_PORT;
            fn port(&self) -> Option<&'static str> { <#ty as ::graaf::Ports>::port(&self.#member) }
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
