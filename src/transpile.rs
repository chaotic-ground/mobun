use std::collections::BTreeSet;

use full_moon::{
    ast::{
        Ast, BinOp, Expression, LastStmt, LocalAssignment, Prefix, UnOp,
        lua52::{Goto, Label},
        lua54::Attribute,
    },
    node::Node,
    tokenizer::{StringLiteralQuoteType, Token, TokenReference, TokenType},
    visitors::VisitorMut,
};

use crate::target::{Bitwise, Target};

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
        }
    }

    /// The name of the matching function in `bit32` and LuaJIT's `bit`.
    fn library_name(self) -> &'static str {
        match self {
            Helper::FloorDivision => unreachable!("floor division is not bitwise"),
            Helper::And => "band",
            Helper::Or => "bor",
            Helper::Xor => "bxor",
            Helper::Not => "bnot",
            Helper::ShiftLeft => "lshift",
            Helper::ShiftRight => "rshift",
        }
    }
}

/// Lua that defines `helpers` for `target`, to go before the modules.
pub fn helper_definitions(helpers: &BTreeSet<Helper>, target: &Target) -> String {
    let mut out = String::new();
    let bitwise = || {
        helpers
            .iter()
            .filter(|helper| **helper != Helper::FloorDivision)
    };
    if helpers.contains(&Helper::FloorDivision) {
        out.push_str("local __mobun_floor = math.floor\n");
        out.push_str("local function __mobun_idiv(a, b)\n  return __mobun_floor(a / b)\nend\n");
    }
    match target.bitwise {
        Bitwise::Operators => {}
        Bitwise::Bit32 => {
            for helper in bitwise() {
                out.push_str(&format!(
                    "local {} = bit32.{}\n",
                    helper.name(),
                    helper.library_name()
                ));
            }
        }
        Bitwise::Bit => {
            if bitwise().next().is_some() {
                out.push_str("local __mobun_bit = bit or require(\"bit\")\n");
            }
            for helper in bitwise() {
                out.push_str(&format!(
                    "local {} = __mobun_bit.{}\n",
                    helper.name(),
                    helper.library_name()
                ));
            }
        }
        Bitwise::None => {
            if bitwise().next().is_some() {
                out.push_str(PURE_BITWISE_BASE);
            }
            for helper in bitwise() {
                out.push_str(pure_bitwise(*helper));
            }
        }
    }
    out
}

/// Applies `rule` to each pair of bits of two 32-bit unsigned numbers.
const PURE_BITWISE_BASE: &str = r#"local function __mobun_bits(a, b, rule)
  a, b = a % 4294967296, b % 4294967296
  local result, bit = 0, 1
  for _ = 1, 32 do
    local x, y = a % 2, b % 2
    if rule(x + y) then
      result = result + bit
    end
    a, b, bit = (a - x) / 2, (b - y) / 2, bit * 2
  end
  return result
end
"#;

fn pure_bitwise(helper: Helper) -> &'static str {
    match helper {
        Helper::FloorDivision => unreachable!("floor division is not bitwise"),
        Helper::And => {
            "local function __mobun_band(a, b)\n  return __mobun_bits(a, b, function(sum) return sum == 2 end)\nend\n"
        }
        Helper::Or => {
            "local function __mobun_bor(a, b)\n  return __mobun_bits(a, b, function(sum) return sum > 0 end)\nend\n"
        }
        Helper::Xor => {
            "local function __mobun_bxor(a, b)\n  return __mobun_bits(a, b, function(sum) return sum == 1 end)\nend\n"
        }
        Helper::Not => {
            "local function __mobun_bnot(a)\n  return 4294967295 - a % 4294967296\nend\n"
        }
        Helper::ShiftLeft => {
            "local function __mobun_lshift(a, n)\n  if n >= 32 then\n    return 0\n  end\n  return a % 4294967296 * 2 ^ n % 4294967296\nend\n"
        }
        Helper::ShiftRight => {
            "local function __mobun_rshift(a, n)\n  if n >= 32 then\n    return 0\n  end\n  return math.floor(a % 4294967296 / 2 ^ n)\nend\n"
        }
    }
}

