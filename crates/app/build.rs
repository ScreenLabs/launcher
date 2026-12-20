//! Gives the Windows executable its icon and product name.

fn main() {
    println!("cargo:rerun-if-changed=assets/screen.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/screen.ico")
        .set("ProductName", "Screen Launcher")
        .set("FileDescription", "Screen Launcher")
        .set("CompanyName", "Rede Screen");
    if let Err(error) = resource.compile() {
        println!("cargo:warning=could not embed the icon: {error}");
        std::process::exit(1);
    }
}
