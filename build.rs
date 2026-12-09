fn main() {
    // Windows release/desktop builds embed the application icon and metadata.
    if cfg!(target_os = "windows") {
        // Packaging environments without a Windows resource compiler can still produce a
        // functional executable; they can opt out of icon/version resources explicitly.
        if std::env::var_os("VIBEDROP_SKIP_WINDOWS_RESOURCES").is_some() {
            println!("cargo:warning=Skipping Windows icon/version resources by request");
            return;
        }
        let mut res = winres::WindowsResource::new();
        res.set_icon("vibedrop.ico");
        if let Err(e) = res.compile() {
            eprintln!("{}", e);
            std::process::exit(1);
        }
    }
}
