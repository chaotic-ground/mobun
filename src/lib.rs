//! Mobun bundles a Lux project into one Lua file.

mod error;
mod project;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub use error::Error;

/// Lists the Lua modules of the Lux project at `project_dir`, by module name.
pub fn modules(project_dir: &Path) -> Result<BTreeMap<String, PathBuf>, Error> {
    Ok(project::Project::load(project_dir)?.modules)
}
