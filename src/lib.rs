//! Mobun bundles a Lux project into one Lua file.

mod emit;
mod error;
mod graph;
mod project;

use std::path::Path;

pub use error::Error;

/// Bundles the Lux project at `project_dir`, starting from the module `entry`.
pub fn bundle(project_dir: &Path, entry: &str) -> Result<String, Error> {
    let project = project::Project::load(project_dir)?;
    let graph = graph::Graph::build(&project, entry)?;
    Ok(emit::emit(&graph))
}
