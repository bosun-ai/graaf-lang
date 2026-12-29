use crate::{expansion::implementation, roles::Roles};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::ast::{Container, Data};
use std::collections::BTreeSet;
use syn::{Error, Result};

pub(super) fn field(c: &Container) -> Result<Tokens> {
    let roles = Roles::new(c, &["ty", "required", "default"])?;
    let ty = roles.require("ty")?;
    let required = roles.require("required")?;
    let default = roles.require("default")?;
    // Serde accepts aliases when decoding a record. Each input key must
    // identify one member, including keys supplied through `with`.
    let mut names = BTreeSet::new();
    if let Data::Struct(_, members) = &c.data {
        for field in members {
            if field.attrs.flatten() || field.attrs.skip_deserializing() {
                continue;
            }
            for input in field.attrs.aliases() {
                if !names.insert(input) {
                    return Err(Error::new_spanned(
                        &field.member,
                        format!("duplicate field input name '{input}'"),
                    ));
                }
            }
        }
    }
    let mut aliases = Vec::new();
    for field in [ty, required, default] {
        if field.attrs.flatten() {
            return Err(Error::new_spanned(
                &field.member,
                "declarations need named fields",
            ));
        }
        let key = field.attrs.name().serialize_name();
        aliases.extend(field.attrs.aliases().iter().filter(|input| *input != key));
    }

    let member = &required.member;
    let ty = ty.attrs.name().serialize_name();
    let required = required.attrs.name().serialize_name();
    let default = default.attrs.name().serialize_name();
    Ok(implementation(
        c,
        &quote!(::graaf::Field),
        &quote! {
            const DECLARATION: ::graaf::Declaration = {
                let _: fn(&Self) -> bool = |value| value.#member;
                ::graaf::Declaration {
                    ty: #ty,
                    required: #required,
                    default: #default,
                    aliases: &[#(#aliases),*],
                }
            };
        },
    ))
}
