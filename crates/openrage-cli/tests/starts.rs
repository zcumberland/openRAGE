//! Runs on every system, unlike the other tests here: it reads no configuration.

use std::process::Command;

#[test]
fn the_program_starts_and_names_its_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_openrage")).arg("--version").output().expect("openrage runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains(env!("CARGO_PKG_VERSION")));
}
