fn main() {
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    let lock = std::fs::read_to_string("../../Cargo.lock").unwrap_or_default();
    println!("cargo:rustc-env=DIVE_COMMIT={}", dive_commit(&lock));
    tauri_build::build()
}

fn dive_commit(lock: &str) -> String {
    lock.split("[[package]]")
        .find(|block| block.contains("name = \"dive-runtime\""))
        .and_then(|block| block.lines().find(|line| line.starts_with("source = ")))
        .and_then(|line| line.trim_end_matches('"').rsplit('#').next())
        .map(|sha| sha.chars().take(12).collect())
        .unwrap_or_else(|| "unknown".to_string())
}
