use std::path::PathBuf;

use miette::Diagnostic;
use thiserror::Error;

#[derive(Debug, Error, Diagnostic)]
#[non_exhaustive]
pub enum Error {
    #[error("no lux.toml in {}", .0.display())]
    #[diagnostic(help("run mobun in a Lux project, or pass its directory"))]
    NotAProject(PathBuf),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Project(#[from] lux_lib::project::Error),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Toml(#[from] lux_lib::rockspec::toml::Error),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Lockfile(#[from] lux_lib::lockfile::Error),

    #[error("the project's dependencies are not installed")]
    #[diagnostic(help("run `lx sync` first"))]
    NotInstalled,

    #[error("the project is installed for several Lua versions: {}", .0.join(", "))]
    #[diagnostic(help("pick one with --lua-version"))]
    AmbiguousTree(Vec<String>),

    #[error("package '{0}' contains native libraries, which cannot be bundled")]
    NativePackage(String),

    #[error("module '{module}' comes from more than one package: {}", .owners.join(", "))]
    #[diagnostic(help("bundling several versions of a package is not supported yet"))]
    ConflictingModule { module: String, owners: Vec<String> },

    #[error("module '{module}' is defined twice: {} and {}", first.display(), second.display())]
    DuplicateModule {
        module: String,
        first: PathBuf,
        second: PathBuf,
    },

    #[error("entry module '{0}' is not in the project")]
    #[diagnostic(help("pass the module to start from with --entry"))]
    EntryNotFound(String),

    #[error("failed to read {}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("failed to parse {}:\n{}", path.display(), messages.join("\n"))]
    Parse {
        path: PathBuf,
        messages: Vec<String>,
    },
}
