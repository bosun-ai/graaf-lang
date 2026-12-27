//! Compile-time field selection for the derives. An inherent constant wins
//! over the trait default only when Rust can prove the value type supports
//! declarations. This also handles type aliases without inspecting type names.
use crate::{Declaration, Field, FieldSet, Fields};
use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;

pub struct Of<T: ?Sized>(PhantomData<T>);

pub trait Ordinary {
    const MAP: Option<&'static Declaration> = None;
    const FLATTENED: FieldSet = FieldSet::Plain;
}

impl<T: ?Sized> Ordinary for Of<T> {}

impl<T: Fields> Of<T> {
    pub const FLATTENED: FieldSet = T::FIELDS;
}

impl<K, V: Field, S> Of<HashMap<K, V, S>> {
    pub const MAP: Option<&'static Declaration> = Some(&V::DECLARATION);
}

impl<K, V: Field> Of<BTreeMap<K, V>> {
    pub const MAP: Option<&'static Declaration> = Some(&V::DECLARATION);
}
