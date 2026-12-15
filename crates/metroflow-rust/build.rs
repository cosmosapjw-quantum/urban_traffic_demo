// Builds the opt-in CUDA distance-transform kernel (cargo feature `gpu-cuda`, Q12) with nvcc.
// Without the feature this script does nothing, so the default CPU build is unchanged.
// CUDA_HOME (default /usr/local/cuda) and METROFLOW_CUDA_ARCH (default sm_86) select the toolkit.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/gpu/edt.cu");
    println!("cargo:rerun-if-env-changed=CUDA_HOME");
    println!("cargo:rerun-if-env-changed=METROFLOW_CUDA_ARCH");
    if env::var_os("CARGO_FEATURE_GPU_CUDA").is_none() {
        return;
    }
    let cuda = PathBuf::from(env::var("CUDA_HOME").unwrap_or_else(|_| "/usr/local/cuda".into()));
    let arch = env::var("METROFLOW_CUDA_ARCH").unwrap_or_else(|_| "sm_86".into());
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let obj = out.join("mf_edt.o");
    let status = Command::new(cuda.join("bin/nvcc"))
        .args(["-O3", "-std=c++17", &format!("-arch={arch}"), "-Xcompiler", "-fPIC", "-c", "src/gpu/edt.cu", "-o"])
        .arg(&obj)
        .status()
        .expect("gpu-cuda: nvcc not found (set CUDA_HOME)");
    assert!(status.success(), "gpu-cuda: nvcc failed");
    let lib = out.join("libmf_edt.a");
    let status = Command::new("ar").arg("crs").arg(&lib).arg(&obj).status().expect("gpu-cuda: ar not found");
    assert!(status.success(), "gpu-cuda: ar failed");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=mf_edt");
    println!("cargo:rustc-link-search=native={}", cuda.join("lib64").display());
    println!("cargo:rustc-link-lib=static=cudart_static");
    for lib in ["dl", "rt", "pthread", "stdc++"] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
}
