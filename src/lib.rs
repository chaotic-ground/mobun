//! Mobun bundles a Lux project into one Lua file.

mod emit;
mod error;
mod graph;
mod project;

use std::path::Path;

pub use error::Error;

/// What to bundle and how.
#[derive(Debug, Clone)]
pub struct Options {
    /// The module to start from.
    pub entry: String,
    /// The Lua version of the install tree to read packages from, if there are several.
    pub lua_version: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            entry: "main".to_owned(),
            lua_version: None,
        }
    }
}

/// Bundles the Lux project at `project_dir`.
///
/// # Errors
///
/// Fails if the directory is not a Lux project, if its dependencies are not installed or
/// cannot be bundled, if `entry` is not one of its modules, or if a module cannot be read,
/// parsed or bundled.
pub fn bundle(project_dir: &Path, options: &Options) -> Result<String, Error> {
    let project = project::Project::load(project_dir, options.lua_version.as_deref())?;
    let graph = graph::Graph::build(&project, &options.entry)?;
    Ok(emit::emit(&graph))
}
