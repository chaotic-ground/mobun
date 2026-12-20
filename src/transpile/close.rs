//! Lowers `<close>` variables for runtimes before Lua 5.4: the rest of the block runs in a
//! function under `pcall`, and what it returns says how the block was left.

use std::{collections::BTreeSet, fmt::Write};

use full_moon::{
    ast::{
        Block, Expression, FunctionBody, GenericFor, LastStmt, LocalAssignment, NumericFor, Repeat,
        Return, Stmt, While, lua52::Goto, lua54::Attribute,
    },
    tokenizer::TokenReference,
    visitors::{Visit, VisitMut, Visitor, VisitorMut},
};

use super::{Helper, Transpiler};

/// The local a lowered `repeat` body sets to its `until` condition.
pub const UNTIL: &str = "__mobun_until";

impl Transpiler {
    /// Lowers the first `<close>` variable in `block`, and the ones after it.
    /// For a `repeat` body, `until` is its condition, which the wrapped function evaluates.
    pub(super) fn lower_close(&mut self, block: Block, until: Option<&str>) -> Block {
        let Some(index) = block.stmts().position(declares_close_variable) else {
            return match until {
                Some(condition) if block.last_stmt().is_none() => {
                    let mut code = block.to_string();
                    if !code.is_empty() && !code.ends_with('\n') {
                        code.push('\n');
                    }
                    writeln!(code, "{UNTIL} = {condition}")
                        .expect("writing to a String does not fail");
                    crate::parse(&code).map_or(block, |ast| ast.nodes().clone())
                }
                _ => block,
            };
        };
        let mut stmts: Vec<_> = block.stmts_with_semicolon().cloned().collect();
        let rest_stmts = stmts.split_off(index + 1);
        let (Stmt::LocalAssignment(assignment), semicolon) =
            stmts.pop().expect("the <close> statement was found")
        else {
            unreachable!("only a local assignment declares a <close> variable");
        };
        let rest = Block::new()
            .with_stmts(rest_stmts)
            .with_last_stmt(block.last_stmt_with_semicolon().cloned());

        let before = Block::new().with_stmts(stmts.clone());
        let rest_labels = top_level_labels(&rest);
        let entered = Jumps::of(&before)
            .gotos
            .iter()
            .any(|label| rest_labels.contains(label));
        if entered {
            self.unsupported(&assignment, "a goto into the scope of a <close> variable");
            return block;
        }
        let jumps = Jumps::of(&rest);
        let rest = self.lower_close(rest, until);
        let rest = rest.visit_mut(&mut Escapes::default());
        // The function ends where the block did, so a label that ended the block now ends it.
        let rest = self.lower_continue(&rest, false).unwrap_or(rest);
        self.helpers.insert(Helper::Close);

        let mut code = String::new();
        for (stmt, semicolon) in &stmts {
            code.push_str(&stmt.to_string());
            if let Some(semicolon) = semicolon {
                code.push_str(&semicolon.to_string());
            }
        }
        code.push_str(&wrap(&assignment, semicolon.as_ref(), &rest, &jumps));
        match crate::parse(&code) {
            Ok(ast) => ast.nodes().clone(),
            Err(errors) => {
                self.errors.push(format!(
                    "cannot lower a <close> variable: {}",
                    errors.first().map_or(String::new(), ToString::to_string)
                ));
                block
            }
        }
    }
}

