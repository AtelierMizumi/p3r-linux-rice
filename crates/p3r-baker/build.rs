fn main() {
    let is_linux = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux");
    let has_bake = std::env::var_os("CARGO_FEATURE_BAKE").is_some();
    if is_linux && has_bake {
        println!("cargo:rustc-link-lib=stdc++");
    }
}
