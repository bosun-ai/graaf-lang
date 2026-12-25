use pyo3::prelude::*;

#[pymodule(name = "_native")]
fn native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(request, module)?)
}

#[pyfunction]
fn request(py: Python<'_>, input: &str) -> String {
    py.detach(|| crate::GRAPHS.call(input))
}
