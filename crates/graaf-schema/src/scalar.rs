use crate::Violation;
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{collections::HashMap, fmt};

// Accept borrowed, transient and owned text. None of these checks needs
// its own String, even for an escaped literal that a decoder must unescape.
struct Text<'a>(Option<&'a [String]>);

impl de::Visitor<'_> for Text<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<(), E> {
        if let Some(choices) = self.0
            && !choices.iter().any(|choice| choice == value)
        {
            return Err(E::custom("unknown string choice"));
        }
        Ok(())
    }
}

// Keep each accepted spelling next to its Rust decoder. In particular,
// integer fields must reject fractions, strings and out-of-range numbers.
macro_rules! scalars {
    ($($case:ident => $ty:ty),+ $(,)?) => {
        /// Supported scalar types. Integer types use the ranges of the corresponding Rust types.
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
        #[serde(rename_all = "lowercase")]
        pub enum Scalar {
            /// UTF-8 text.
            #[serde(rename = "String")]
            String,
            $(#[doc = concat!("A value decoded as `", stringify!($ty), "`.")] $case,)+
            /// One of the listed strings. A schema requires at least one choice and no repeats.
            Enum(Box<[String]>),
        }

        impl Scalar {
            /// Check a scalar using its Rust type and the caller's Serde decoder.
            /// Text can be borrowed from the input or owned by the decoder.
            ///
            /// ```
            /// use graaf_schema::Scalar;
            /// use serde::de::value::{Error, U32Deserializer};
            /// let value = U32Deserializer::<Error>::new(300);
            /// assert!(!Scalar::U8.accepts(value));
            /// ```
            pub fn accepts<'de>(&self, value: impl Deserializer<'de>) -> bool {
                match self {
                    Self::String => value.deserialize_str(Text(None)).is_ok(),
                    Self::Enum(choices) => value.deserialize_str(Text(Some(choices))).is_ok(),
                    $(Self::$case => <$ty>::deserialize(value).is_ok(),)+
                }
            }

            /// The spelling used in schema documents and diagnostics.
            #[must_use]
            pub fn name(&self) -> &'static str {
                match self {
                    Self::String => "String",
                    Self::Enum(_) => "enum",
                    $(Self::$case => stringify!($ty),)+
                }
            }
        }
    };
}

scalars! {
    Bool => bool,
    U8 => u8, U16 => u16, U32 => u32, U64 => u64,
    I8 => i8, I16 => i16, I32 => i32, I64 => i64,
    F64 => f64,
}

impl Scalar {
    pub(super) fn check_declaration(&self) -> Result<(), Violation> {
        let Self::Enum(values) = self else {
            return Ok(());
        };
        if values.is_empty() {
            return Err(Violation::at("enum", "expected at least one string choice"));
        }
        let mut seen = HashMap::with_capacity(values.len());
        for (i, value) in values.iter().enumerate() {
            if let Some(first) = seen.insert(value, i) {
                return Err(Violation::at(
                    format!("enum[{i}]"),
                    format!("duplicate choice {value:?}"),
                )
                .with_conflict(format!("enum[{first}]")));
            }
        }
        Ok(())
    }
}