/// Rewrites `ast` so that `target` accepts it.
/// Returns the new tree, the helpers it calls, and what could not be rewritten.
pub fn transpile(ast: Ast, target: &Target) -> (Ast, BTreeSet<Helper>, Vec<String>) {
    let mut transpiler = Transpiler {
        target: *target,
        helpers: BTreeSet::new(),
        errors: Vec::new(),
    };
    let ast = transpiler.visit_ast(ast);
    (ast, transpiler.helpers, transpiler.errors)
}

struct Transpiler {
    target: Target,
    helpers: BTreeSet<Helper>,
    errors: Vec<String>,
}

impl Transpiler {
    fn binary_helper(&self, binop: &BinOp) -> Option<Helper> {
        let bitwise = self.target.bitwise != Bitwise::Operators;
        match binop {
            BinOp::DoubleSlash(_) if !self.target.floor_division => Some(Helper::FloorDivision),
            BinOp::Ampersand(_) if bitwise => Some(Helper::And),
            BinOp::Pipe(_) if bitwise => Some(Helper::Or),
            BinOp::Tilde(_) if bitwise => Some(Helper::Xor),
            BinOp::DoubleLessThan(_) if bitwise => Some(Helper::ShiftLeft),
            BinOp::DoubleGreaterThan(_) if bitwise => Some(Helper::ShiftRight),
            _ => None,
        }
    }

    fn unsupported(&mut self, node: &impl Node, what: &str) {
        let line = node.start_position().map_or(0, |position| position.line());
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
                before = text[..start].to_owned();
                text.drain(..start);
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
        let ast = full_moon::parse(&code).expect("a helper call is valid Lua");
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
            } if self.target.bitwise != Bitwise::Operators => {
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
        if self.target.attributes {
            return assignment;
        }
        let attributes: Vec<Option<Attribute>> =
            assignment.attributes().map(|a| a.cloned()).collect();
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
            'x' if !target.hex_escapes => {
                chars.next();
                let digits: String = chars.by_ref().take(2).collect();
                match u8::from_str_radix(&digits, 16) {
                    Ok(byte) => out.push_str(&format!("\\{byte:03}")),
                    Err(_) => out.push_str(&format!("\\x{digits}")),
                }
            }
            'z' if !target.hex_escapes => {
                chars.next();
                while chars.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                    chars.next();
                }
            }
            'u' if !target.unicode_escapes => {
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
                            out.push_str(&format!("\\{byte:03}"));
                        }
                    }
                    Err(_) => out.push_str(&format!("\\u{{{code}}}")),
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
        return vec![code as u8];
    }
    let mut continuation = Vec::new();
    let mut rest = code;
    let mut first_limit = 0x3f;
    while rest > first_limit {
        continuation.push(0x80 | (rest & 0x3f) as u8);
        rest >>= 6;
        first_limit >>= 1;
    }
    let lead_mask = !(first_limit << 1) as u8 & 0xfe;
    let mut bytes = vec![lead_mask | rest as u8];
    bytes.extend(continuation.into_iter().rev());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transpiled(source: &str, target: &str) -> String {
        let target: Target = target.parse().unwrap();
        let (ast, _, errors) = transpile(full_moon::parse(source).unwrap(), &target);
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

    #[test]
    fn reports_what_it_cannot_rewrite() {
        let target: Target = "lua5.1".parse().unwrap();
        let source = "local f <close> = x\ngoto done\n::done::\n";
        let (_, _, errors) = transpile(full_moon::parse(source).unwrap(), &target);
        assert_eq!(
            errors,
            [
                "line 1: a <close> variable is not supported on lua5.1",
                "line 2: goto is not supported on lua5.1",
                "line 3: a goto label is not supported on lua5.1",
            ]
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
