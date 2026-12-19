use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use lux_lib::rockspec::Rockspec;

use crate::Error;

/// Source directories Lux searches for modules when `lux.toml` lists none.
const SOURCE_DIRS: [&str; 2] = ["src", "lua"];

pub struct Project {
    /// Lua module name to source file.
    pub modules: BTreeMap<String, PathBuf>,
}

impl Project {
    pub fn load(dir: &Path) -> Result<Self, Error> {
        let project = lux_lib::project::Project::from_exact(dir)?
            .ok_or_else(|| Error::NotAProject(dir.to_path_buf()))?;
        let rockspec = project.toml().into_local()?;
        let dependencies: Vec<String> = rockspec
            .dependencies()
            .current_platform()
            .iter()
            .map(|dependency| dependency.name().to_string())
            .filter(|name| name != "lua")
            .collect();
        if !dependencies.is_empty() {
            return Err(Error::HasDependencies(dependencies));
        }

        let mut modules = BTreeMap::new();
        for source_dir in SOURCE_DIRS {
            collect_modules(&project.root().join(source_dir), &mut modules)?;
        }
        Ok(Self { modules })
    }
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
