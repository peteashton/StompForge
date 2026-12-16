// Puts the icon and name into the Windows .exe.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/stompforge.ico");
        res.set("ProductName", "StompForge");
        res.set("FileDescription", "StompForge enclosure layout");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not add the icon: {e}");
        }
    }
}
