use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets/fonts");
    println!("cargo:rerun-if-changed=build.rs");
    let package = env::var("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR");
    let mut fonts: Vec<_> = fs::read_dir(Path::new(&package).join("assets/fonts"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "ttf" || ext == "otf")
        })
        .collect();
    fonts.sort();
    let list: String = fonts
        .iter()
        .map(|path| format!("    include_bytes!({:?}),\n", path.display().to_string()))
        .collect();
    let out = env::var("OUT_DIR").expect("Cargo sets OUT_DIR");
    fs::write(
        Path::new(&out).join("fonts.rs"),
        format!("static FONTS: &[&[u8]] = &[\n{list}];\n"),
    )
    .expect("the build folder is writable");
}
