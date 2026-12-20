//! Mobun bundles a Lux project into one Lua file.

mod emit;
mod error;
mod graph;
mod luau;
mod polyfill;
mod project;
mod shim;
mod sync;
mod target;
mod transpile;

use std::path::Path;

pub use error::Error;
pub use target::{Bitwise, Library, Syntax, TARGETS, Target};

/// Parses Lua 5.4 and older; `full_moon::parse` would also read Luau, which a dependency enables,
/// and its `::` type assertion swallows a label that follows an expression.
fn parse(code: &str) -> Result<full_moon::ast::Ast, Vec<full_moon::Error>> {
    full_moon::parse_fallible(code, full_moon::LuaVersion::lua54()).into_result()
}

/// What to bundle and how.
#[derive(Debug, Clone)]
pub struct Options {
    /// The module to start from.
    pub entry: String,
    /// Module patterns to bundle besides those `include` in `lux.toml` names, for `require`
    /// calls with computed names. A trailing `*` matches every module whose name starts with the rest.
    pub include: Vec<String>,
    /// The Lua version of the install tree to read packages from, if there are several.
    pub lua_version: Option<String>,
    /// Which versions of each package to bundle.
    pub versions: Versions,
    /// Fail instead of warning when a package is bundled in more than one version.
    pub strict: bool,
    /// The runtime to rewrite the code for; `None` keeps the code as written.
    pub target: Option<Target>,
    /// Install the project's dependencies before bundling, as `lx sync` does.
    pub sync: bool,
    /// When installing, require the lockfile to pin every dependency already.
    pub locked: bool,
}

/// Which versions of a package go into the bundle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Versions {
    /// The versions `lux.lock` pins, as `lx run` would load them.
    #[default]
    Locked,
    /// The newest version among those compatible by Cargo's rules,
    /// though `LuaRocks` versions do not promise semantic versioning.
    Unify,
}

/// A bundled program.
#[derive(Debug, Clone)]
pub struct Bundle {
    /// The Lua source of the bundle.
    pub code: String,
    /// Problems that did not stop the bundle.
    pub warnings: Vec<String>,
    /// Package versions that [`Versions::Unify`] replaced, and with what.
    pub unified: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            entry: "main".to_owned(),
            include: Vec::new(),
            lua_version: None,
            versions: Versions::Locked,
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
/// Fails if the project or its dependencies cannot be loaded, synced or bundled,
/// if a module cannot be found, read, parsed or rewritten, or on duplicates with `strict`.
pub fn bundle(project_dir: &Path, options: &Options) -> Result<Bundle, Error> {
    let lua_version = options.lua_version.as_deref();
    let mut project = project::Project::load(project_dir, |root| {
        if options.sync {
            sync::sync(project_dir, lua_version, options.locked)
        } else {
            project::installed_tree(&root.join(".lux"), lua_version)
        }
    })?;
    let unified = if options.versions == Versions::Unify {
        project.unify()
    } else {
        Vec::new()
    };
    let target = options.target.as_ref();
    let include: Vec<String> = project
        .include
        .iter()
        .chain(&options.include)
        .cloned()
        .collect();
    let graph = graph::Graph::build(&project, &options.entry, &include, target)?;
    let mut warnings = Vec::new();
    if include.is_empty() {
        warnings.extend(graph.dynamic.iter().map(|call| {
            let path = call.path.strip_prefix(project_dir).unwrap_or(&call.path);
            format!(
                "{}:{}: cannot tell which module this `require` loads, so it is left to the host; \
                 list the modules it may load under `include` in the `[mobun]` table of lux.toml",
                path.display(),
                call.line
            )
        }));
    }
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
    warnings.extend(duplicates);
    Ok(Bundle {
        code: emit::emit(&graph, target),
        warnings,
        unified: unified
            .into_iter()
            .map(|unified| {
                let replaced = format!("using {} in place of {}", unified.to, unified.from);
                if unified.dependents.is_empty() {
                    return replaced;
                }
                let dependents: Vec<&str> = unified.dependents.iter().map(String::as_str).collect();
                format!("{replaced} (required by {})", dependents.join(", "))
            })
            .collect(),
    })
}
