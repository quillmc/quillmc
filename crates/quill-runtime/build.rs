fn main() {
    let now = chrono::Local::now().format("%Y%m%d%H%M").to_string();
    println!("cargo:rustc-env=QUILL_BUILD_TIME={now}");
    println!("cargo:rerun-if-changed=build.rs");
}
