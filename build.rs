//! Embeds the Windows executable's icon and display name. Nothing happens on other targets.

fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("FileDescription", "Project Transfer");
        res.set("ProductName", "Project Transfer");
        res.compile()
            .expect("could not embed the Windows resources");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
