use proc_macro2::TokenStream as Tokens;
use quote::quote;
use serde_derive_internals::{Ctxt, Derive, ast::Container};
use syn::{DeriveInput, Error, Result};

macro_rules! derive {
    ($(#[$doc:meta])* $name:ident, $function:ident, $builder:expr) => {
        $(#[$doc])*
        #[proc_macro_derive($name, attributes(graaf, serde))]
        pub fn $function(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
            let item = syn::parse_macro_input!(input as syn::DeriveInput);
            crate::expansion::expand(&item, $builder)
                .unwrap_or_else(syn::Error::into_compile_error)
                .into()
        }
    };
}

pub(super) use derive;

pub(super) fn expand(
    item: &DeriveInput,
    build: fn(&Container) -> Result<Tokens>,
) -> Result<Tokens> {
    let cx = Ctxt::new();
    let parsed = Container::from_ast(&cx, item, Derive::Serialize);
    cx.check()?;
    let container = parsed.ok_or_else(|| Error::new_spanned(item, "unsupported type"))?;
    build(&container)
}

pub(super) fn implementation(c: &Container, interface: &Tokens, body: &Tokens) -> Tokens {
    let name = &c.ident;
    let (params, args, clause) = c.generics.split_for_impl();
    quote! { impl #params #interface for #name #args #clause { #body } }
}
