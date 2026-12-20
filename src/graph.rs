use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::{Path, PathBuf},
};

use full_moon::{
    ast::{Call, Expression, FunctionArgs, FunctionCall, Prefix, Suffix},
    tokenizer::{TokenReference, TokenType},
    visitors::Visitor,
};

use crate::{
    Error,
    luau::{self, Shim},
    project::Project,
    target::Target,
    transpile::{self, Helper},
};

/// Who provides a module.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    Project,
    /// A package, as `name@version`.
    Package(String),
}

impl Owner {
    /// The key of the owner's `module` in the bundle.
    pub fn key(&self, module: &str) -> String {
        match self {
            Owner::Project => module.to_owned(),
            Owner::Package(package) => format!("{package}/{module}"),
        }
    }
}

pub struct Module {
    /// The module's source, ready to be wrapped in a function.
    pub source: String,
    /// Bundle keys of the modules this one requires, by the name it requires them with.
    pub requires: BTreeMap<String, String>,
}

/// The modules reachable from the entry module through static `require` calls.
pub struct Graph {
    pub entry: String,
    /// Modules by bundle key.
    pub modules: BTreeMap<String, Module>,
    /// Package names bundled in more than one version, with the versions and who required each.
    pub duplicates: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
    /// Functions the rewritten modules call in place of operators the target lacks.
    pub helpers: BTreeSet<Helper>,
    /// Luau standard library functions the Luau modules use.
    pub shims: BTreeSet<Shim>,
}

impl Graph {
    pub fn build(project: &Project, entry: &str, target: Option<&Target>) -> Result<Self, Error> {
        let Some(entry_path) = project.modules.get(entry) else {
            return Err(Error::EntryNotFound(entry.to_owned()));
        };
        let mut modules = BTreeMap::new();
        let mut helpers = BTreeSet::new();
        let mut shims = BTreeSet::new();
        let mut required_by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut queue = VecDeque::from([(Owner::Project, entry.to_owned(), entry_path.clone())]);
        while let Some((owner, name, path)) = queue.pop_front() {
            let key = owner.key(&name);
            if modules.contains_key(&key) {
                continue;
            }
            let (source, names) = parse_module(&path, &name, target, &mut helpers, &mut shims)?;
            let mut requires = BTreeMap::new();
            for required in names {
                let Some((target, path)) = resolve(project, &owner, &required) else {
                    continue;
                };
                if let Owner::Package(package) = &target
                    && target != owner
                {
                    required_by
                        .entry(package.clone())
                        .or_default()
                        .insert(owner_label(&owner));
                }
                requires.insert(required.clone(), target.key(&required));
                queue.push_back((target, required, path.clone()));
            }
            modules.insert(key, Module { source, requires });
        }
        Ok(Self {
            entry: entry.to_owned(),
            modules,
            duplicates: duplicates(project, required_by),
            helpers,
            shims,
        })
    }
}

fn owner_label(owner: &Owner) -> String {
    match owner {
        Owner::Project => "the project".to_owned(),
        Owner::Package(package) => package.clone(),
    }
}

/// Finds the module `name` as `owner` sees it: its own modules first, then its dependencies'.
/// A module no dependency provides is looked up in every package, as `package.path` would.
fn resolve(project: &Project, owner: &Owner, name: &str) -> Option<(Owner, PathBuf)> {
    let (own, dependencies) = match owner {
        Owner::Project => (&project.modules, &project.dependencies),
        Owner::Package(package) => {
            let package = &project.packages[package];
            (&package.modules, &package.dependencies)
        }
    };
    if let Some(path) = own.get(name) {
        return Some((owner.clone(), path.clone()));
    }
    let provided_by = |package: &String| {
        project.packages[package]
            .modules
            .get(name)
            .map(|path| (Owner::Package(package.clone()), path.clone()))
    };
    dependencies
        .iter()
        .find_map(provided_by)
        .or_else(|| project.packages.keys().find_map(provided_by))
}

