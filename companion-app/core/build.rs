//! Carries the ForeverFriends addon inside the library, so that nothing has to be downloaded or
//! unpacked (`docs/DECISIONS.md` D7).
//!
//! As the Go program's `embed.go` did, this takes every `*.toc` and `*.lua` directly in
//! `addons/ForeverFriends`: those are the files an addon folder holds that the game loads; the
//! addon's README and `spec/` are not shipped. It writes `$OUT_DIR/addon.rs`, which
//! `src/install/embedded.rs` includes. The build fails, with a sentence saying why, when the
//! folder or its `.toc` is missing or holds no files.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

fn fail(message: &str) -> ! {
    eprintln!("error: the ForeverFriends addon cannot be embedded: {message}");
    exit(1)
}

fn main() {
    let Some(manifest) = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        fail("CARGO_MANIFEST_DIR is not set");
    };
    let Some(out_dir) = env::var_os("OUT_DIR").map(PathBuf::from) else {
        fail("OUT_DIR is not set");
    };
    let addon = manifest.join("../../addons/ForeverFriends");
    println!("cargo:rerun-if-changed={}", addon.display());
    println!("cargo:rerun-if-changed=build.rs");

    let entries = match fs::read_dir(&addon) {
        Ok(rd) => rd,
        Err(e) => fail(&format!("the folder {} cannot be read: {e}", addon.display())),
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".toc") || n.ends_with(".lua"))
        .collect();
    names.sort();
    if !names.iter().any(|n| n == "ForeverFriends.toc") {
        fail(&format!("{} has no ForeverFriends.toc", addon.display()));
    }

    let mut code = String::from("static FILES: &[(&str, &[u8])] = &[\n");
    for name in &names {
        let path: &Path = &addon.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        code.push_str(&format!(
            "    ({name:?}, include_bytes!({:?})),\n",
            path.to_string_lossy()
        ));
    }
    code.push_str("];\n");
    if let Err(e) = fs::write(out_dir.join("addon.rs"), code) {
        fail(&format!("the generated file cannot be written: {e}"));
    }
}
