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
    Project(Box<lux_lib::project::Error>),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Toml(Box<lux_lib::rockspec::toml::Error>),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Lockfile(Box<lux_lib::lockfile::Error>),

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

impl From<lux_lib::project::Error> for Error {
    fn from(error: lux_lib::project::Error) -> Self {
        Self::Project(Box::new(error))
    }
}

impl From<lux_lib::rockspec::toml::Error> for Error {
    fn from(error: lux_lib::rockspec::toml::Error) -> Self {
        Self::Toml(Box::new(error))
    }
}

impl From<lux_lib::lockfile::Error> for Error {
    fn from(error: lux_lib::lockfile::Error) -> Self {
        Self::Lockfile(Box::new(error))
    }
}
