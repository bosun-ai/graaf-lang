use crate::{expansion::implementation, roles::Roles};
use proc_macro2::TokenStream;
use quote::quote;
use serde_derive_internals::ast::{Container, Field, Style, Variant};
use syn::{Error, Result};

fn mapping(field: &Field) -> Result<TokenStream> {
    if field.attrs.flatten() {
        return Err(Error::new_spanned(
            &field.member,
            "expected a serialized named field",
        ));
    }
    let name = field.attrs.name().serialize_name();
    let aliases = field.attrs.aliases().iter().filter(|s| s.as_str() != name);
    Ok(quote!(::graaf::Positional { field:#name,aliases:&[#(#aliases),*] }))
}

pub(super) fn record(c: &Container) -> Result<TokenStream> {
    let roles = Roles::new(c, &["positional"])?;
    let value = mapping(roles.require("positional")?)?;
    Ok(implementation(
        c,
        &quote!(::graaf::Record),
        &quote!(const POSITIONAL: ::graaf::Positional<'static> = #value;),
    ))
}

pub(super) fn argument(variant: &Variant) -> Result<TokenStream> {
    let mut result = None;
    for field in &variant.fields {
        for attr in field
            .original
            .attrs
            .iter()
            .filter(|a| a.path().is_ident("graaf"))
        {
            attr.parse_nested_meta(|meta| {
                if result.is_some() {
                    return Err(meta.error("only one positional argument is allowed"));
                }
                result = Some(match variant.style {
                    Style::Struct if meta.path.is_ident("positional") => {
                        crate::roles::check_wire_name(field)?;
                        mapping(field)?
                    }
                    Style::Newtype if meta.path.is_ident("record") => {
                        let ty = field.ty;
                        quote!(<#ty as ::graaf::Record>::POSITIONAL)
                    }
                    _ => {
                        return Err(meta
                            .error("expected positional on a named field or record on a newtype"));
                    }
                });
                Ok(())
            })?;
        }
    }
    Ok(result.map_or_else(|| quote!(None), |arg| quote!(Some(#arg))))
}

#[test]
fn inline_fields_must_accept_their_serialized_name() {
    let item = syn::parse_quote! {
        enum Action {
            Container {
                #[graaf(positional)]
                #[serde(rename(serialize = "image", deserialize = "tag"))]
                source: String,
            }
        }
    };
    let error = crate::expansion::expand(&item, crate::vocabulary::kinds).unwrap_err();
    assert_eq!(
        error.to_string(),
        "serialized field needs a matching name or alias on input"
    );
}
