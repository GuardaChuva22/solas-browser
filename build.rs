// Embute no executável o ícone (assets/solas.ico) e o motor de conectores nativos (tools/avora-bridge).
use std::io::Write;
use std::{env, fs, path::PathBuf, process::Command};

/// Compila a ponte em Go e a guarda compactada: o `solas.exe` sozinho já traz todos os conectores.
/// Sem Go instalado, o Solas compila do mesmo jeito e procura um `avora-bridge.exe` ao lado dele.
fn bridge() {
    println!("cargo:rerun-if-changed=tools/avora-bridge");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let exe = out.join("avora-bridge.exe");
    let _ = fs::remove_file(&exe);
    let built = Command::new("go")
        .args(["build", "-trimpath", "-ldflags=-s -w", "-o"]).arg(&exe).arg(".")
        .current_dir("tools/avora-bridge")
        .env("GOOS", "windows").env("GOARCH", "amd64").env("CGO_ENABLED", "0")
        .status().is_ok_and(|s| s.success());
    let raw = if built { fs::read(&exe).unwrap() } else {
        println!("cargo:warning=avora-bridge não compilou (Go ausente?): este solas.exe sai sem os conectores nativos embutidos");
        Vec::new()
    };
    let hash = raw.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(&raw).unwrap();
    fs::write(out.join("avora-bridge.gz"), gz.finish().unwrap()).unwrap();
    println!("cargo:rustc-env=BRIDGE_LEN={}", raw.len());
    println!("cargo:rustc-env=BRIDGE_ID={hash:016x}");
}

fn main() {
    bridge();
    println!("cargo:rerun-if-changed=assets/solas.rc");
    println!("cargo:rerun-if-changed=assets/solas.ico");
    embed_resource::compile("assets/solas.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
