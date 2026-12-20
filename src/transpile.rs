use std::{collections::BTreeSet, fmt::Write};

use full_moon::{
    ast::{
        Ast, BinOp, Block, Expression, GenericFor, LastStmt, LocalAssignment, NumericFor, Prefix,
        Repeat, Stmt, UnOp, While,
        lua52::{Goto, Label},
        lua54::Attribute,
    },
    node::Node,
    tokenizer::{StringLiteralQuoteType, Token, TokenReference, TokenType},
    visitors::{Visitor, VisitorMut},
};

mod close;
mod goto;

use crate::{
    shim::{self, Shim},
    target::{Bitwise, Target},
};

/// A function the bundle defines once because a target lacks an operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    FloorDivision,
    And,
    Or,
    Xor,
    Not,
    ShiftLeft,
    ShiftRight,
    Close,
    /// A function the target removed, which references now point to.
    Shim(Shim),
}

impl Helper {
    fn name(self) -> &'static str {
        match self {
            Helper::FloorDivision => "__mobun_idiv",
            Helper::And => "__mobun_band",
            Helper::Or => "__mobun_bor",
            Helper::Xor => "__mobun_bxor",
            Helper::Not => "__mobun_bnot",
            Helper::ShiftLeft => "__mobun_lshift",
            Helper::ShiftRight => "__mobun_rshift",
            Helper::Close => "__mobun_close",
            Helper::Shim(_) => unreachable!("a shim replaces a name, not an operator"),
        }
    }
}

/// Lua that defines `helpers` for `target`, to go before the modules.
pub fn helper_definitions(helpers: &BTreeSet<Helper>, target: &Target) -> String {
    let mut out = String::new();
    if helpers.contains(&Helper::FloorDivision) {
        out.push_str(include_str!("runtime/idiv.lua"));
    }
    if helpers.contains(&Helper::Close) {
        out.push_str(include_str!("runtime/close.lua"));
    }
    if helpers.iter().any(|helper| {
        matches!(
            helper,
            Helper::And
                | Helper::Or
                | Helper::Xor
                | Helper::Not
                | Helper::ShiftLeft
                | Helper::ShiftRight
        )
    }) {
        out.push_str(match target.bitwise() {
            Bitwise::Operators => "",
            Bitwise::Bit32 => include_str!("runtime/bit32.lua"),
            Bitwise::Bit => include_str!("runtime/bit.lua"),
            Bitwise::None => include_str!("runtime/bits.lua"),
        });
    }
    out.push_str(&shim::definitions(helpers.iter().filter_map(
        |helper| match helper {
            Helper::Shim(shim) => Some(*shim),
            _ => None,
        },
    )));
    out
}

/// Rewrites `ast` so that `target` accepts it.
/// Returns the new tree, the helpers it calls, and what could not be rewritten.
pub fn transpile(ast: Ast, target: &Target) -> (Ast, BTreeSet<Helper>, Vec<String>) {
    let mut transpiler = Transpiler {
        target: target.clone(),
        helpers: BTreeSet::new(),
        errors: Vec::new(),
        repeat_body_next: false,
        repeat_bodies: Vec::new(),
    };
    let ast = VisitorMut::visit_ast(&mut transpiler, ast);
    if !target.syntax.goto {
        Visitor::visit_ast(&mut transpiler, &ast);
    }
    let (ast, shims, errors) = shim::apply(ast, target);
    transpiler
        .helpers
        .extend(shims.into_iter().map(Helper::Shim));
    transpiler.errors.extend(errors);
    (ast, transpiler.helpers, transpiler.errors)
}

struct Transpiler {
    target: Target,
    helpers: BTreeSet<Helper>,
    errors: Vec<String>,
    /// Set by `repeat` so the next block knows it is the loop body.
    repeat_body_next: bool,
    /// For each block being visited, whether it is the body of a `repeat`.
    repeat_bodies: Vec<bool>,
}

