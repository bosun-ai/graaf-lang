//! Compile-time field selection for the derives. An inherent constant wins
//! over the trait default only when Rust can prove the value type supports
//! declarations. This also handles type aliases without inspecting type names.
use crate::{Declaration, Field, FieldSet, Fields};
use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;

/// Select the declaration metadata of `T` during derive expansion.
pub struct Of<T: ?Sized>(PhantomData<T>);

/// Fallback for ordinary fields when a type supplies no declaration metadata.
pub trait Ordinary {
    /// Ordinary fields have no compact declaration.
    const MAP: Option<&'static Declaration> = None;
    /// An ordinary flattened field adds no declaration maps.
    const FLATTENED: FieldSet = FieldSet::Plain;
}

impl<T: ?Sized> Ordinary for Of<T> {}

impl<T: Fields> Of<T> {
    /// Maps exposed by a flattened record that implements `Fields`.
    pub const FLATTENED: FieldSet = T::FIELDS;
}

impl<K, V: Field, S> Of<HashMap<K, V, S>> {
    /// Declaration supplied by the value type of a hash map.
    pub const MAP: Option<&'static Declaration> = Some(&V::DECLARATION);
}

impl<K, V: Field> Of<BTreeMap<K, V>> {
    /// Declaration supplied by the value type of an ordered map.
    pub const MAP: Option<&'static Declaration> = Some(&V::DECLARATION);
}
