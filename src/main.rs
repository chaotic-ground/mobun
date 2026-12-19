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
        /// The Lua version of the install tree, if the project has several.
        #[arg(long)]
        lua_version: Option<String>,
        /// Fail if a package would be bundled in more than one version.
        #[arg(long)]
        strict: bool,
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
            lua_version,
            strict,
            output,
        } => {
            let options = mobun::Options {
                entry,
                lua_version,
                strict,
            };
            let bundle = mobun::bundle(&project, &options)?;
            for warning in &bundle.warnings {
                eprintln!("warning: {warning}");
            }
            match output {
                Some(path) => fs::write(path, bundle.code).into_diagnostic()?,
                None => print!("{}", bundle.code),
            }
        }
    }
    Ok(())
}
