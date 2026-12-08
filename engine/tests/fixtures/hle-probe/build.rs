fn main() {
    println!("cargo:rustc-link-arg-cdylib=/DELAYLOAD:vaca-probe-delayed.dll");
    println!("cargo:rustc-link-lib=delayimp");
}
