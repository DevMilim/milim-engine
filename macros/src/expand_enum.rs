use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Error, Fields, Ident, Type};

use crate::paths;

struct Variant<'a> {
    ident: &'a Ident,
    ty: &'a Type,
}

pub fn expand_object_enum(input: DeriveInput) -> syn::Result<TokenStream> {
    let variants = parse_variants(&input)?;
    Ok(impl_forwarding(&input, &variants, &paths::prelude()))
}

pub fn expand_scene(input: DeriveInput) -> syn::Result<TokenStream> {
    let p = paths::prelude();
    let variants = parse_variants(&input)?;
    let forwarding = impl_forwarding(&input, &variants, &p);

    let name = &input.ident;
    let (ig, tg, wc) = input.generics.split_for_impl();
    Ok(quote! {
        #forwarding

        impl #ig #p::Scene for #name #tg #wc {
            fn get_dispatch(&mut self) -> &mut (impl #p::GameObjectDispatch + #p::GameObjectBase) {
                self
            }
        }
    })
}

fn parse_variants(input: &DeriveInput) -> syn::Result<Vec<Variant<'_>>> {
    let syn::Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            "só pode ser usado em enums",
        ));
    };
    if data.variants.is_empty() {
        return Err(Error::new_spanned(
            &input.ident,
            "o enum precisa de pelo menos uma variante",
        ));
    }

    data.variants
        .iter()
        .map(|variant| match &variant.fields {
            Fields::Unnamed(f) if f.unnamed.len() == 1 => Ok(Variant {
                ident: &variant.ident,
                ty: &f.unnamed[0].ty,
            }),
            _ => Err(Error::new_spanned(
                variant,
                "cada variante deve ter exatamente um campo sem nome. Ex: Potion(Potion)",
            )),
        })
        .collect()
}

fn impl_forwarding(input: &DeriveInput, variants: &[Variant], p: &TokenStream) -> TokenStream {
    let name = &input.ident;
    let (ig, tg, wc) = input.generics.split_for_impl();
    let v: Vec<_> = variants.iter().map(|v| v.ident).collect();

    let mut seen = HashSet::new();
    let from_impls = variants
        .iter()
        .filter(|v| seen.insert(v.ty))
        .map(|Variant { ident, ty }| {
            quote! {
                impl #ig From<#ty> for #name #tg #wc {
                    fn from(object: #ty) -> Self { Self::#ident(object) }
                }
            }
        });

    quote! {
        impl #ig #p::GameObjectBase for #name #tg #wc {
            fn base(&self) -> &#p::Base {
                match self { #(Self::#v(inner) => #p::GameObjectBase::base(inner),)* }
            }
            fn base_mut(&mut self) -> &mut #p::Base {
                match self { #(Self::#v(inner) => #p::GameObjectBase::base_mut(inner),)* }
            }
        }

        impl #ig #p::GameObjectDispatch for #name #tg #wc {
            fn dispatch(&mut self, ctx: &mut #p::Context, parent: &#p::Base, phase: #p::Phase) {
                match self {
                    #(Self::#v(inner) => #p::GameObjectDispatch::dispatch(inner, ctx, parent, phase),)*
                }
            }
        }

        #(#from_impls)*
    }
}
