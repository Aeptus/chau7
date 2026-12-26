use std::{fs, path::Path};

#[test]
fn committed_header_matches_rust_exports() {
    let generated = Path::new(env!("OUT_DIR")).join("chau7_terminal.h");
    let bindings = fs::read(&generated).expect("generate the C header in Cargo's OUT_DIR");
    // Read the checkout on every invocation, even with a warm Cargo target.
    let tracked = Path::new("include/chau7_terminal.h");
    assert!(
        fs::read(tracked).is_ok_and(|contents| contents == bindings),
        "Missing or stale terminal header. From the repository root, review with\n\
         diff -u crates/chau7_terminal/include/chau7_terminal.h {generated:?}\n\
         To accept a reviewed change, run\n\
         cp {generated:?} crates/chau7_terminal/include/chau7_terminal.h"
    );
}
