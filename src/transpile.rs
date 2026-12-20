use std::fmt::Write;

use full_moon::{
    ast::{
        Ast, LocalAssignment,
        lua52::{Goto, Label},
        lua54::Attribute,
    },
    node::Node,
    tokenizer::{StringLiteralQuoteType, Token, TokenType},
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
                    Ok(byte) => {
                        write!(out, "\\{byte:03}").expect("writing to a String does not fail");
                    }
                    Err(_) => {
                        write!(out, "\\x{digits}").expect("writing to a String does not fail");
                    }
                }
            }
            'z' if !target.hex_escapes => {
                chars.next();
                while chars.peek().is_some_and(char::is_ascii_whitespace) {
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
