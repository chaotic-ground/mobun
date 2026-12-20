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

    #[error(transparent)]
    #[diagnostic(transparent)]
    Workspace(Box<lux_lib::workspace::Error>),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Config(Box<lux_lib::config::Error>),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Sync(Box<lux_lib::drivers::sync::Error>),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Tree(Box<lux_lib::workspace::TreeError>),

    #[error("unknown Lua version: {0}")]
    LuaVersion(String),

    #[error("failed to start the async runtime")]
    Runtime(#[source] std::io::Error),

    #[error("the project's dependencies are not installed")]
    #[diagnostic(help("let Mobun install them, or run `lx sync` first"))]
    NotInstalled,

    #[error("the project is installed for several Lua versions: {}", .0.join(", "))]
    #[diagnostic(help("pick one with --lua-version"))]
    AmbiguousTree(Vec<String>),

    #[error("package '{0}' contains native libraries, which cannot be bundled")]
    NativePackage(String),

    #[error("{}", .0.join("\n"))]
    #[diagnostic(help("each version keeps its own state; align the dependencies to share one"))]
    DuplicateVersions(Vec<String>),

    #[error("module '{module}' is defined twice: {} and {}", first.display(), second.display())]
    DuplicateModule {
        module: String,
        first: PathBuf,
        second: PathBuf,
    },

    #[error("invalid Mobun settings in {}: {message}", path.display())]
    Settings { path: PathBuf, message: String },

    #[error("no module matches '{0}' from `include`")]
    #[diagnostic(help(
        "name a module of the project or its dependencies; end a prefix with `*` to take every module under it"
    ))]
    IncludeNotFound(String),

    #[error("entry module '{0}' is not in the project")]
    #[diagnostic(help("pass the module to start from with --entry"))]
    EntryNotFound(String),

    #[error("failed to read {}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("cannot rewrite {} for the target:\n{}", path.display(), messages.join("\n"))]
    Transpile {
        path: PathBuf,
        messages: Vec<String>,
    },

    #[error("cannot transpile the Luau in {}", path.display())]
    Luau {
        path: PathBuf,
        #[source]
        #[diagnostic_source]
        source: kalua::Error,
    },

    #[error("invalid target profile {}: {message}", path.display())]
    Profile { path: PathBuf, message: String },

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

impl From<lux_lib::workspace::Error> for Error {
    fn from(error: lux_lib::workspace::Error) -> Self {
        Self::Workspace(Box::new(error))
    }
}

impl From<lux_lib::config::Error> for Error {
    fn from(error: lux_lib::config::Error) -> Self {
        Self::Config(Box::new(error))
    }
}

impl From<lux_lib::drivers::sync::Error> for Error {
    fn from(error: lux_lib::drivers::sync::Error) -> Self {
        Self::Sync(Box::new(error))
    }
}

impl From<lux_lib::workspace::TreeError> for Error {
    fn from(error: lux_lib::workspace::TreeError) -> Self {
        Self::Tree(Box::new(error))
    }
}
