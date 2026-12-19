use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let Some(entry) = env::args().nth(1) else {
        eprintln!("usage: mobun <entry.lua>");
        return ExitCode::FAILURE;
    };
    let source = match fs::read_to_string(&entry) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("mobun: {entry}: {err}");
            return ExitCode::FAILURE;
        }
    };
    match full_moon::parse(&source) {
        Ok(ast) => {
            print!("{ast}");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in errors {
                eprintln!("mobun: {entry}: {error}");
            }
            ExitCode::FAILURE
        }
    }
}