/// The declaration without `<close>`, then `rest` in a function and what leaves the block.
fn wrap(
    assignment: &LocalAssignment,
    semicolon: Option<&TokenReference>,
    rest: &Block,
    jumps: &Jumps,
) -> String {
    let name = close_variable_name(assignment).expect("the statement has a <close> variable");
    let indent = indentation(assignment.local_token());
    let none = assignment.attributes().map(|_| None).collect();
    let mut out = assignment.clone().with_attributes(none).to_string();
    if let Some(semicolon) = semicolon {
        out.push_str(&semicolon.to_string());
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let (parameters, arguments) = if jumps.varargs {
        ("...", ", ...")
    } else {
        ("", "")
    };
    let mut body = rest.to_string();
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    let call = format!("__mobun_close({name}, pcall(function({parameters})\n{body}");
    let mut exits = Vec::new();
    if jumps.breaks {
        exits.push((
            "__mobun_r[1] == __mobun_break".to_owned(),
            "break".to_owned(),
        ));
    }
    for label in &jumps.gotos {
        exits.push((
            format!("__mobun_r[1] == __mobun_goto and __mobun_r[2] == \"{label}\""),
            format!("goto {label}"),
        ));
    }
    if jumps.returns {
        exits.push((
            "__mobun_r[1] ~= __mobun_done".to_owned(),
            "return __mobun_unpack(__mobun_r, 1, __mobun_r.n)".to_owned(),
        ));
    }
    let fmt = "writing to a String does not fail";
    writeln!(out, "{indent}__mobun_closable({name}, \"{name}\")").expect(fmt);
    if exits.is_empty() {
        writeln!(out, "{indent}{call}{indent}end{arguments}))").expect(fmt);
        return out;
    }
    let done = if rest.last_stmt().is_some() {
        String::new()
    } else {
        format!("{indent}return __mobun_done\n")
    };
    writeln!(
        out,
        "{indent}local __mobun_r = __mobun_pack({call}{done}{indent}end{arguments})))"
    )
    .expect(fmt);
    for (index, (condition, action)) in exits.iter().enumerate() {
        let keyword = if index == 0 { "if" } else { "elseif" };
        writeln!(
            out,
            "{indent}{keyword} {condition} then\n{indent}  {action}"
        )
        .expect(fmt);
    }
    writeln!(out, "{indent}end").expect(fmt);
    out
}

pub fn is_close(attribute: &Attribute) -> bool {
    attribute.name().token().to_string() == "close"
}

fn close_variable_name(assignment: &LocalAssignment) -> Option<String> {
    assignment
        .names()
        .iter()
        .zip(assignment.attributes())
        .find(|(_, attribute)| attribute.is_some_and(is_close))
        .map(|(name, _)| name.token().to_string())
}

pub fn declares_close_variable(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::LocalAssignment(assignment) if close_variable_name(assignment).is_some())
}

