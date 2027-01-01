//! The studio as a desktop program. Its page is the same as in the browser; it asks for the address of the server.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default().run(tauri::generate_context!()).expect("the window could not be opened");
}
