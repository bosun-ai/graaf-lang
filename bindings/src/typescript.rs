use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn request(input: &str) -> String {
    crate::GRAPHS.call(input)
}
