fn main() {
    // Recompile the Windows executable resource when only the icon changes.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build()
}
