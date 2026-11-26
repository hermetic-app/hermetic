#![cfg(target_os = "macos")]

fn main() {
    if let Err(error) = hermetic_engine::operator_service::run() {
        eprintln!("operator bridge: {error}");
        std::process::exit(1);
    }
}
