//! Build script embedding the Murlyka icon into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/app-icon.ico");
    if let Err(error) = resource.compile() {
        panic!("failed to embed assets/app-icon.ico into murlyka.exe: {error}");
    }
}
