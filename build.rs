use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let shader_dir = manifest_dir.join("shaders");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    println!("cargo:rerun-if-changed={}", shader_dir.display());
    for name in ["sprite.vert", "sprite.frag", "world.frag"] {
        let src = shader_dir.join(name);
        println!("cargo:rerun-if-changed={}", src.display());
        let dst = out_dir.join(format!("{name}.spv"));
        compile(&src, &dst);
    }
}

fn compile(src: &Path, dst: &Path) {
    // Target Vulkan 1.0 SPIR-V so EVERY Android 8..16 & Desktop GPU runs it with zero issues!
    let status = if Command::new("glslc").arg("--version").output().is_ok() {
        Command::new("glslc")
            .args(["-O", "--target-env=vulkan1.0", "-o"])
            .arg(dst)
            .arg(src)
            .status()
    } else {
        Command::new("glslangValidator")
            .args(["-V", "--target-env", "vulkan1.0", "-o"])
            .arg(dst)
            .arg(src)
            .status()
    }
    .expect("Failed to run GLSL compiler");
    assert!(status.success(), "Shader compile failed: {}", src.display());
}
