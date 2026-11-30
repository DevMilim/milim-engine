//! Derives do engine.
//!
//! A macro só gera o que depende dos campos da struct (`Visit`, `GameObjectBase`,
//! `GameObjectDispatch`, `IComponent`). Todo o ciclo de vida está em
//! `milim_engine::lifecycle`, em Rust normal.
//!
//! - `model.rs`          lê e valida o input (nenhum `quote!` aqui)
//! - `expand_object.rs`  `#[derive(GameObject)]`
//! - `expand_enum.rs`    `#[derive(Scene)]` e `#[derive(ObjectEnum)]`
//! - `paths.rs`          descobre o caminho do crate do engine

mod expand_enum;
mod expand_object;
mod model;
mod paths;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use syn::{DeriveInput, parse_macro_input};

type Expand = fn(DeriveInput) -> syn::Result<TokenStream2>;

fn run(input: TokenStream, expand: Expand) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro_derive(
    GameObject,
    attributes(base, component, child, object, connect, subscribe)
)]
pub fn derive_game_object(input: TokenStream) -> TokenStream {
    run(input, expand_object::expand)
}

#[proc_macro_derive(Scene)]
pub fn derive_scene(input: TokenStream) -> TokenStream {
    run(input, expand_enum::expand_scene)
}

#[proc_macro_derive(ObjectEnum)]
pub fn derive_object_enum(input: TokenStream) -> TokenStream {
    run(input, expand_enum::expand_object_enum)
}
