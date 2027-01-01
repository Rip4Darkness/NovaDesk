slint::include_modules!();
mod demo;

fn main() -> Result<(), slint::PlatformError> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--demo") {
        let folder = args.next().unwrap_or_else(|| "shots".into()).into();
        return demo::run(folder, args.collect());
    }
    NotchWindow::new()?.run()
}
