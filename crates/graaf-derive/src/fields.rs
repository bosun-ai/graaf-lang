use crate::expansion::implementation;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::ast::{Container, Data, Style};
use syn::{Error, Result};

pub(super) fn fields(c: &Container) -> Result<Tokens> {
    let record = discover(c)?;
    Ok(implementation(
        c,
        &quote!(::graaf::Fields),
        &quote! { const FIELDS: ::graaf::FieldSet = #record; },
    ))
}

pub(super) fn discover(c: &Container) -> Result<Tokens> {
    let Data::Struct(Style::Struct, fields) = &c.data else {
        return Err(Error::new_spanned(
            &c.ident,
            "expected a record with named fields",
        ));
    };
    let members = fields.iter().filter_map(|field| {
        if field.attrs.skip_serializing() || field.attrs.skip_deserializing() {
            return None;
        }
        let ty = field.ty;
        if field.attrs.flatten() {
            return Some(quote!(::graaf::__private::Of::<#ty>::FLATTENED));
        }
        let name = field.attrs.name().serialize_name();
        let input = field.attrs.name().deserialize_name();
        let aliases = field.attrs.aliases().iter().filter(|alias| *alias != input);
        Some(quote!(::graaf::FieldSet::named(
            #name, #input, &[#(#aliases),*], ::graaf::__private::Of::<#ty>::MAP
        )))
    });
    Ok(quote!({
        #[allow(unused_imports)]
        use ::graaf::__private::Ordinary as _;
        ::graaf::FieldSet::Record(&[#(#members),*])
    }))
}
