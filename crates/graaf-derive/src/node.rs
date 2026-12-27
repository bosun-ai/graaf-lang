use crate::{expansion::implementation, roles::Roles};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::ast::Container;
use syn::Result;

pub(super) fn node(c: &Container) -> Result<Tokens> {
    let fields = Roles::new(c, &["kind", "id", "requires"])?;
    let id = fields.require("id")?;
    let member = &id.member;
    let key = id.attrs.name().serialize_name();
    let kind = fields.require("kind")?;
    let ty = kind.ty;
    let action_member = &kind.member;
    let name = kind.attrs.name().serialize_name();
    let action = if kind.attrs.flatten() {
        quote!(None)
    } else {
        quote!(Some(#name))
    };
    let requires = fields.get("requires").map(|field| {
        let key = field.attrs.name().serialize_name();
        let member = &field.member;
        quote! {
            const REQUIRES: Option<&'static str> = Some(#key);
            fn requirements(&self) -> &[::graaf::Requirement] {
                self.#member.as_ref().map_or(&[], ::std::convert::AsRef::as_ref)
            }
            fn requirement(&self) -> Option<&::graaf::Requirement> {
                match <Self as ::graaf::Node>::requirements(self) {
                    [one] => Some(one),
                    _ => None,
                }
            }
        }
    });
    Ok(implementation(
        c,
        &quote!(::graaf::Node),
        &quote! {
            const ID: &'static str = #key;
            const ACTION: Option<&'static str> = #action;
            const KINDS: &'static [::graaf::Kind] = <#ty as ::graaf::NodeKind>::KINDS;
            fn kind_name(&self) -> &'static str { <#ty as ::graaf::NodeKind>::kind_name(&self.#action_member) }
            #requires
            fn id(&self) -> &str { self.#member.as_ref() }
        },
    ))
}
