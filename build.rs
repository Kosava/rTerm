fn main() {
    // "fluent" stil; svetla/tamna varijanta se bira u toku rada prema temi
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/main.slint", config).expect("Slint build failed");
}
