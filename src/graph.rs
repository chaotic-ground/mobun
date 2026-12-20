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
    polyfill::{Reference, ReferenceCollector},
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

/// A `require` call whose module name is computed at run time.
pub struct DynamicRequire {
    pub path: PathBuf,
    pub line: usize,
}

/// The modules reachable from the entry module and the included modules through static
/// `require` calls.
pub struct Graph {
    pub entry: String,
    /// Bundle keys of the included modules, by module name, for `require` calls Mobun cannot follow.
    pub included: BTreeMap<String, String>,
    /// The `require` calls Mobun could not follow, in the order it met them.
    pub dynamic: Vec<DynamicRequire>,
    /// Modules by bundle key.
    pub modules: BTreeMap<String, Module>,
    /// Package names bundled in more than one version, with the versions and who required each.
    pub duplicates: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
    /// Functions the rewritten modules call in place of operators the target lacks.
    pub helpers: BTreeSet<Helper>,
    /// Luau standard library functions the Luau modules use.
    pub shims: BTreeSet<Shim>,
    /// Globals the rewritten modules read, so the bundle can polyfill what the target lacks.
    pub references: BTreeSet<Reference>,
}

impl Graph {
    /// Starts from `entry` and the modules matching `include` patterns.
    pub fn build(
        project: &Project,
        entry: &str,
        include: &[String],
        target: Option<&Target>,
    ) -> Result<Self, Error> {
        let Some(entry_path) = project.modules.get(entry) else {
            return Err(Error::EntryNotFound(entry.to_owned()));
        };
        let mut modules = BTreeMap::new();
        let mut helpers = BTreeSet::new();
        let mut shims = BTreeSet::new();
        let mut dynamic = Vec::new();
        let mut references = BTreeSet::new();
        let mut required_by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut queue = VecDeque::from([(Owner::Project, entry.to_owned(), entry_path.clone())]);
        let mut included = BTreeMap::new();
        for pattern in include {
            let names = matching_modules(project, pattern);
            if names.is_empty() {
                return Err(Error::IncludeNotFound(pattern.clone()));
            }
            for name in names {
                let (owner, path) =
                    resolve(project, &Owner::Project, &name).expect("a matching module resolves");
                if let Owner::Package(package) = &owner {
                    required_by
                        .entry(package.clone())
                        .or_default()
                        .insert("`include`".to_owned());
                }
                included.insert(name.clone(), owner.key(&name));
                queue.push_back((owner, name, path));
            }
        }
        while let Some((owner, name, path)) = queue.pop_front() {
            let key = owner.key(&name);
            if modules.contains_key(&key) {
                continue;
            }
            let (source, names, lines) = parse_module(
                &path,
                &name,
                target,
                &mut helpers,
                &mut shims,
                &mut references,
            )?;
            dynamic.extend(lines.into_iter().map(|line| DynamicRequire {
                path: path.clone(),
                line,
            }));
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
            included,
            dynamic,
            modules,
            duplicates: duplicates(project, required_by),
            helpers,
            shims,
            references,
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

/// The module names `pattern` matches: the name itself, or with a trailing `*`, every module
/// whose name starts with the rest, among the project's modules and its packages'.
fn matching_modules(project: &Project, pattern: &str) -> BTreeSet<String> {
    let all = project.modules.keys().chain(
        project
            .packages
            .values()
            .flat_map(|package| package.modules.keys()),
    );
    match pattern.strip_suffix('*') {
        Some(prefix) => all
            .filter(|name| name.starts_with(prefix))
            .cloned()
            .collect(),
        None => all.filter(|name| *name == pattern).cloned().collect(),
    }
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

/// Reads the module `name`, rewritten for `target` if given, the names it requires, and the
/// lines of the `require` calls whose names it cannot tell. A Luau module becomes Lua first.
fn parse_module(
    path: &Path,
    name: &str,
    target: Option<&Target>,
    helpers: &mut BTreeSet<Helper>,
    shims: &mut BTreeSet<Shim>,
    references: &mut BTreeSet<Reference>,
) -> Result<(String, Vec<String>, Vec<usize>), Error> {
    let mut source = strip_shebang(read(path)?);
    if path.extension().is_some_and(|ext| ext == "luau") {
        let (lua, used) = luau::transpile(&source, name).map_err(|source| Error::Luau {
            path: path.to_path_buf(),
            source,
        })?;
        source = lua;
        shims.extend(used);
    }
    let ast = crate::parse(&source).map_err(|errors| Error::Parse {
        path: path.to_path_buf(),
        messages: errors.iter().map(ToString::to_string).collect(),
    })?;
    let mut collector = RequireCollector::default();
    collector.visit_ast(&ast);
    let Some(target) = target else {
        return Ok((source, collector.requires, collector.dynamic));
    };
    let (ast, used, errors) = transpile::transpile(ast, target);
    if !errors.is_empty() {
        return Err(Error::Transpile {
            path: path.to_path_buf(),
            messages: errors,
        });
    }
    helpers.extend(used);
    let mut globals = ReferenceCollector::default();
    globals.visit_ast(&ast);
    references.extend(globals.references);
    Ok((ast.to_string(), collector.requires, collector.dynamic))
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
    /// Lines of `require` calls whose module name is not a plain string literal.
    dynamic: Vec<usize>,
}

impl Visitor for RequireCollector {
    fn visit_function_call(&mut self, call: &FunctionCall) {
        let Some((args, line)) = require_args(call) else {
            return;
        };
        if let Some(name) = static_name(args) {
            self.requires.push(name);
        } else {
            self.dynamic.push(line);
        }
    }
}

/// The arguments of a call to `require`, and the line it starts on.
fn require_args(call: &FunctionCall) -> Option<(&FunctionArgs, usize)> {
    let Prefix::Name(prefix) = call.prefix() else {
        return None;
    };
    if prefix.token().to_string() != "require" {
        return None;
    }
    match call.suffixes().next() {
        Some(Suffix::Call(Call::AnonymousCall(args))) => {
            Some((args, prefix.token().start_position().line()))
        }
        _ => None,
    }
}

/// The module name of `require "name"` or `require("name")`.
fn static_name(args: &FunctionArgs) -> Option<String> {
    let literal = match args {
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

    fn collect(source: &str) -> RequireCollector {
        let mut collector = RequireCollector::default();
        collector.visit_ast(&crate::parse(source).unwrap());
        collector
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
        let collector = collect(source);
        assert_eq!(collector.requires, ["a", "b.c", "c"]);
        assert_eq!(collector.dynamic, [5, 7]);
    }

    #[test]
    fn finds_requires_with_computed_names() {
        let source = "local a = require(\"a.\" .. name)\nlocal b = require \"b\\46c\"\n";
        assert_eq!(collect(source).dynamic, [1, 2]);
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
