fn main() {
    println!("cargo:rerun-if-changed=src/guard.cpp");
    cc::Build::new().cpp(true).file("src/guard.cpp").flag("/EHs").flag("/GR").static_crt(true).compile("il2guard");
}
