use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ui/");
    println!("cargo:rerun-if-changed=assets/sun.ico");
    println!("cargo:rerun-if-changed=assets/sun.png");
    println!("cargo:rerun-if-changed=assets/sun.rc");

    slint_build::compile("ui/main.slint").expect("failed to compile SUN desktop UI");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
}

fn embed_windows_resources() {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR must be set"));
    let rc_path = manifest_dir.join("assets").join("sun.rc");
    let res_path = out_dir.join("sun.res");

    let Some(rc_exe) = find_windows_rc_exe() else {
        println!(
            "cargo:warning=rc.exe not found; skipping Windows Explorer icon/version resource embedding"
        );
        return;
    };

    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status();

    match status {
        Ok(exit) if exit.success() && res_path.exists() => {
            println!(
                "cargo:rustc-link-arg-bin=sun-desktop={}",
                res_path.display()
            );
        }
        Ok(exit) => {
            println!("cargo:warning=rc.exe failed with status {exit}; skipping resource embedding");
        }
        Err(error) => {
            println!(
                "cargo:warning=failed to invoke rc.exe ({error}); skipping resource embedding"
            );
        }
    }
}

fn find_windows_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe")
        .arg("/?")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
    {
        return Some(PathBuf::from("rc.exe"));
    }

    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_root) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver_dir in versions {
            let candidate = ver_dir.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
