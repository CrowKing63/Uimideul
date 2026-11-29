use std::env;
use std::io;

fn main() -> io::Result<()> {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("src/assets/app.ico");
        res.set("InternalName", "의미들");
        res.compile()?;
    }
    Ok(())
}