/// The spaces before `token` on its line.
fn indentation(token: &TokenReference) -> String {
    let leading: String = token.leading_trivia().map(ToString::to_string).collect();
    let line = leading.rsplit('\n').next().unwrap_or_default();
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

fn top_level_labels(block: &Block) -> BTreeSet<String> {
    block
        .stmts()
        .filter_map(|stmt| match stmt {
            Stmt::Label(label) => Some(label.name().token().to_string()),
            _ => None,
        })
        .collect()
}

/// Where the code of a block is, outside the functions it defines.
#[derive(Default)]
struct Depth {
    functions: usize,
    loops: usize,
    labels: Vec<BTreeSet<String>>,
}

impl Depth {
    fn escapes_by_break(&self) -> bool {
        self.functions == 0 && self.loops == 0
    }

    fn escapes_by_goto(&self, label: &str) -> bool {
        self.functions == 0 && !self.labels.iter().any(|labels| labels.contains(label))
    }
}

/// How the code in a block, outside the functions it defines, leaves the block.
#[derive(Default)]
struct Jumps {
    returns: bool,
    /// A `break` that leaves the block.
    breaks: bool,
    /// Labels that `goto`s look for outside the block.
    gotos: BTreeSet<String>,
    /// `...`.
    varargs: bool,
    depth: Depth,
}

impl Jumps {
    fn of(block: &Block) -> Self {
        let mut jumps = Jumps::default();
        block.visit(&mut jumps);
        jumps
    }
}

impl Visitor for Jumps {
    fn visit_function_body(&mut self, _: &FunctionBody) {
        self.depth.functions += 1;
    }

    fn visit_function_body_end(&mut self, _: &FunctionBody) {
        self.depth.functions -= 1;
    }

    fn visit_while(&mut self, _: &While) {
        self.depth.loops += 1;
    }

    fn visit_while_end(&mut self, _: &While) {
        self.depth.loops -= 1;
    }

    fn visit_repeat(&mut self, _: &Repeat) {
        self.depth.loops += 1;
    }

    fn visit_repeat_end(&mut self, _: &Repeat) {
        self.depth.loops -= 1;
    }

    fn visit_numeric_for(&mut self, _: &NumericFor) {
        self.depth.loops += 1;
    }

    fn visit_numeric_for_end(&mut self, _: &NumericFor) {
        self.depth.loops -= 1;
    }

    fn visit_generic_for(&mut self, _: &GenericFor) {
        self.depth.loops += 1;
    }

    fn visit_generic_for_end(&mut self, _: &GenericFor) {
        self.depth.loops -= 1;
    }

    fn visit_block(&mut self, block: &Block) {
        self.depth.labels.push(top_level_labels(block));
    }

    fn visit_block_end(&mut self, _: &Block) {
        self.depth.labels.pop();
    }

    fn visit_return(&mut self, _: &Return) {
        if self.depth.functions == 0 {
            self.returns = true;
        }
    }

    fn visit_last_stmt(&mut self, stmt: &LastStmt) {
        if matches!(stmt, LastStmt::Break(_)) && self.depth.escapes_by_break() {
            self.breaks = true;
        }
    }

    fn visit_goto(&mut self, goto: &Goto) {
        let label = goto.label_name().token().to_string();
        if self.depth.escapes_by_goto(&label) {
            self.gotos.insert(label);
        }
    }

    fn visit_expression(&mut self, expression: &Expression) {
        if self.depth.functions == 0
            && matches!(expression, Expression::Symbol(token) if token.token().to_string() == "...")
        {
            self.varargs = true;
        }
    }
}

/// Turns each `break` and `goto` that leaves a wrapped block into a `return` of what it did.
#[derive(Default)]
struct Escapes {
    depth: Depth,
}

impl VisitorMut for Escapes {
    fn visit_function_body(&mut self, node: FunctionBody) -> FunctionBody {
        self.depth.functions += 1;
        node
    }

    fn visit_function_body_end(&mut self, node: FunctionBody) -> FunctionBody {
        self.depth.functions -= 1;
        node
    }

    fn visit_while(&mut self, node: While) -> While {
        self.depth.loops += 1;
        node
    }

    fn visit_while_end(&mut self, node: While) -> While {
        self.depth.loops -= 1;
        node
    }

    fn visit_repeat(&mut self, node: Repeat) -> Repeat {
        self.depth.loops += 1;
        node
    }

    fn visit_repeat_end(&mut self, node: Repeat) -> Repeat {
        self.depth.loops -= 1;
        node
    }

    fn visit_numeric_for(&mut self, node: NumericFor) -> NumericFor {
        self.depth.loops += 1;
        node
    }

    fn visit_numeric_for_end(&mut self, node: NumericFor) -> NumericFor {
        self.depth.loops -= 1;
        node
    }

    fn visit_generic_for(&mut self, node: GenericFor) -> GenericFor {
        self.depth.loops += 1;
        node
    }

    fn visit_generic_for_end(&mut self, node: GenericFor) -> GenericFor {
        self.depth.loops -= 1;
        node
    }

    fn visit_block(&mut self, block: Block) -> Block {
        self.depth.labels.push(top_level_labels(&block));
        block
    }

    fn visit_block_end(&mut self, block: Block) -> Block {
        self.depth.labels.pop();
        block
    }

    fn visit_last_stmt_end(&mut self, stmt: LastStmt) -> LastStmt {
        match stmt {
            LastStmt::Break(token) if self.depth.escapes_by_break() => {
                let code = format!(
                    "{}return __mobun_break{}",
                    leading(&token),
                    trailing(&token)
                );
                let ast = crate::parse(&code).expect("a return is valid Lua");
                ast.nodes()
                    .last_stmt()
                    .cloned()
                    .expect("the code is a return")
            }
            stmt => stmt,
        }
    }

    fn visit_stmt_end(&mut self, stmt: Stmt) -> Stmt {
        match stmt {
            Stmt::Goto(goto)
                if self
                    .depth
                    .escapes_by_goto(&goto.label_name().token().to_string()) =>
            {
                let label = goto.label_name();
                let code = format!(
                    "{}do return __mobun_goto, \"{}\" end{}",
                    leading(goto.goto_token()),
                    label.token(),
                    trailing(label)
                );
                let ast = crate::parse(&code).expect("a return is valid Lua");
                ast.nodes()
                    .stmts()
                    .next()
                    .cloned()
                    .expect("the code is a do block")
            }
            stmt => stmt,
        }
    }
}

fn leading(token: &TokenReference) -> String {
    token.leading_trivia().map(ToString::to_string).collect()
}

fn trailing(token: &TokenReference) -> String {
    token.trailing_trivia().map(ToString::to_string).collect()
}
