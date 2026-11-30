use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

pub fn prelude() -> TokenStream {
    let root = match crate_name("milim_engine") {
        Ok(FoundCrate::Name(name)) => {
            let ident = format_ident!("{}", name);
            quote!(::#ident)
        }
        Ok(FoundCrate::Itself) | Err(_) => quote!(::milim_engine),
    };
    quote!(#root::prelude)
}
