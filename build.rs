use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");

    #[cfg(target_os = "windows")]
    {
        if Path::new("assets/app.ico").is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/app.ico");
            if let Err(err) = res.compile() {
                panic!("Failed to embed assets/app.ico: {err}");
            }
        }
    }
}
