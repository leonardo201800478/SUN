fn main() {
    slint_build::compile("ui/main.slint")
        .expect("failed to compile SUN V2 desktop UI");
}
