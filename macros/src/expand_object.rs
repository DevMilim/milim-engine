use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::{DeriveInput, spanned::Spanned};

use crate::model::{Handler, Model};
use crate::paths;

pub fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let model = Model::parse(&input)?;
    let p = paths::prelude();

    let base = impl_base(&model, &p);
    let visit = impl_visit(&model, &p);
    let dispatch = impl_dispatch(&model, &p);
    let interfaces = impl_interfaces(&model, &p);

    Ok(quote! {
        #base
        #visit
        #dispatch
        #interfaces
    })
}

fn impl_base(m: &Model, p: &TokenStream) -> TokenStream {
    let name = &m.ident;
    let (ig, tg, wc) = m.generics.split_for_impl();
    let field = &m.base.ident;

    let span = m.base.ty.span();
    let get = quote_spanned!(span=> &self.#field);
    let get_mut = quote_spanned!(span=> &mut self.#field);

    quote! {
        impl #ig #p::GameObjectBase for #name #tg #wc {
            fn base(&self) -> &#p::Base { #get }
            fn base_mut(&mut self) -> &mut #p::Base { #get_mut }
        }
    }
}

fn impl_visit(m: &Model, p: &TokenStream) -> TokenStream {
    let name = &m.ident;
    let (ig, tg, wc) = m.generics.split_for_impl();
    let base = &m.base.ident;

    let components = m.components.iter().map(|c| {
        let field = &c.ident;
        quote_spanned! {c.ty.span()=>
            #p::Phase::run_component(phase, &mut self.#field, ctx, &mut self.#base);
        }
    });
    let children = m.children.iter().map(|c| {
        let field = &c.ident;
        quote_spanned! {c.ty.span()=>
            #p::GameObjectDispatch::dispatch(&mut self.#field, ctx, &self.#base, phase);
        }
    });

    let connects = (!m.connect.is_empty()).then(|| {
        quote!(
            const CONNECTS: bool = true;
        )
    });
    let subscriptions = (!m.subscribe.is_empty()).then(|| {
        let events = m.subscribe.iter().map(|h| &h.event);
        quote! {
            const SUBSCRIPTIONS: &'static [fn() -> ::std::any::TypeId] =
                &[ #( ::std::any::TypeId::of::<#events> ),* ];
        }
    });
    let on_targeted = event_router(p, "on_targeted", &m.connect);
    let on_broadcast = event_router(p, "on_broadcast", &m.subscribe);

    quote! {
        impl #ig #p::Visit for #name #tg #wc {
            #connects
            #subscriptions

            #[allow(unused_variables)]
            fn each_component(&mut self, ctx: &mut #p::Context, phase: #p::Phase) {
                #(#components)*
            }

            #[allow(unused_variables)]
            fn each_child(&mut self, ctx: &mut #p::Context, phase: #p::Phase) {
                #(#children)*
            }

            #on_targeted
            #on_broadcast
        }
    }
}

fn event_router(p: &TokenStream, method: &str, handlers: &[Handler]) -> Option<TokenStream> {
    if handlers.is_empty() {
        return None;
    }
    let method = format_ident!("{}", method);
    let arms = handlers.iter().map(|h| {
        let (event, handler) = (&h.event, &h.method);
        quote_spanned! {event.span()=>
            if let Some(payload) = event.downcast_ref::<#event>() {
                self.#handler(ctx, payload);
                return;
            }
        }
    });
    Some(quote! {
        fn #method(&mut self, ctx: &mut #p::Context, event: &dyn ::std::any::Any) {
            #(#arms)*
        }
    })
}

fn impl_dispatch(m: &Model, p: &TokenStream) -> TokenStream {
    let name = &m.ident;
    let (ig, tg, wc) = m.generics.split_for_impl();
    quote! {
        impl #ig #p::GameObjectDispatch for #name #tg #wc {
            fn dispatch(&mut self, ctx: &mut #p::Context, parent: &#p::Base, phase: #p::Phase) {
                #p::Visit::drive(self, ctx, parent, phase)
            }
        }
    }
}

fn impl_interfaces(m: &Model, p: &TokenStream) -> TokenStream {
    let name = &m.ident;
    let (ig, tg, wc) = m.generics.split_for_impl();
    let base = &m.base.ident;

    let impls = m.components.iter().filter_map(|c| {
        let interface = c.interface.as_ref()?;
        let (field, ty) = (&c.ident, &c.ty);
        Some(quote! {
            impl #ig #p::IComponent<#ty> for #name #tg #wc {
                fn get_self(&self) -> &#ty { &self.#field }
                fn get_self_mut(&mut self) -> &mut #ty { &mut self.#field }
                fn get_self_and_base_mut(&mut self) -> (&mut #ty, &mut #p::Base) {
                    (&mut self.#field, &mut self.#base)
                }
            }
            impl #ig #interface for #name #tg #wc {}
        })
    });
    quote!(#(#impls)*)
}