impl Transpiler {
    fn binary_helper(&self, binop: &BinOp) -> Option<Helper> {
        let bitwise = self.target.bitwise() != Bitwise::Operators;
        match binop {
            BinOp::DoubleSlash(_) if !self.target.syntax.floor_division => {
                Some(Helper::FloorDivision)
            }
            BinOp::Ampersand(_) if bitwise => Some(Helper::And),
            BinOp::Pipe(_) if bitwise => Some(Helper::Or),
            BinOp::Tilde(_) if bitwise => Some(Helper::Xor),
            BinOp::DoubleLessThan(_) if bitwise => Some(Helper::ShiftLeft),
            BinOp::DoubleGreaterThan(_) if bitwise => Some(Helper::ShiftRight),
            _ => None,
        }
    }

    fn lower_continue(&self, body: &Block, scoped_until: bool) -> Option<Block> {
        if self.target.syntax.goto {
            return None;
        }
        goto::lower_continue(body, scoped_until)
    }

    fn unsupported(&mut self, node: &impl Node, what: &str) {
        let line = node
            .start_position()
            .map_or(0, full_moon::tokenizer::Position::line);
        self.errors.push(format!(
            "line {line}: {what} is not supported on {}",
            self.target
        ));
    }

    /// `helper(args...)`, keeping the whitespace around the original expression.
    fn call(&mut self, helper: Helper, args: &[&Expression], mut before: String) -> Expression {
        self.helpers.insert(helper);
        let mut after = String::new();
        let mut texts = Vec::with_capacity(args.len());
        for (index, arg) in args.iter().enumerate() {
            let mut text = arg.to_string();
            let (leading, trailing) = arg.surrounding_trivia();
            if index == 0 && before.is_empty() && leading.iter().all(|token| is_whitespace(token)) {
                let start = text.len() - text.trim_start().len();
                before = text.drain(..start).collect();
            }
            if trailing.iter().all(|token| is_whitespace(token)) {
                let whitespace = text.split_off(text.trim_end().len());
                if index == args.len() - 1 {
                    after = whitespace;
                }
            }
            texts.push(text);
        }
        let args = texts;
        let code = format!("return {}({}){after}", helper.name(), args.join(", "));
        let ast = crate::parse(&code).expect("a helper call is valid Lua");
        let Some(LastStmt::Return(statement)) = ast.nodes().last_stmt() else {
            unreachable!("the helper call is a return statement");
        };
        let Some(Expression::FunctionCall(call)) = statement.returns().iter().next().cloned()
        else {
            unreachable!("the helper call returns a function call");
        };
        let Prefix::Name(name) = call.prefix() else {
            unreachable!("a helper is called by name");
        };
        let whitespace = Token::new(TokenType::Whitespace {
            characters: before.into(),
        });
        let name = TokenReference::new(
            vec![whitespace],
            name.token().clone(),
            name.trailing_trivia().cloned().collect(),
        );
        Expression::FunctionCall(call.with_prefix(Prefix::Name(name)))
    }
}

impl VisitorMut for Transpiler {
    fn visit_expression_end(&mut self, expression: Expression) -> Expression {
        match expression {
            Expression::BinaryOperator { lhs, binop, rhs } => match self.binary_helper(&binop) {
                Some(helper) => self.call(helper, &[&lhs, &rhs], String::new()),
                None => Expression::BinaryOperator { lhs, binop, rhs },
            },
            Expression::UnaryOperator {
                unop: UnOp::Tilde(tilde),
                expression: operand,
            } if self.target.bitwise() != Bitwise::Operators => {
                let before: String = tilde
                    .leading_trivia()
                    .filter(|token| is_whitespace(token))
                    .map(ToString::to_string)
                    .collect();
                self.call(Helper::Not, &[&operand], before)
            }
            expression => expression,
        }
    }

    fn visit_local_assignment(&mut self, assignment: LocalAssignment) -> LocalAssignment {
        if self.target.syntax.attributes {
            return assignment;
        }
        let attributes: Vec<Option<Attribute>> = assignment
            .attributes()
            .map(Option::<&Attribute>::cloned)
            .collect();
        // `<close>` stays for `visit_block_end`, which needs the rest of the block.
        let kept = attributes
            .into_iter()
            .map(|attribute| attribute.filter(close::is_close))
            .collect();
        assignment.with_attributes(kept)
    }

