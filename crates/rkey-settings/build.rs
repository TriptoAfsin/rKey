// SPDX-License-Identifier: GPL-3.0-or-later
fn main() {
    println!("cargo:rerun-if-changed=rkey-settings.rc");
    println!("cargo:rerun-if-changed=../../packaging/windows/rkey.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("rkey-settings.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
