use wasm_bindgen::prelude::wasm_bindgen;

/// Send one JSON request to the built-in graph registry and return its JSON response.
#[wasm_bindgen]
pub fn request(input: &str) -> String {
    crate::GRAPHS.call(input)
}
