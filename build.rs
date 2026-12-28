fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_cfe)");
    println!("cargo:rerun-if-env-changed=MCP_1C_EXTENSION_FILE");
    // Публичный исходный код собирается и без бинарного расширения.
    if let Some(path) = std::env::var_os("MCP_1C_EXTENSION_FILE") {
        let path = std::path::PathBuf::from(path);
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::copy(
            path,
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("service.cfe"),
        )
        .expect("Не удалось прочитать CFE");
        println!("cargo:rustc-cfg=has_cfe");
    }
}
