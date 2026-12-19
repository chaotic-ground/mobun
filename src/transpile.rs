use full_moon::{
    ast::{
        Ast, LocalAssignment,
        lua52::{Goto, Label},
        lua54::Attribute,
    },
    node::Node,
    visitors::VisitorMut,
};

use crate::target::Target;

/// Rewrites `ast` so that `target` accepts it.
/// Returns the new tree and what could not be rewritten.
pub fn transpile(ast: Ast, target: &Target) -> (Ast, Vec<String>) {
    let mut transpiler = Transpiler {
        target: *target,
        errors: Vec::new(),
    };
    let ast = transpiler.visit_ast(ast);
    (ast, transpiler.errors)
}

struct Transpiler {
    target: Target,
    errors: Vec<String>,
}

impl Transpiler {
    fn unsupported(&mut self, node: &impl Node, what: &str) {
        let line = node
            .start_position()
            .map_or(0, full_moon::tokenizer::Position::line);
        self.errors.push(format!(
            "line {line}: {what} is not supported on {}",
            self.target
        ));
    }
}

impl VisitorMut for Transpiler {
    fn visit_local_assignment(&mut self, assignment: LocalAssignment) -> LocalAssignment {
        if self.target.attributes {
            return assignment;
        }
        let attributes: Vec<Option<Attribute>> = assignment
            .attributes()
            .map(Option::<&Attribute>::cloned)
            .collect();
        if attributes
            .iter()
            .flatten()
            .any(|a| a.name().token().to_string() == "close")
        {
            self.unsupported(&assignment, "a <close> variable");
            return assignment;
        }
        let none = attributes.iter().map(|_| None).collect();
        assignment.with_attributes(none)
    }

    fn visit_goto(&mut self, goto: Goto) -> Goto {
        if !self.target.goto {
            self.unsupported(&goto, "goto");
        }
        goto
    }

    fn visit_label(&mut self, label: Label) -> Label {
        if !self.target.goto {
            self.unsupported(&label, "a goto label");
        }
        label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transpiled(source: &str, target: &str) -> String {
        let target: Target = target.parse().unwrap();
        let (ast, errors) = transpile(full_moon::parse(source).unwrap(), &target);
        assert_eq!(errors, Vec::<String>::new());
        ast.to_string()
    }

    #[test]
    fn drops_const_attributes() {
        assert_eq!(
            transpiled("local x <const>, y = 1, 2", "lua5.3"),
            "local x , y = 1, 2"
        );
        assert_eq!(
            transpiled("local x <const> = 1", "lua5.4"),
            "local x <const> = 1"
        );
    }

    #[test]
    fn reports_what_it_cannot_rewrite() {
        let target: Target = "lua5.1".parse().unwrap();
        let source = "local f <close> = x\ngoto done\n::done::\n";
        let (_, errors) = transpile(full_moon::parse(source).unwrap(), &target);
        assert_eq!(
            errors,
            [
                "line 1: a <close> variable is not supported on lua5.1",
                "line 2: goto is not supported on lua5.1",
                "line 3: a goto label is not supported on lua5.1",
            ]
        );
    }
}
