use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use lux_lib::{lockfile::Lockfile, rockspec::Rockspec};

use crate::Error;

/// Source directories Lux searches for modules when `lux.toml` lists none.
const SOURCE_DIRS: [&str; 2] = ["src", "lua"];

/// A module file of an installed package.
pub struct Source {
    pub path: PathBuf,
    /// The package as `name@version`.
    pub package: String,
}

pub struct Project {
    /// The project's own modules, by Lua module name.
    pub modules: BTreeMap<String, PathBuf>,
    /// Modules of the installed packages, by Lua module name.
    pub packages: BTreeMap<String, Vec<Source>>,
}

impl Project {
    pub fn load(dir: &Path, lua_version: Option<&str>) -> Result<Self, Error> {
        let project = lux_lib::project::Project::from_exact(dir)?
            .ok_or_else(|| Error::NotAProject(dir.to_path_buf()))?;
        let has_dependencies = project
            .toml()
            .into_local()?
            .dependencies()
            .current_platform()
            .iter()
            .any(|dependency| dependency.name().to_string() != "lua");

        let mut modules = BTreeMap::new();
        for source_dir in SOURCE_DIRS {
            collect_modules(&project.root().join(source_dir), &mut modules)?;
        }
        let packages = if has_dependencies {
            load_packages(&project.root().join(".lux"), lua_version)?
        } else {
            BTreeMap::new()
        };
        Ok(Self { modules, packages })
    }
}

/// Reads the modules of every package in the project's install tree.
fn load_packages(
    lux_dir: &Path,
    lua_version: Option<&str>,
) -> Result<BTreeMap<String, Vec<Source>>, Error> {
    let tree = tree_dir(lux_dir, lua_version)?;
    let lockfile = Lockfile::load(tree.join("lux.lock"))?;
    let mut packages: BTreeMap<String, Vec<Source>> = BTreeMap::new();
    for (id, package) in lockfile.rocks() {
        let name = package.name().to_string();
        let version = package.version().to_string();
        let root = tree.join(format!("{id}-{name}@{version}"));
        if has_files(&root.join("lib")) {
            return Err(Error::NativePackage(name));
        }
        let mut modules = BTreeMap::new();
        collect_modules(&root.join("src"), &mut modules)?;
        for (module, path) in modules {
            packages.entry(module).or_default().push(Source {
                path,
                package: format!("{name}@{version}"),
            });
        }
    }
    Ok(packages)
}

/// The install tree Lux keeps for one Lua version under `.lux/`.
fn tree_dir(lux_dir: &Path, lua_version: Option<&str>) -> Result<PathBuf, Error> {
    if let Some(version) = lua_version {
        let tree = lux_dir.join(version);
        return if tree.join("lux.lock").is_file() {
            Ok(tree)
        } else {
            Err(Error::NotInstalled)
        };
    }
    let mut trees: Vec<PathBuf> = fs::read_dir(lux_dir)
        .map_err(|_| Error::NotInstalled)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.join("lux.lock").is_file())
        .collect();
    match trees.len() {
        0 => Err(Error::NotInstalled),
        1 => Ok(trees.remove(0)),
        _ => Err(Error::AmbiguousTree(
            trees
                .iter()
                .filter_map(|tree| tree.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect(),
        )),
    }
}

fn has_files(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

fn collect_modules(
    source_dir: &Path,
    modules: &mut BTreeMap<String, PathBuf>,
) -> Result<(), Error> {
    if !source_dir.is_dir() {
        return Ok(());
    }
    let mut pending = vec![source_dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir).map_err(|source| Error::Read {
            path: dir.clone(),
            source,
        })?;
        for entry in entries {
            let path = entry
                .map_err(|source| Error::Read {
                    path: dir.clone(),
                    source,
                })?
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "lua") {
                let module = module_name(source_dir, &path);
                if let Some(first) = modules.insert(module.clone(), path.clone()) {
                    return Err(Error::DuplicateModule {
                        module,
                        first,
                        second: path,
                    });
                }
            }
        }
    }
    Ok(())
}

/// `a/b.lua` is `a.b`, and `a/init.lua` is `a`.
fn module_name(source_dir: &Path, file: &Path) -> String {
    let relative = file
        .strip_prefix(source_dir)
        .unwrap_or(file)
        .with_extension("");
    let mut parts: Vec<String> = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.len() > 1 && parts.last().is_some_and(|last| last == "init") {
        parts.pop();
    }
    parts.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_modules_like_lua_does() {
        let src = Path::new("/p/src");
        assert_eq!(module_name(src, Path::new("/p/src/main.lua")), "main");
        assert_eq!(module_name(src, Path::new("/p/src/a/b.lua")), "a.b");
        assert_eq!(module_name(src, Path::new("/p/src/a/init.lua")), "a");
        assert_eq!(module_name(src, Path::new("/p/src/init.lua")), "init");
    }
}
