use serde::{Deserialize, Serialize};
use serde_json::Value;

// Keep each accepted spelling next to its Rust decoder. In particular,
// integer fields must reject fractions, strings and out-of-range numbers.
macro_rules! scalars {
    ($($case:ident => $ty:ty),+ $(,)?) => {
        /// Supported scalar types. Integer types use the ranges of the corresponding Rust types.
        #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
        #[serde(rename_all = "lowercase")]
        pub enum Scalar {
            /// UTF-8 text.
            #[serde(rename = "String")]
            String,
            $(#[doc = concat!("A value decoded as `", stringify!($ty), "`.")] $case,)+
        }

        impl Scalar {
            pub(super) fn accepts(self, value: &Value) -> bool {
                match self {
                    Self::String => value.is_string(),
                    $(Self::$case => <$ty>::deserialize(value).is_ok(),)+
                }
            }

            pub(super) fn name(self) -> &'static str {
                match self {
                    Self::String => "String",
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
