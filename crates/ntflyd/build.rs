fn main() {
    // The icon, the name that the task manager shows, and that Windows need not scale the menu.
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("../../data/windows/ntfly.ico")
        .set("ProductName", "Ntfly")
        .set("FileDescription", "Ntfly background service")
        .set_manifest(include_str!("src/windows/manifest.xml"))
        .compile()
        .expect("cannot add the icon");
    println!("cargo:rerun-if-changed=src/windows/manifest.xml");
}
