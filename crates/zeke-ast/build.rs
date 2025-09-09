use std::env;

fn main() {
    // This build script ensures proper linking of Tree-sitter language parsers
    // by emitting the correct rustc-link directives based on enabled features
    
    // The Tree-sitter crates provide their own build scripts that compile
    // the native C parsers and generate static libraries. We just need to
    // ensure they're properly linked when the corresponding features are enabled.
    
    let features = [
        ("rust", "tree-sitter-rust"),
        ("typescript", "tree-sitter-typescript"),
        ("javascript", "tree-sitter-javascript"), 
        ("python", "tree-sitter-python"),
    ];
    
    for (feature, _lib_name) in &features {
        if env::var(&format!("CARGO_FEATURE_{}", feature.to_uppercase())).is_ok() {
            // Feature is enabled - the corresponding tree-sitter crate will handle
            // the native compilation and linking through their own build scripts
            println!("cargo:rustc-cfg=feature=\"{}\"", feature);
        }
    }
    
    // Ensure we rerun if features change
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=build.rs");
    
    // Debug information for troubleshooting
    if env::var("CARGO_CFG_DEBUG_ASSERTIONS").is_ok() {
        println!("cargo:warning=Tree-sitter build script executed");
        
        // Print enabled features for debugging
        for (feature, _) in &features {
            if env::var(&format!("CARGO_FEATURE_{}", feature.to_uppercase())).is_ok() {
                println!("cargo:warning=Feature enabled: {}", feature);
            }
        }
    }
}