//! Mobun bundles a Lux project into one Lua file.

mod error;
mod graph;
mod project;

use std::{collections::BTreeMap, path::Path};

pub use error::Error;

/// The modules reachable from `entry` through static `require` calls, with their sources.
///
/// # Errors
///
/// Fails if the directory is not a Lux project, if the project has dependencies,
/// if `entry` is not one of its modules, or if a module cannot be read or parsed.
pub fn modules(project_dir: &Path, entry: &str) -> Result<BTreeMap<String, String>, Error> {
    let project = project::Project::load(project_dir)?;
    let graph = graph::Graph::build(&project, entry)?;
    Ok(graph
        .modules
        .into_iter()
        .map(|(name, module)| (name, module.source))
        .collect())
}
