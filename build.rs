fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "WinStats");
        res.set("FileDescription", "Lightweight Windows 10 system monitor");
        res.compile().expect("failed to compile Windows icon resource");
    }
}
