//! Exports the target and host triples to the integration tests, which use
//! them to find a C compiler for the header and example checks.

fn main() {
    for key in ["TARGET", "HOST"] {
        let value = std::env::var(key).unwrap_or_default();
        println!("cargo:rustc-env=VALKYR_FFI_{key}={value}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
