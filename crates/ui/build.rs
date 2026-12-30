fn main() {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    println!("cargo:rerun-if-changed=../../assets/alphascope.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let numeric = version
            .split('.')
            .chain(std::iter::repeat("0"))
            .take(4)
            .fold(0u64, |value, part| {
                (value << 16) | u64::from(part.parse::<u16>().expect("Windows version component"))
            });
        winresource::WindowsResource::new()
            .set("ProductVersion", &version)
            .set("FileVersion", &version)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, numeric)
            .set_version_info(winresource::VersionInfo::FILEVERSION, numeric)
            .set_icon("../../assets/alphascope.ico")
            .set("ProductName", "AlphaScope")
            .set("FileDescription", "AlphaScope by Alpha Workroom")
            .set("CompanyName", "Alpha Workroom")
            .set("OriginalFilename", "AlphaScope.exe")
            .set("LegalCopyright", "Copyright (c) 2026 Alpha Workroom")
            .compile()
            .expect("compile the AlphaScope Windows icon resource");
    }
}
