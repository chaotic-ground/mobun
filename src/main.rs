use std::{fs, path::PathBuf};

use clap::{Parser, Subcommand};
use miette::{IntoDiagnostic, Result};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Bundle a Lux project into one Lua file.
    Build {
        /// The project directory.
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The module to start from.
        #[arg(long, default_value = "main")]
        entry: String,
        /// Where to write the bundle; standard output if omitted.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Build {
            project,
            entry,
            output,
        } => {
            let bundle = mobun::bundle(&project, &entry)?;
            match output {
                Some(path) => fs::write(path, bundle).into_diagnostic()?,
                None => print!("{bundle}"),
            }
        }
    }
    Ok(())
}
