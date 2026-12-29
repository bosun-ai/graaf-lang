use serde_derive_internals::ast::{Style, Variant};
use syn::{Error, Ident, Result, meta::ParseNestedMeta};

pub(super) struct EdgeOptions {
    pub role: Ident,
    pub default: bool,
    pub from: Vec<String>,
    pub to: Vec<String>,
}

impl EdgeOptions {
    /// Read one variant’s role, default and endpoint restrictions using the selected vocabulary.
    pub fn parse(variant: &Variant, legacy: bool) -> Result<Self> {
        let mut role = None;
        let mut default = false;
        let mut from = Vec::new();
        let mut to = Vec::new();
        for attr in variant
            .original
            .attrs
            .iter()
            .filter(|a| a.path().is_ident("graaf"))
        {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("default") {
                    if default || !matches!(variant.style, Style::Unit) {
                        return Err(meta.error("expected a single default on a unit variant"));
                    }
                    default = true;
                } else if !legacy && meta.path.is_ident("from") {
                    endpoints(&meta, &mut from)?;
                } else if !legacy && meta.path.is_ident("to") {
                    endpoints(&meta, &mut to)?;
                } else {
                    if role.is_some() {
                        return Err(meta.error("an edge has only one role"));
                    }
                    role = Some(match meta.path.require_ident()?.to_string().as_str() {
                        "route_only" if legacy => "Route",
                        "outcome" if !legacy => "Outcome",
                        "route" if !legacy => "Route",
                        _ => return Err(meta.error("unexpected edge attribute")),
                    });
                }
                Ok(())
            })?;
        }
        if legacy && default && role.is_some() {
            return Err(Error::new_spanned(
                &variant.ident,
                "a routing-only port cannot be the default",
            ));
        }
        if variant.attrs.untagged()
            && (role != Some("Route")
                || !matches!(variant.style, Style::Newtype)
                || !from.is_empty()
                || !to.is_empty())
        {
            return Err(Error::new_spanned(
                &variant.ident,
                "untagged edge data needs an unrestricted newtype route",
            ));
        }
        let name = role.unwrap_or(if legacy { "Outcome" } else { "Relation" });
        Ok(Self {
            role: Ident::new(name, variant.ident.span()),
            default,
            from,
            to,
        })
    }
}

fn endpoints(meta: &ParseNestedMeta<'_>, names: &mut Vec<String>) -> Result<()> {
    if !names.is_empty() {
        return Err(meta.error("duplicate endpoint constraint"));
    }
    meta.parse_nested_meta(|node| {
        let name = node.path.require_ident()?.to_string();
        if names.contains(&name) {
            return Err(node.error("duplicate node kind"));
        }
        names.push(name);
        Ok(())
    })?;
    if names.is_empty() {
        return Err(meta.error("expected at least one node kind"));
    }
    Ok(())
}
