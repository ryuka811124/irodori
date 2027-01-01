// The page of the display is part of the program. Before the web part has been built, the folder is empty.
fn main() {
    let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist-screen");
    let _ = std::fs::create_dir_all(page);
    println!("cargo:rerun-if-changed=../../web/dist-screen");
}
