//! Bettet Symbol und Versionsangaben in die exe ein.

fn main() {
    println!("cargo:rerun-if-changed=assets/engine-room.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/engine-room.ico").set("ProductName", "Engine Room").set("FileDescription", "Engine Room");
    if let Err(error) = resource.compile() {
        println!("cargo:warning=Symbol nicht eingebettet: {error}");
    }
}
