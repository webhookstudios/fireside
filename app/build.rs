//! Gives the Windows program its icon.

fn main() {
    println!("cargo:rerun-if-changed=../data/fireside.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../data/fireside.ico");
        resource.set("ProductName", "Fireside");
        resource.set("FileDescription", "Fireside media player");
        resource.set("CompanyName", "webhookstudios");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=no icon on this build: {error}");
        }
    }
}
