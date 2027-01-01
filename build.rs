fn main() {
    slint_build::compile("ui/app.slint").expect("the interface must compile");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut exe = winresource::WindowsResource::new();
        exe.set_icon("assets/nova-desk.ico").set("FileDescription", "Nova Desk").set("ProductName", "Nova Desk");
        exe.compile().expect("the icon must be added to the exe");
    }
}
