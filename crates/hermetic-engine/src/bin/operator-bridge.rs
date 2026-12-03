#![cfg(any(target_os = "macos", target_os = "linux"))]

fn main() {
    #[cfg(target_os = "macos")]
    if ensure_macos_service() {
        return;
    }
    if let Err(error) = hermetic_engine::operator_service::run() {
        eprintln!("operator bridge: {error}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
fn ensure_macos_service() -> bool {
    let mut arguments = std::env::args_os();
    let _program = arguments.next();
    if arguments.next().as_deref() == Some(std::ffi::OsStr::new("--ensure-service")) {
        let Some(root) = arguments.next() else {
            eprintln!("operator bridge: --ensure-service requires a runtime root");
            std::process::exit(1);
        };
        let result = std::env::current_exe()
            .map_err(|error| error.to_string())
            .and_then(|helper| {
                hermetic_service_supervision::ensure_service(
                    &std::path::PathBuf::from(root),
                    hermetic_service_supervision::fake_secrets_requested(),
                    &helper,
                )
            });
        match result {
            Ok(_) => println!("operator service ready"),
            Err(error) => {
                eprintln!("operator bridge: {error}");
                std::process::exit(1);
            }
        }
        return true;
    }
    false
}
