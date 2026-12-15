fn main() {
    println!("cargo:rustc-check-cfg=cfg(larp_pgo_gen)");
    println!("cargo:rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    println!("cargo:rerun-if-env-changed=RUSTFLAGS");
    let flags = std::env::var("CARGO_ENCODED_RUSTFLAGS")
        .or_else(|_| std::env::var("RUSTFLAGS"))
        .unwrap_or_default();
    if flags.contains("profile-generate") {
        println!("cargo:rustc-cfg=larp_pgo_gen");
    }
}
