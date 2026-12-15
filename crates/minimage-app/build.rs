fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/icon.ico");
        res.set("ProductName", "MinImage");
        res.set("FileDescription", "MinImage — Aero Prism Native GPU Image Viewer & Offline AI Studio");
        res.set("CompanyName", "MinImage Studio");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to compile Windows icon/version resource: {err}");
        }
    }
}
