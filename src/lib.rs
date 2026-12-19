//! Mobun bundles a Lux project into one Lua file.

mod emit;
mod error;
mod graph;
mod project;
mod sync;
mod target;
mod transpile;

use std::path::Path;

pub use error::Error;
pub use target::{TARGETS, Target};

/// What to bundle and how.
#[derive(Debug, Clone)]
pub struct Options {
    /// The module to start from.
    pub entry: String,
    /// The Lua version of the install tree to read packages from, if there are several.
    pub lua_version: Option<String>,
    /// Fail instead of warning when a package is bundled in more than one version.
    pub strict: bool,
    /// The runtime to rewrite the code for; `None` keeps the code as written.
    pub target: Option<Target>,
    /// Install the project's dependencies before bundling, as `lx sync` does.
    pub sync: bool,
    /// When installing, require the lockfile to pin every dependency already.
    pub locked: bool,
}

/// A bundled program.
#[derive(Debug, Clone)]
pub struct Bundle {
    /// The Lua source of the bundle.
    pub code: String,
    /// Problems that did not stop the bundle.
    pub warnings: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            entry: "main".to_owned(),
            lua_version: None,
            strict: false,
            target: None,
            sync: true,
            locked: false,
        }
    }
}

/// Bundles the Lux project at `project_dir`.
///
/// # Errors
///
/// Fails if the directory is not a Lux project, if its dependencies cannot be installed or
/// bundled, if `strict` is set and a package would be bundled in several versions, if `entry`
/// is not one of its modules, or if a module cannot be read, parsed or rewritten for the
/// target.
pub fn bundle(project_dir: &Path, options: &Options) -> Result<Bundle, Error> {
    let lua_version = options.lua_version.as_deref();
    let project = project::Project::load(project_dir, |root| {
        if options.sync {
            sync::sync(project_dir, lua_version, options.locked)
        } else {
            project::installed_tree(&root.join(".lux"), lua_version)
        }
    })?;
    let target = options.target.as_ref();
    let graph = graph::Graph::build(&project, &options.entry, target)?;
    let duplicates: Vec<String> = graph
        .duplicates
        .iter()
        .map(|(name, versions)| {
            let versions: Vec<String> = versions
                .iter()
                .map(|(version, dependents)| {
                    let dependents: Vec<&str> = dependents.iter().map(String::as_str).collect();
                    format!("{version} (required by {})", dependents.join(", "))
                })
                .collect();
            format!(
                "package '{name}' is bundled in several versions: {}",
                versions.join("; ")
            )
        })
        .collect();
    if options.strict && !duplicates.is_empty() {
        return Err(Error::DuplicateVersions(duplicates));
    }
    Ok(Bundle {
        code: emit::emit(&graph),
        warnings: duplicates,
    })
}
