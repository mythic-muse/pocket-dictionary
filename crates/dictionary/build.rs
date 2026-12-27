// The runtime's libbread-app.so is found where bread-app-runtime installs it.
fn main() {
    println!("cargo:rustc-link-arg-bins=-Wl,--enable-new-dtags,-rpath,/opt/lib/bread-app-runtime");
}
