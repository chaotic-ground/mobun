//! Lowers `goto continue` for runtimes without `goto`: the loop body goes into `repeat ... until true`,
//! each `goto` becomes `break`, and a `break` meant for the outer loop sets a flag it checks.

use full_moon::{
    ast::{Block, LastStmt, Stmt, lua52::Goto},
    tokenizer::TokenReference,
};

const BREAK_FLAG: &str = "__mobun_break";

/// Lowers `body` when it ends in a label that only `goto`s outside nested loops jump to.
/// Set `scoped_until` for a `repeat` body, whose `until` must still see its locals.
pub fn lower_continue(body: &Block, scoped_until: bool) -> Option<Block> {
    if body.last_stmt().is_some() {
        return None;
    }
    let mut stmts: Vec<_> = body.stmts_with_semicolon().cloned().collect();
    let (Stmt::Label(label), _) = stmts.pop()? else {
        return None;
    };
    if scoped_until
        && stmts
            .iter()
            .any(|(stmt, _)| matches!(stmt, Stmt::LocalAssignment(_) | Stmt::LocalFunction(_)))
    {
        return None;
    }
    let name = label.name().token().to_string();
    let inner = Block::new().with_stmts(stmts);
    let mut scan = Scan::default();
    scan.block(&inner, &name, false);
    if scan.blocked {
        return None;
    }
    let inner = rewrite(&inner, &name, scan.breaks);

    let (flag, check) = if scan.breaks {
        (
            format!("local {BREAK_FLAG} = false "),
            format!(" if {BREAK_FLAG} then break end"),
        )
    } else {
        (String::new(), String::new())
    };
    // Opens the inner loop on the first line of the body, so line numbers stay.
    let inner = inner.to_string();
    let body = inner.trim_start_matches([' ', '\t']);
    let indent = &inner[..inner.len() - body.len()];
    let code = format!(
        "{indent}{flag}repeat {body}{}until true{check}{}",
        leading(label.left_colons()),
        trailing(label.right_colons()),
    );
    let ast = crate::parse(&code).expect("a lowered loop body is valid Lua");
    Some(ast.nodes().clone())
}

/// What a loop body holds that decides whether it can be lowered.
#[derive(Default)]
struct Scan {
    /// A `break` leaves the loop itself, not a nested one.
    breaks: bool,
    /// A `goto` to the label from a nested loop, or a second label of that name.
    blocked: bool,
}

impl Scan {
    fn block(&mut self, block: &Block, name: &str, nested: bool) {
        for stmt in block.stmts() {
            match stmt {
                Stmt::Goto(goto) if label_of(goto) == name => self.blocked |= nested,
                Stmt::Label(label) if label.name().token().to_string() == name => {
                    self.blocked = true;
                }
                _ => {}
            }
            for (child, loops) in child_blocks(stmt) {
                self.block(child, name, nested || loops);
            }
        }
        if !nested && matches!(block.last_stmt(), Some(LastStmt::Break(_))) {
            self.breaks = true;
        }
    }
}

/// The blocks directly inside `stmt`, and whether each is a loop body.
/// Function bodies are left out: `goto` and `break` cannot leave a function.
fn child_blocks(stmt: &Stmt) -> Vec<(&Block, bool)> {
    match stmt {
        Stmt::Do(node) => vec![(node.block(), false)],
        Stmt::If(node) => {
            let mut blocks = vec![(node.block(), false)];
            blocks.extend(
                node.else_if()
                    .into_iter()
                    .flatten()
                    .map(|e| (e.block(), false)),
            );
            blocks.extend(node.else_block().map(|b| (b, false)));
            blocks
        }
        Stmt::While(node) => vec![(node.block(), true)],
        Stmt::Repeat(node) => vec![(node.block(), true)],
        Stmt::NumericFor(node) => vec![(node.block(), true)],
        Stmt::GenericFor(node) => vec![(node.block(), true)],
        _ => Vec::new(),
    }
}

/// Turns each `goto name` in `block` into a `break`, and flags each `break` when `flag` is set.
/// Nested loops are left alone, since `Scan` found no `goto name` there.
fn rewrite(block: &Block, name: &str, flag: bool) -> Block {
    let stmts: Vec<_> = block.stmts_with_semicolon().cloned().collect();
    let count = stmts.len();
    let mut last = block.last_stmt_with_semicolon().cloned();
    let mut out = Vec::with_capacity(count);
    for (index, (stmt, semicolon)) in stmts.into_iter().enumerate() {
        let stmt = match stmt {
            Stmt::Goto(goto) if label_of(&goto) == name => {
                let (before, after) = (leading(goto.goto_token()), trailing(goto.label_name()));
                if index + 1 == count && last.is_none() {
                    // The flag check below skips this `break`, which leaves only the inner loop.
                    last = Some((parse_last(&format!("{before}break{after}")), semicolon));
                    continue;
                }
                parse_stmt(&format!("{before}do break end{after}"))
            }
            Stmt::Do(node) => {
                let lowered = rewrite(node.block(), name, flag);
                Stmt::Do(Box::new((*node).with_block(lowered)))
            }
            Stmt::If(node) => {
                let lowered = rewrite(node.block(), name, flag);
                let else_if = node.else_if().map(|branches| {
                    branches
                        .iter()
                        .map(|branch| {
                            let lowered = rewrite(branch.block(), name, flag);
                            branch.clone().with_block(lowered)
                        })
                        .collect()
                });
                let else_block = node.else_block().map(|b| rewrite(b, name, flag));
                Stmt::If(Box::new(
                    (*node)
                        .with_block(lowered)
                        .with_else_if(else_if)
                        .with_else(else_block),
                ))
            }
            stmt => stmt,
        };
        out.push((stmt, semicolon));
    }
    if flag
        && block.last_stmt().is_some()
        && let Some((LastStmt::Break(token), semicolon)) = last
    {
        out.push((
            parse_stmt(&format!("{}{BREAK_FLAG} = true", leading(&token))),
            None,
        ));
        last = Some((
            parse_last(&format!(" break{}", trailing(&token))),
            semicolon,
        ));
    }
    Block::new().with_stmts(out).with_last_stmt(last)
}

fn parse_stmt(code: &str) -> Stmt {
    let ast = crate::parse(code).expect("a lowered statement is valid Lua");
    ast.nodes()
        .stmts()
        .next()
        .cloned()
        .expect("the code holds one statement")
}

fn parse_last(code: &str) -> LastStmt {
    let ast = crate::parse(code).expect("a lowered statement is valid Lua");
    ast.nodes()
        .last_stmt()
        .cloned()
        .expect("the code ends in a last statement")
}

fn label_of(goto: &Goto) -> String {
    goto.label_name().token().to_string()
}

fn leading(token: &TokenReference) -> String {
    token.leading_trivia().map(ToString::to_string).collect()
}

fn trailing(token: &TokenReference) -> String {
    token.trailing_trivia().map(ToString::to_string).collect()
}