    fn visit_repeat(&mut self, repeat: Repeat) -> Repeat {
        self.repeat_body_next = true;
        repeat
    }

    fn visit_block(&mut self, block: Block) -> Block {
        self.repeat_bodies.push(self.repeat_body_next);
        self.repeat_body_next = false;
        block
    }

    fn visit_block_end(&mut self, block: Block) -> Block {
        // A `repeat` body waits for `visit_repeat_end`, which has the `until` condition.
        if self.repeat_bodies.pop().unwrap_or(false) || self.target.syntax.attributes {
            return block;
        }
        self.lower_close(block, None)
    }

    fn visit_while_end(&mut self, node: While) -> While {
        match self.lower_continue(node.block(), false) {
            Some(body) => node.with_block(body),
            None => node,
        }
    }

    fn visit_numeric_for_end(&mut self, node: NumericFor) -> NumericFor {
        match self.lower_continue(node.block(), false) {
            Some(body) => node.with_block(body),
            None => node,
        }
    }

    fn visit_generic_for_end(&mut self, node: GenericFor) -> GenericFor {
        match self.lower_continue(node.block(), false) {
            Some(body) => node.with_block(body),
            None => node,
        }
    }

    fn visit_repeat_end(&mut self, node: Repeat) -> Repeat {
        let node = if !self.target.syntax.attributes
            && node.block().stmts().any(close::declares_close_variable)
        {
            let condition = node.until().to_string();
            let body = self.lower_close(node.block().clone(), Some(condition.trim()));
            let after = &condition[condition.trim_end().len()..];
            let code = format!(
                "{}local {UNTIL}\n{body}{}{UNTIL}{after}",
                node.repeat_token(),
                node.until_token(),
                UNTIL = close::UNTIL,
            );
            match crate::parse(&code).map(|ast| ast.nodes().stmts().next().cloned()) {
                Ok(Some(Stmt::Repeat(lowered))) => *lowered,
                _ => node,
            }
        } else {
            node
        };
        match self.lower_continue(node.block(), true) {
            Some(body) => node.with_block(body),
            None => node,
        }
    }

    fn visit_string_literal(&mut self, token: Token) -> Token {
        let TokenType::StringLiteral {
            literal,
            multi_line_depth,
            quote_type,
        } = token.token_type()
        else {
            return token;
        };
        if matches!(quote_type, StringLiteralQuoteType::Brackets) || !literal.contains('\\') {
            return token;
        }
        let rewritten = rewrite_escapes(literal, &self.target);
        if rewritten == literal.as_str() {
            return token;
        }
        Token::new(TokenType::StringLiteral {
            literal: rewritten.into(),
            multi_line_depth: *multi_line_depth,
            quote_type: *quote_type,
        })
    }
}

/// Reports the `goto`s and labels left after lowering, for targets without them.
impl Visitor for Transpiler {
    fn visit_goto(&mut self, goto: &Goto) {
        self.unsupported(goto, "goto, except to a label that ends the loop body,");
    }

    fn visit_label(&mut self, label: &Label) {
        self.unsupported(label, "a goto label");
    }
}

fn is_whitespace(token: &Token) -> bool {
    matches!(token.token_type(), TokenType::Whitespace { .. })
}

/// Spells the escapes `target` lacks as decimal escapes, which every Lua reads.
fn rewrite_escapes(literal: &str, target: &Target) -> String {
    let mut out = String::with_capacity(literal.len());
    let mut chars = literal.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(&next) = chars.peek() else {
            out.push(c);
            break;
        };
        match next {
            'x' if !target.syntax.hex_escapes => {
                chars.next();
                let digits: String = chars.by_ref().take(2).collect();
                match u8::from_str_radix(&digits, 16) {
                    Ok(byte) => {
                        write!(out, "\\{byte:03}").expect("writing to a String does not fail");
                    }
                    Err(_) => {
                        write!(out, "\\x{digits}").expect("writing to a String does not fail");
                    }
                }
            }
            'z' if !target.syntax.hex_escapes => {
                chars.next();
                while chars.peek().is_some_and(char::is_ascii_whitespace) {
                    chars.next();
                }
            }
            'u' if !target.syntax.unicode_escapes => {
                chars.next();
                let mut code = String::new();
                if chars.peek() == Some(&'{') {
                    chars.next();
                    while let Some(c) = chars.next_if(|c| *c != '}') {
                        code.push(c);
                    }
                    chars.next();
                }
                match u32::from_str_radix(&code, 16) {
                    Ok(code) => {
                        for byte in utf8_bytes(code) {
                            write!(out, "\\{byte:03}").expect("writing to a String does not fail");
                        }
                    }
                    Err(_) => {
                        write!(out, "\\u{{{code}}}").expect("writing to a String does not fail");
                    }
                }
            }
            _ => {
                out.push(c);
                out.push(next);
                chars.next();
            }
        }
    }
    out
}

