use std::collections::HashMap;

use syn::{
    Attribute, Data, DataStruct, DeriveInput, Error, Field, Fields, Generics, Ident, Meta, Path,
    Token, Type,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
};

pub struct Model {
    pub ident: Ident,
    pub generics: Generics,
    pub base: BaseField,
    pub components: Vec<ComponentField>,
    pub children: Vec<ChildField>,
    pub connect: Vec<Handler>,
    pub subscribe: Vec<Handler>,
}

pub struct BaseField {
    pub ident: Ident,
    pub ty: Type,
}

pub struct ComponentField {
    pub ident: Ident,
    pub ty: Type,
    pub interface: Option<Path>,
}

pub struct ChildField {
    pub ident: Ident,
    pub ty: Type,
}

pub struct Handler {
    pub event: Type,
    pub method: Ident,
}

enum Role {
    Base,
    Component(Option<Path>),
    Child,
}

impl Model {
    pub fn parse(input: &DeriveInput) -> syn::Result<Self> {
        let fields = named_fields(input)?;

        let mut base: Option<BaseField> = None;
        let mut components = Vec::new();
        let mut children = Vec::new();

        for field in fields {
            let ident = field.ident.clone().expect("campos nomeados");
            let ty = field.ty.clone();

            match field_role(field)? {
                None => {}
                Some(Role::Base) => {
                    if let Some(first) = &base {
                        return Err(duplicate(
                            &ident,
                            &first.ident,
                            "só um campo pode ser #[base]",
                        ));
                    }
                    base = Some(BaseField { ident, ty });
                }
                Some(Role::Component(interface)) => {
                    components.push(ComponentField {
                        ident,
                        ty,
                        interface,
                    });
                }
                Some(Role::Child) => children.push(ChildField { ident, ty }),
            }
        }

        let base = base.ok_or_else(|| {
            Error::new_spanned(&input.ident, "nenhum campo foi marcado com #[base]")
        })?;

        check_interfaces(&components)?;

        Ok(Model {
            ident: input.ident.clone(),
            generics: input.generics.clone(),
            base,
            components,
            children,
            connect: parse_handlers(&input.attrs, "connect")?,
            subscribe: parse_handlers(&input.attrs, "subscribe")?,
        })
    }
}

fn named_fields(input: &DeriveInput) -> syn::Result<&Punctuated<Field, Token![,]>> {
    match &input.data {
        Data::Struct(DataStruct {
            fields: Fields::Named(named),
            ..
        }) => Ok(&named.named),
        _ => Err(Error::new_spanned(
            &input.ident,
            "#[derive(GameObject)] só funciona em structs com campos nomeados",
        )),
    }
}

fn field_role(field: &Field) -> syn::Result<Option<Role>> {
    let mut found: Option<(Role, &Attribute)> = None;

    for attr in &field.attrs {
        let role = if attr.path().is_ident("base") {
            no_args(attr)?;
            Role::Base
        } else if attr.path().is_ident("component") {
            Role::Component(component_interface(attr)?)
        } else if attr.path().is_ident("child") || attr.path().is_ident("object") {
            no_args(attr)?;
            Role::Child
        } else {
            continue;
        };

        if let Some((_, first)) = &found {
            return Err(duplicate(
                attr,
                first,
                "um campo só pode ter um dos atributos #[base], #[component] ou #[child]",
            ));
        }
        found = Some((role, attr));
    }

    Ok(found.map(|(role, _)| role))
}

fn no_args(attr: &Attribute) -> syn::Result<()> {
    match attr.meta {
        Meta::Path(_) => Ok(()),
        _ => Err(Error::new_spanned(
            attr,
            "este atributo não aceita argumentos",
        )),
    }
}

fn component_interface(attr: &Attribute) -> syn::Result<Option<Path>> {
    match &attr.meta {
        Meta::Path(_) => return Ok(None),
        Meta::List(_) => {}
        Meta::NameValue(_) => {
            return Err(Error::new_spanned(
                attr,
                "use #[component] ou #[component(interface = Trait)]",
            ));
        }
    }

    let mut interface = None;
    attr.parse_nested_meta(|meta| {
        if !meta.path.is_ident("interface") {
            return Err(meta.error("chave desconhecida; use `interface = Trait`"));
        }
        if interface.is_some() {
            return Err(meta.error("`interface` informado mais de uma vez"));
        }
        interface = Some(meta.value()?.parse::<Path>()?);
        Ok(())
    })?;
    Ok(interface)
}

fn check_interfaces(components: &[ComponentField]) -> syn::Result<()> {
    let mut by_trait: HashMap<&Path, &Ident> = HashMap::new();
    let mut by_type: HashMap<&Type, &Ident> = HashMap::new();

    for (field, interface) in components
        .iter()
        .filter_map(|c| c.interface.as_ref().map(|i| (c, i)))
    {
        if let Some(first) = by_trait.insert(interface, &field.ident) {
            return Err(duplicate(
                interface,
                first,
                "a mesma interface só pode ser usada por um componente",
            ));
        }
        if let Some(first) = by_type.insert(&field.ty, &field.ident) {
            return Err(duplicate(
                &field.ty,
                first,
                "dois componentes do mesmo tipo com interface: `IComponent<T>` seria implementado duas vezes",
            ));
        }
    }
    Ok(())
}

impl Parse for Handler {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let event: Type = input.parse()?;
        input.parse::<Token![=>]>()?;
        let method: Ident = input.parse()?;
        Ok(Handler { event, method })
    }
}

fn parse_handlers(attrs: &[Attribute], name: &str) -> syn::Result<Vec<Handler>> {
    let mut handlers = Vec::new();
    for attr in attrs.iter().filter(|a| a.path().is_ident(name)) {
        handlers.extend(attr.parse_args_with(Punctuated::<Handler, Token![,]>::parse_terminated)?);
    }

    let mut seen: HashMap<&Type, &Ident> = HashMap::new();
    for handler in &handlers {
        if let Some(first) = seen.insert(&handler.event, &handler.method) {
            return Err(duplicate(
                &handler.event,
                first,
                &format!(
                    "este evento já está ligado a um método em #[{name}(...)]; use um método por tipo"
                ),
            ));
        }
    }
    Ok(handlers)
}

fn duplicate(second: impl quote::ToTokens, first: impl quote::ToTokens, msg: &str) -> Error {
    let mut error = Error::new_spanned(second, msg);
    error.combine(Error::new_spanned(first, "primeira ocorrência aqui"));
    error
}
