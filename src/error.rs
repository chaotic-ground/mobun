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

    #[error("bundling dependencies is not supported yet: {}", .0.join(", "))]
    #[diagnostic(help("for now Mobun bundles only projects without dependencies"))]
    HasDependencies(Vec<String>),

    #[error("module '{module}' is defined twice: {} and {}", first.display(), second.display())]
    DuplicateModule {
        module: String,
        first: PathBuf,
        second: PathBuf,
    },

    #[error("failed to read {}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
}
