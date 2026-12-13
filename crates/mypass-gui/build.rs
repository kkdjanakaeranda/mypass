//! Build script that embeds the `MyPass` Windows `.ico` icon and PE version
//! metadata into `mypass-gui.exe`.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico")
            .set("ProductName", "MyPass")
            .set(
                "FileDescription",
                "MyPass — Local-First Desktop Password Wallet",
            )
            .set("CompanyName", "Janaka Eranda")
            .set("LegalCopyright", "Copyright (c) 2026 Janaka Eranda")
            .set("OriginalFilename", "mypass-gui.exe")
            .set("ProductVersion", env!("CARGO_PKG_VERSION"))
            .set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {err}");
        }
    }
}