/// UTF-8 as Lua 5.3 extends it, up to 2^31.
fn utf8_bytes(code: u32) -> Vec<u8> {
    if code < 0x80 {
        return vec![low_byte(code)];
    }
    let mut continuation = Vec::new();
    let mut rest = code;
    let mut first_limit = 0x3f;
    while rest > first_limit {
        continuation.push(0x80 | low_byte(rest & 0x3f));
        rest >>= 6;
        first_limit >>= 1;
    }
    let lead_mask = !low_byte(first_limit << 1) & 0xfe;
    let mut bytes = vec![lead_mask | low_byte(rest)];
    bytes.extend(continuation.into_iter().rev());
    bytes
}

fn low_byte(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transpiled(source: &str, target: &str) -> String {
        let target: Target = target.parse().unwrap();
        let (ast, _, errors) = transpile(crate::parse(source).unwrap(), &target);
        assert_eq!(errors, Vec::<String>::new());
        ast.to_string()
    }

    #[test]
    fn rewrites_operators_into_helpers() {
        assert_eq!(
            transpiled("local x = a // b + c & ~d\n", "lua5.2"),
            "local x = __mobun_band(__mobun_idiv(a, b) + c, __mobun_bnot(d))\n"
        );
        assert_eq!(
            transpiled("if a >> 2 == 1 then end", "lua5.1"),
            "if __mobun_rshift(a, 2) == 1 then end"
        );
        assert_eq!(transpiled("x = a // b", "lua5.3"), "x = a // b");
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

    fn errors(source: &str, target: &str) -> Vec<String> {
        let target: Target = target.parse().unwrap();
        transpile(crate::parse(source).unwrap(), &target).2
    }

    #[test]
    fn lowers_goto_continue() {
        assert_eq!(
            transpiled(
                "for i = 1, 3 do\n  if i == 2 then goto continue end\n  f(i)\n  ::continue::\nend\n",
                "lua5.1"
            ),
            "for i = 1, 3 do\n  repeat if i == 2 then break end\n  f(i)\n  until true\nend\n"
        );
        assert_eq!(
            transpiled("while x do goto next; f() ::next:: end", "lua5.1"),
            "while x do repeat do break end; f() until true end"
        );
        assert_eq!(
            transpiled("repeat if x then goto c end ::c:: until y", "lua5.1"),
            "repeat repeat if x then break end until true until y"
        );
        let source = "for i = 1, 3 do goto continue ::continue:: end";
        assert_eq!(transpiled(source, "lua5.2"), source);
    }

    #[test]
    fn keeps_break_leaving_the_outer_loop() {
        assert_eq!(
            transpiled(
                "for _, v in t do\n  if v then goto continue else break end\n  ::continue::\nend",
                "lua5.1"
            ),
            "for _, v in t do\n  local __mobun_break = false repeat if v then break else \
             __mobun_break = true break end\n  until true if __mobun_break then break end\nend"
        );
        assert_eq!(
            transpiled("while a do while b do break end goto c ::c:: end", "lua5.1"),
            "while a do repeat while b do break end break until true end"
        );
    }

    #[test]
    fn reports_goto_it_cannot_lower() {
        let error =
            "line 1: goto, except to a label that ends the loop body, is not supported on lua5.1";
        // From a nested loop, `break` would leave the wrong loop.
        assert!(
            errors("while a do while b do goto c end ::c:: end", "lua5.1")
                .contains(&error.to_owned())
        );
        // `until` sees the body's locals, which an inner loop would hide.
        assert!(
            errors("repeat local x = f() goto c ::c:: until x", "lua5.1")
                .contains(&error.to_owned())
        );
        // The label does not end the body.
        assert!(errors("while a do goto c ::c:: f() end", "lua5.1").contains(&error.to_owned()));
        assert!(errors("goto c ::c::", "lua5.1").contains(&error.to_owned()));
    }

    #[test]
    fn parses_a_label_after_an_expression() {
        assert!(crate::parse("x = y\n::done::\n").is_ok());
    }

    #[test]
    fn lowers_close_variables() {
        assert_eq!(
            transpiled(
                "do\n  local f <close>, g <const> = x, 1\n  use(f)\nend\n",
                "lua5.3"
            ),
            "do\n  local f , g = x, 1\n  __mobun_closable(f, \"f\")\n  \
             __mobun_close(f, pcall(function()\n  use(f)\n  end))\nend\n"
        );
        assert_eq!(
            transpiled("local f <close> = x\nreturn ...\n", "lua5.2"),
            "local f = x\n__mobun_closable(f, \"f\")\n\
             local __mobun_r = __mobun_pack(__mobun_close(f, pcall(function(...)\nreturn ...\n\
             end, ...)))\nif __mobun_r[1] ~= __mobun_done then\n  \
             return __mobun_unpack(__mobun_r, 1, __mobun_r.n)\nend\n"
        );
        assert_eq!(
            transpiled("local f <close> = x\n", "lua5.4"),
            "local f <close> = x\n"
        );
    }

    #[test]
    fn reports_a_goto_into_the_scope_of_a_close_variable() {
        assert_eq!(
            errors("goto skip\nlocal f <close> = x\n::skip::\n", "lua5.3"),
            ["line 2: a goto into the scope of a <close> variable is not supported on lua5.3"]
        );
    }

    #[test]
    fn lowers_jumps_out_of_close_scopes() {
        assert_eq!(
            transpiled(
                "while x do\n  local f <close> = x\n  break\nend\n",
                "lua5.3"
            ),
            "while x do\n  local f = x\n  __mobun_closable(f, \"f\")\n  \
             local __mobun_r = __mobun_pack(__mobun_close(f, pcall(function()\n  \
             return __mobun_break\n  end)))\n  \
             if __mobun_r[1] == __mobun_break then\n    break\n  end\nend\n"
        );
        assert_eq!(
            transpiled("::top::\nlocal f <close> = x\ngoto top\n", "lua5.3"),
            "::top::\nlocal f = x\n__mobun_closable(f, \"f\")\n\
             local __mobun_r = __mobun_pack(__mobun_close(f, pcall(function()\n\
             do return __mobun_goto, \"top\" end\nreturn __mobun_done\nend)))\n\
             if __mobun_r[1] == __mobun_goto and __mobun_r[2] == \"top\" then\n  goto top\nend\n"
        );
        assert_eq!(
            transpiled("repeat\n  local f <close> = x\nuntil f\n", "lua5.3"),
            "repeat\nlocal __mobun_until\n  local f = x\n  __mobun_closable(f, \"f\")\n  \
             __mobun_close(f, pcall(function()\n__mobun_until = f\n  end))\n\
             until __mobun_until\n"
        );
    }

    #[test]
    fn rewrites_escapes_for_old_targets() {
        let lua51: Target = "lua5.1".parse().unwrap();
        let lua52: Target = "lua5.2".parse().unwrap();
        assert_eq!(rewrite_escapes(r"\x41\z   b\n", &lua51), r"\065b\n");
        assert_eq!(
            rewrite_escapes(r"\u{48}\u{e9}\u{20ac}", &lua52),
            r"\072\195\169\226\130\172"
        );
        assert_eq!(rewrite_escapes(r"\u{1F600}", &lua52), r"\240\159\152\128");
        assert_eq!(
            rewrite_escapes(r"\x41\u{e9}", &"lua5.3".parse().unwrap()),
            r"\x41\u{e9}"
        );
    }
}
