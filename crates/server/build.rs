// The studio can also be opened in a browser, so its page is part of the server.
fn main() {
    let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist");
    let _ = std::fs::create_dir_all(page);
    println!("cargo:rerun-if-changed=../../web/dist");
}
