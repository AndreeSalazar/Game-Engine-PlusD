mod platform;

use std::process::ExitCode;

fn main() -> ExitCode {
    match platform::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Game PlusD: {error}");
            ExitCode::FAILURE
        }
    }
}
