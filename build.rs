fn main() {
    println!("cargo:rerun-if-changed=RIFT.ico");
    println!("cargo:rerun-if-changed=rift.rc");
    embed_resource::compile("rift.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
