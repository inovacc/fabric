use std::process::ExitCode;

fn main() -> ExitCode {
    let args = std::env::args_os();
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            eprintln!("SPEC.CLI.CURRENT_DIRECTORY: {error}");
            return ExitCode::from(2);
        }
    };
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    fabric::run(args, &cwd, &mut stdout, &mut stderr)
}

