use std::path::{Path, PathBuf};

use lux_lib::{
    config,
    drivers::sync::{Sync, SyncMode, TargetSet},
    lua,
    tree::InstallTree,
    workspace::Workspace,
};

use crate::Error;

/// Installs the project's dependencies as `lx sync` would and returns the install tree.
/// With `locked`, the lockfile must already pin every dependency.
pub fn sync(project_dir: &Path, lua_version: Option<&str>, locked: bool) -> Result<PathBuf, Error> {
    let workspace = Workspace::from_exact(project_dir)?
        .ok_or_else(|| Error::NotAProject(project_dir.to_path_buf()))?;
    let lua_version = lua_version
        .map(|version| version.parse::<lua::Version>())
        .transpose()
        .map_err(Error::LuaVersion)?;
    let config = config::Builder::new()?.lua_version(lua_version).build()?;
    let mode = if locked {
        SyncMode::Frozen
    } else {
        SyncMode::Open
    };
    let runtime = tokio::runtime::Runtime::new().map_err(Error::Runtime)?;
    runtime.block_on(
        Sync::new(&workspace, &config)
            .mode(mode)
            .targets(TargetSet::all(&workspace, false))
            .only_deps(true)
            .sync(),
    )?;
    Ok(workspace.tree(&config)?.root())
}
