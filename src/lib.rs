//! Mobun bundles a Lux project into one Lua file.

mod emit;
mod error;
mod graph;
mod project;

use std::path::Path;

pub use error::Error;

/// Bundles the Lux project at `project_dir`, starting from the module `entry`.
///
/// # Errors
///
/// Fails if the directory is not a Lux project, if the project has dependencies,
/// if `entry` is not one of its modules, or if a module cannot be read or parsed.
pub fn bundle(project_dir: &Path, entry: &str) -> Result<String, Error> {
    let project = project::Project::load(project_dir)?;
    let graph = graph::Graph::build(&project, entry)?;
    Ok(emit::emit(&graph))
}
