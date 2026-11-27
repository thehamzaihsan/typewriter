fn main() {
    // Embed the app icon + version info into the Windows .exe.
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(err) = res.compile() {
            println!("cargo:warning=could not embed Windows icon: {err}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
