use serde_derive_internals::ast::{Container, Data, Field, Style};
use syn::{Error, Ident, Result, Token, Type};

type Role<'a> = (&'a Field<'a>, Option<(Ident, Type)>);

pub(super) struct Roles<'a> {
    container: &'a Container<'a>,
    fields: std::collections::BTreeMap<String, Role<'a>>,
}

impl<'a> Roles<'a> {
    pub(super) fn new(container: &'a Container, allowed: &[&str]) -> Result<Self> {
        let Data::Struct(Style::Struct, fields) = &container.data else {
            return Err(Error::new_spanned(
                &container.ident,
                "expected a struct with named fields",
            ));
        };
        let mut roles = Self {
            container,
            fields: std::collections::BTreeMap::new(),
        };
        for field in fields {
            let mut assigned = false;
            for attr in field
                .original
                .attrs
                .iter()
                .filter(|a| a.path().is_ident("graaf"))
            {
                attr.parse_nested_meta(|meta| {
                    if assigned {
                        return Err(meta.error("each field must have a single graph role"));
                    }
                    assigned = true;
                    if field.attrs.skip_serializing() || field.attrs.skip_deserializing() {
                        return Err(meta.error(
                            "a graph field must support serialization and deserialization",
                        ));
                    }
                    let name = field.attrs.name();
                    if name.serialize_name() != name.deserialize_name()
                        && !field.attrs.aliases().contains(name.serialize_name())
                    {
                        return Err(
                            meta.error("serialized field needs a matching name or alias on input")
                        );
                    }
                    let role = meta.path.require_ident()?.to_string();
                    if !allowed.contains(&role.as_str()) {
                        return Err(meta.error("unexpected graph role"));
                    }
                    let nested = if role == "nodes" && meta.input.peek(syn::token::Paren) {
                        let group;
                        syn::parenthesized!(group in meta.input);
                        let member = group.parse()?;
                        group.parse::<Token![:]>()?;
                        Some((member, group.parse()?))
                    } else {
                        None
                    };
                    if roles.fields.insert(role, (field, nested)).is_some() {
                        return Err(meta.error("duplicate graph role"));
                    }
                    Ok(())
                })?;
            }
        }
        Ok(roles)
    }

    pub(super) fn nested_nodes(&self) -> Option<&(Ident, Type)> {
        self.fields.get("nodes")?.1.as_ref()
    }

    pub(super) fn get(&self, role: &str) -> Option<&'a Field<'a>> {
        self.fields.get(role).map(|p| p.0)
    }

    pub(super) fn require(&self, role: &str) -> Result<&'a Field<'a>> {
        self.get(role).ok_or_else(|| {
            Error::new_spanned(
                &self.container.ident,
                format!("missing #[graaf({role})] field"),
            )
        })
    }
}
