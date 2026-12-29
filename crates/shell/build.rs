//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/app.ico")
        .set_manifest_file("res/app.manifest")
        .set("ProductName", "Sheer")
        .set("FileDescription", "Sheer")
        .set("CompanyName", "Sheer")
        .set("OriginalFilename", "sheer.exe")
        .set("InternalName", "sheer")
        .set("LegalCopyright", "daimhub and the contributors of Smooth, of which this is a modified copy. GPL-3.0.");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
