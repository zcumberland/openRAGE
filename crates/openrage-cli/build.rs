fn main() {
    let target = |name: &str| std::env::var(format!("CARGO_CFG_TARGET_{name}")).unwrap_or_default();
    if target("OS") != "windows" {
        return;
    }
    // The logo as the program icon in Explorer.
    winresource::WindowsResource::new()
        .set_icon("../../packaging/openrage.ico")
        .compile()
        .expect("Windows resources must compile");
    // The main thread gets 8 MiB of stack, as on Linux, instead of Windows' 1 MiB: an unoptimised build needs
    // more than that to build the command-line definition, and ended before reading its arguments.
    let stack = if target("ENV") == "msvc" { "/STACK:8388608" } else { "-Wl,--stack,8388608" };
    println!("cargo:rustc-link-arg-bins={stack}");
}
