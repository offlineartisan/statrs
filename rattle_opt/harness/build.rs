use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rattle_opt_dir = manifest_dir.parent().unwrap();
    let build_dir = rattle_opt_dir.join("build");
    println!("cargo:rustc-link-search=native={}", build_dir.display());
    println!("cargo:rustc-link-lib=dylib=statrs_rattle");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", build_dir.display());
    println!(
        "cargo:rerun-if-changed={}",
        build_dir.join("libstatrs_rattle.so").display()
    );
}
