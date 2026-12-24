fn main() {
    println!("cargo:rerun-if-changed=mira.ico");
    winresource::WindowsResource::new()
        .set_icon("mira.ico")
        .set("ProductName", "Crosshair Mira")
        .set("FileDescription", "Crosshair Mira Beta")
        .compile()
        .expect("Windows resource compiler");
}
