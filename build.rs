// Embute o ícone do Solas (assets/solas.ico) no executável.
fn main() {
    println!("cargo:rerun-if-changed=assets/solas.rc");
    println!("cargo:rerun-if-changed=assets/solas.ico");
    embed_resource::compile("assets/solas.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
