use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fs,
    path::{Path, PathBuf},
};

use lux_lib::{
    lockfile::{LockedPackage, Lockfile},
    package::Version,
    rockspec::Rockspec,
};

use crate::Error;

/// Source directories Lux searches for modules when `lux.toml` lists none.
const SOURCE_DIRS: [&str; 2] = ["src", "lua"];

/// A project may write modules in Luau, which Mobun transpiles. Lux installs packages
/// already transpiled, so their trees hold only Lua.
const PROJECT_EXTENSIONS: [&str; 2] = ["lua", "luau"];
const PACKAGE_EXTENSIONS: [&str; 1] = ["lua"];

/// An installed package, identified as `name@version`.
pub struct Package {
    pub name: String,
    pub version: Version,
    /// The package's modules, by Lua module name.
    pub modules: BTreeMap<String, PathBuf>,
    /// The packages this one depends on, as `name@version`.
    pub dependencies: BTreeSet<String>,
}

pub struct Project {
    /// The project's own modules, by Lua module name.
    pub modules: BTreeMap<String, PathBuf>,
    /// The packages the project depends on directly, as `name@version`.
    pub dependencies: BTreeSet<String>,
    /// Every installed package, by `name@version`.
    pub packages: BTreeMap<String, Package>,
    /// Module patterns from `include` in the `[mobun]` table of `lux.toml`.
    pub include: Vec<String>,
}

impl Project {
    /// Loads the project at `dir`. If it has dependencies, `tree` gives their install tree
    /// from the project root.
    pub fn load(
        dir: &Path,
        tree: impl FnOnce(&Path) -> Result<PathBuf, Error>,
    ) -> Result<Self, Error> {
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
            collect_modules(
                &project.root().join(source_dir),
                &PROJECT_EXTENSIONS,
                &mut modules,
            )?;
        }
        let mut loaded = Self {
            modules,
            dependencies: BTreeSet::new(),
            packages: BTreeMap::new(),
            include: read_include(&project.toml_path())?,
        };
        if has_dependencies {
            loaded.load_packages(&tree(project.root())?)?;
        }
        Ok(loaded)
    }

    /// Reads every package in the project's install tree.
    /// Lux may install one version twice under different IDs; those become one package.
    fn load_packages(&mut self, tree: &Path) -> Result<(), Error> {
        let lockfile = Lockfile::load(tree.join("lux.lock"))?;
        let label = |package: &LockedPackage| format!("{}@{}", package.name(), package.version());
        for (id, package) in lockfile.rocks() {
            let name = package.name().to_string();
            let root = tree.join(format!("{id}-{}", label(package)));
            if has_files(&root.join("lib")) {
                return Err(Error::NativePackage(name));
            }
            let dependencies = package
                .dependencies()
                .into_iter()
                .filter_map(|id| lockfile.get(id))
                .map(label);
            match self.packages.entry(label(package)) {
                Entry::Occupied(mut entry) => entry.get_mut().dependencies.extend(dependencies),
                Entry::Vacant(entry) => {
                    let mut modules = BTreeMap::new();
                    collect_modules(&root.join("src"), &PACKAGE_EXTENSIONS, &mut modules)?;
                    entry.insert(Package {
                        name,
                        version: package.version().clone(),
                        modules,
                        dependencies: dependencies.collect(),
                    });
                }
            }
        }
        self.dependencies = lockfile
            .entrypoints()
            .into_iter()
            .map(|(_, package)| label(package))
            .collect();
        Ok(())
    }
}

/// Reads `include` from the `[mobun]` table, which Lux leaves alone.
fn read_include(toml_path: &Path) -> Result<Vec<String>, Error> {
    let invalid = |message: String| Error::Settings {
        path: toml_path.to_path_buf(),
        message,
    };
    let table: toml::Table = fs::read_to_string(toml_path)
        .map_err(|source| Error::Read {
            path: toml_path.to_path_buf(),
            source,
        })?
        .parse()
        .map_err(|error: toml::de::Error| invalid(error.message().to_owned()))?;
    let Some(mobun) = table.get("mobun") else {
        return Ok(Vec::new());
    };
    let include = mobun
        .as_table()
        .ok_or_else(|| invalid("`mobun` must be a table".to_owned()))?
        .get("include");
    let Some(include) = include else {
        return Ok(Vec::new());
    };
    let not_strings = || invalid("`mobun.include` must be an array of module names".to_owned());
    include
        .as_array()
        .ok_or_else(not_strings)?
        .iter()
        .map(|pattern| pattern.as_str().map(str::to_owned).ok_or_else(not_strings))
        .collect()
}

