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
        /// Also bundle this module, for `require` calls with computed names; a trailing `*`
        /// takes every module under a prefix. Adds to `include` in lux.toml.
        #[arg(long, value_name = "MODULE")]
        include: Vec<String>,
        /// The Lua version of the install tree, if the project has several.
        #[arg(long)]
        lua_version: Option<String>,
        /// Fail if a package would be bundled in more than one version.
        #[arg(long)]
        strict: bool,
        /// The runtime to rewrite the code for: lua5.1, lua5.2, lua5.3, lua5.4, luajit2.0 or luajit2.1.
        #[arg(long)]
        target: Option<mobun::Target>,
        /// Bundle the packages already installed instead of installing them first.
        #[arg(long, conflicts_with = "locked")]
        no_sync: bool,
        /// Install only what the lockfile pins; fail if it is out of date.
        #[arg(long)]
        locked: bool,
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
            include,
            lua_version,
            strict,
            target,
            no_sync,
            locked,
            output,
        } => {
            let options = mobun::Options {
                entry,
                include,
                lua_version,
                strict,
                target,
                sync: !no_sync,
                locked,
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
