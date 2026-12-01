fn main() {
    println!("cargo:rerun-if-changed=assets/runes.ico");

    #[cfg(windows)]
    {
        let mut resources = winres::WindowsResource::new();
        resources.set_icon("assets/runes.ico");
        resources.set("FileDescription", "Runes font editor");
        resources.set("ProductName", "Runes");
        resources.set("LegalCopyright", "MIT licensed");
        resources
            .compile()
            .expect("embed the Runes icon and version resources");
        // GNU ld can drop an unreferenced object from a static archive, taking
        // the icon resource with it. Link the generated resource object
        // directly so Explorer and the installer see the branded icon.
        let resource = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap())
            .join("resource.o");
        if resource.exists() {
            println!("cargo:rustc-link-arg={}", resource.display());
        }
    }
}