/// A package version that `--unify` replaced with a newer compatible one.
pub struct Unified {
    /// The replaced package, as `name@version`.
    pub from: String,
    /// The package that replaced it, as `name@version`.
    pub to: String,
    /// Who depended on the replaced package.
    pub dependents: BTreeSet<String>,
}

impl Project {
    /// Replaces each package with the newest installed version Cargo's rules call compatible.
    /// Versions that are not numeric are left alone.
    pub fn unify(&mut self) -> Vec<Unified> {
        let mut newest: BTreeMap<String, String> = BTreeMap::new();
        for (label, package) in &self.packages {
            let Some(version) = numeric(&package.version) else {
                continue;
            };
            let newer = self
                .packages
                .iter()
                .filter(|(_, other)| other.name == package.name)
                .filter_map(|(other_label, other)| {
                    Some((numeric(&other.version)?, &other.version, other_label))
                })
                .filter(|(other, _, _)| compatible(&version, other))
                .max_by(|a, b| a.1.cmp(b.1));
            if let Some((_, _, newest_label)) = newer
                && newest_label != label
            {
                newest.insert(label.clone(), newest_label.clone());
            }
        }
        for from in newest.keys() {
            self.packages.remove(from);
        }
        let mut unified = Vec::new();
        for (from, to) in newest {
            let mut dependents = BTreeSet::new();
            if self.dependencies.remove(&from) {
                self.dependencies.insert(to.clone());
                dependents.insert("the project".to_owned());
            }
            for (label, package) in &mut self.packages {
                if package.dependencies.remove(&from) {
                    package.dependencies.insert(to.clone());
                    dependents.insert(label.clone());
                }
            }
            unified.push(Unified {
                from,
                to,
                dependents,
            });
        }
        unified
    }
}

/// The `major.minor.patch` of a numeric `LuaRocks` version, without its revision.
fn numeric(version: &Version) -> Option<semver::Version> {
    let Version::SemVer(_) = version else {
        return None;
    };
    let parsed = semver::Version::parse(&version.to_version_string()).ok()?;
    Some(semver::Version::new(
        parsed.major,
        parsed.minor,
        parsed.patch,
    ))
}

/// Whether `newer` can stand in for `version`, as `^version` allows in Cargo.
fn compatible(version: &semver::Version, newer: &semver::Version) -> bool {
    semver::Comparator {
        op: semver::Op::Caret,
        major: version.major,
        minor: Some(version.minor),
        patch: Some(version.patch),
        pre: semver::Prerelease::EMPTY,
    }
    .matches(newer)
}

/// The install tree Lux keeps for one Lua version under `.lux/`.
pub fn installed_tree(lux_dir: &Path, lua_version: Option<&str>) -> Result<PathBuf, Error> {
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
    extensions: &[&str],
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
            } else if path
                .extension()
                .is_some_and(|ext| extensions.iter().any(|known| ext == *known))
            {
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

    fn version(text: &str) -> semver::Version {
        numeric(&Version::parse(text).unwrap()).unwrap()
    }

    #[test]
    fn treats_versions_as_cargo_does() {
        let compatible = |a, b| compatible(&version(a), &version(b));
        assert!(compatible("1.0.0-1", "1.2.0-1"));
        assert!(compatible("1.2.0-1", "1.2.0-3"));
        assert!(!compatible("1.0.0-1", "2.0.0-1"));
        assert!(!compatible("1.2.0-1", "1.0.0-1"));
        assert!(compatible("0.2.0-1", "0.2.5-1"));
        assert!(!compatible("0.2.0-1", "0.3.0-1"));
        assert!(!compatible("0.0.1-1", "0.0.2-1"));
        assert!(compatible("2.1.0.10-1", "2.1.1-1"));
    }

    #[test]
    fn leaves_other_versions_alone() {
        assert!(numeric(&Version::parse("scm-1").unwrap()).is_none());
        assert!(numeric(&Version::parse("bleeding-1").unwrap()).is_none());
    }

    #[test]
    fn names_modules_like_lua_does() {
        let src = Path::new("/p/src");
        assert_eq!(module_name(src, Path::new("/p/src/main.lua")), "main");
        assert_eq!(module_name(src, Path::new("/p/src/a/b.lua")), "a.b");
        assert_eq!(module_name(src, Path::new("/p/src/a/init.lua")), "a");
        assert_eq!(module_name(src, Path::new("/p/src/init.lua")), "init");
    }
}