fn duplicates(
    project: &Project,
    required_by: BTreeMap<String, BTreeSet<String>>,
) -> BTreeMap<String, BTreeMap<String, BTreeSet<String>>> {
    let mut by_name: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
    for (package, dependents) in required_by {
        let name = project.packages[&package].name.clone();
        by_name.entry(name).or_default().insert(package, dependents);
    }
    by_name.retain(|_, versions| versions.len() > 1);
    by_name
}

fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

/// Reads the module `name`, rewritten for `target` if given, and the names it requires.
/// A Luau module becomes Lua first.
fn parse_module(
    path: &Path,
    name: &str,
    target: Option<&Target>,
    helpers: &mut BTreeSet<Helper>,
    shims: &mut BTreeSet<Shim>,
) -> Result<(String, Vec<String>), Error> {
    let mut source = strip_shebang(read(path)?);
    if path.extension().is_some_and(|ext| ext == "luau") {
        let (lua, used) = luau::transpile(&source, name).map_err(|source| Error::Luau {
            path: path.to_path_buf(),
            source,
        })?;
        source = lua;
        shims.extend(used);
    }
    let ast = full_moon::parse(&source).map_err(|errors| Error::Parse {
        path: path.to_path_buf(),
        messages: errors.iter().map(ToString::to_string).collect(),
    })?;
    let mut collector = RequireCollector::default();
    collector.visit_ast(&ast);
    let Some(target) = target else {
        return Ok((source, collector.requires));
    };
    let (ast, used, errors) = transpile::transpile(ast, target);
    if !errors.is_empty() {
        return Err(Error::Transpile {
            path: path.to_path_buf(),
            messages: errors,
        });
    }
    helpers.extend(used);
    Ok((ast.to_string(), collector.requires))
}

/// A shebang is only valid on a file's first line, not inside a function.
fn strip_shebang(source: String) -> String {
    if source.starts_with("#!") {
        source
            .find('\n')
            .map_or_else(String::new, |end| source[end..].to_owned())
    } else {
        source
    }
}

#[derive(Default)]
struct RequireCollector {
    requires: Vec<String>,
}

impl Visitor for RequireCollector {
    fn visit_function_call(&mut self, call: &FunctionCall) {
        if let Some(name) = static_require(call) {
            self.requires.push(name);
        }
    }
}

/// The module name of `require "name"` or `require("name")`.
fn static_require(call: &FunctionCall) -> Option<String> {
    let Prefix::Name(prefix) = call.prefix() else {
        return None;
    };
    if prefix.token().to_string() != "require" {
        return None;
    }
    let mut suffixes = call.suffixes();
    let Some(Suffix::Call(Call::AnonymousCall(args))) = suffixes.next() else {
        return None;
    };
    let literal = match args.as_ref() {
        FunctionArgs::String(token) => token,
        FunctionArgs::Parentheses { arguments, .. } if arguments.len() == 1 => {
            match arguments.iter().next() {
                Some(Expression::String(token)) => token,
                _ => return None,
            }
        }
        _ => return None,
    };
    string_value(literal)
}

/// The value of a string literal without escapes, which covers module names.
fn string_value(token: &TokenReference) -> Option<String> {
    match token.token_type() {
        TokenType::StringLiteral { literal, .. } if !literal.contains('\\') => {
            Some(literal.to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requires(source: &str) -> Vec<String> {
        let mut collector = RequireCollector::default();
        collector.visit_ast(&full_moon::parse(source).unwrap());
        collector.requires
    }

    #[test]
    fn finds_static_requires() {
        let source = r#"
            local a = require("a")
            local b = require "b.c"
            local c = require [[c]]
            local d = require(name)
            local e = other("e")
            local f = require("f", 2)
        "#;
        assert_eq!(requires(source), ["a", "b.c", "c"]);
    }

    #[test]
    fn keeps_line_after_shebang() {
        assert_eq!(
            strip_shebang("#!/usr/bin/env lua\nprint(1)\n".into()),
            "\nprint(1)\n"
        );
        assert_eq!(strip_shebang("print(1)".into()), "print(1)");
    }
}
