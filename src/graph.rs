use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::{Path, PathBuf},
};

use full_moon::{
    ast::{Call, Expression, FunctionArgs, FunctionCall, Prefix, Suffix},
    tokenizer::{TokenReference, TokenType},
    visitors::Visitor,
};

use crate::{Error, project::Project};

pub struct Module {
    /// The module's source, ready to be wrapped in a function.
    pub source: String,
}

/// The modules reachable from the entry module through static `require` calls.
pub struct Graph {
    pub entry: String,
    pub modules: BTreeMap<String, Module>,
}

impl Graph {
    pub fn build(project: &Project, entry: &str) -> Result<Self, Error> {
        if !project.modules.contains_key(entry) {
            return Err(Error::EntryNotFound(entry.to_owned()));
        }
        let mut sources = SourceIndex::new(project);
        let mut modules = BTreeMap::new();
        let mut queue = VecDeque::from([entry.to_owned()]);
        while let Some(name) = queue.pop_front() {
            if modules.contains_key(&name) {
                continue;
            }
            let Some(source) = sources.source(&name)? else {
                continue;
            };
            let (source, requires) = parse_module(source)?;
            queue.extend(requires);
            modules.insert(name, Module { source });
        }
        Ok(Self {
            entry: entry.to_owned(),
            modules,
        })
    }
}

/// Finds the source of a module in the project or its installed packages.
struct SourceIndex<'a> {
    project: &'a Project,
}

impl<'a> SourceIndex<'a> {
    fn new(project: &'a Project) -> Self {
        Self { project }
    }

    /// The module's path and text, or `None` if the host has to provide it.
    fn source(&mut self, module: &str) -> Result<Option<(PathBuf, String)>, Error> {
        if let Some(path) = self.project.modules.get(module) {
            return Ok(Some((path.clone(), read(path)?)));
        }
        let Some(candidates) = self.project.packages.get(module) else {
            return Ok(None);
        };
        let mut found: Option<(PathBuf, String)> = None;
        for candidate in candidates {
            let text = read(&candidate.path)?;
            match &found {
                None => found = Some((candidate.path.clone(), text)),
                Some((_, first)) if *first == text => {}
                Some(_) => {
                    return Err(Error::ConflictingModule {
                        module: module.to_owned(),
                        owners: candidates.iter().map(|c| c.package.clone()).collect(),
                    });
                }
            }
        }
        Ok(found)
    }
}

fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn parse_module((path, source): (PathBuf, String)) -> Result<(String, Vec<String>), Error> {
    let ast = full_moon::parse(&source).map_err(|errors| Error::Parse {
        path,
        messages: errors.iter().map(ToString::to_string).collect(),
    })?;
    let mut collector = RequireCollector::default();
    collector.visit_ast(&ast);
    Ok((strip_shebang(source), collector.requires))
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
