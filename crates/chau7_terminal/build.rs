fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "generate-header")]
    {
        println!("cargo:rerun-if-changed=src");
        println!("cargo:rerun-if-changed=cbindgen.toml");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        // All exports live in this crate. Parse the module tree directly so
        // cbindgen never starts another Cargo process to resolve dependencies.
        cbindgen::Builder::new()
            .with_config(cbindgen::Config::from_file("cbindgen.toml").expect("read cbindgen.toml"))
            .with_src("src/lib.rs")
            .generate()
            .expect("generate terminal header")
            .write_to_file(out.join("chau7_terminal.h"));
    }
}
