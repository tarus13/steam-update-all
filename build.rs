//! Windows: embed the program's name and version in the .exe (shown in its file properties,
//! Task Manager and security prompts; required for code signing). Version comes from Cargo.toml.

fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Steam Update All")
            .set("FileDescription", "Steam Update All")
            .set("InternalName", "steam-update-all")
            .set("OriginalFilename", "steam-update-all.exe")
            .set("LegalCopyright", "Copyright (c) 2026 tarus13. MIT License.");
        res.compile()
            .expect("embedding the Windows version information failed");
    }
}
