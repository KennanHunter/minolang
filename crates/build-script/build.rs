// Bypass of the fact we can't actually depend on the crate we're building
mod build_script {
    include!("./src/lib.rs");
}

fn main() {
    build_script::emit_git_build_info();
}
