use std::process::Command;

pub fn emit_git_build_info() {
    let hash = resolve_git_hash();
    let dirty = resolve_git_dirty_flag();

    println!("cargo:rerun-if-env-changed=GIT_HASH");
    println!("cargo:rerun-if-env-changed=GIT_IS_DIRTY");
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-changed=../.git/index");

    println!("cargo:rustc-env=GIT_HASH={hash}");
    println!("cargo:rustc-env=GIT_IS_DIRTY={dirty}");
}

fn resolve_git_hash() -> String {
    std::env::var("GIT_HASH")
        .ok()
        .or_else(query_git_hash)
        .unwrap_or_else(|| "unknown".to_string())
}

fn query_git_hash() -> Option<String> {
    Command::new("git")
        .args(["rev-parse", "--short=8", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
}

fn resolve_git_dirty_flag() -> &'static str {
    match dirty_from_env().or_else(query_git_dirty) {
        Some(true) => "1",
        Some(false) => "0",
        None => "unknown",
    }
}

fn dirty_from_env() -> Option<bool> {
    match std::env::var("GIT_IS_DIRTY") {
        Ok(v) if v == "1" => Some(true),
        Ok(v) if v == "0" => Some(false),
        Ok(unknown) => {
            eprintln!("huh?: GIT_IS_DIRTY was set to {unknown}");
            None
        }
        Err(_) => None,
    }
}

fn query_git_dirty() -> Option<bool> {
    Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| !o.stdout.is_empty())
}
