//! Embeds the Runvil application icon into Windows installer executables.

fn main() {
    #[cfg(windows)]
    {
        let icon = std::path::Path::new("../../icon-assets/installer/icon.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        if icon.is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(&icon.to_string_lossy());
            res.set("ProductName", "Runvil Suite Installer");
            res.set("FileDescription", "Runvil Suite Offline Installer");
            res.set("CompanyName", "The C++ Alliance, Inc.");
            if let Err(error) = res.compile() {
                panic!("failed to compile Windows icon resource: {error}");
            }
        }
    }
}
