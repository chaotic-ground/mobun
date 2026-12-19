//! Mobun bundles a Lux project into one Lua file.

mod error;
mod graph;
mod project;

use std::{collections::BTreeMap, path::Path};

pub use error::Error;

/// The modules reachable from `entry` through static `require` calls, with their sources.
pub fn modules(project_dir: &Path, entry: &str) -> Result<BTreeMap<String, String>, Error> {
    let project = project::Project::load(project_dir)?;
    let graph = graph::Graph::build(&project, entry)?;
    Ok(graph
        .modules
        .into_iter()
        .map(|(name, module)| (name, module.source))
        .collect())
}
