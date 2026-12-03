//! Recursive-descent lexer and parser for `.pt` files with self-teaching diagnostics.

use std::fmt;

use crate::ir::{
    EnumDef, Field, FieldAttrs, FieldType, IntRange, LenRange, RecordDef, ScalarType, Schema,
    TypeDef, UnionDef, UnionVariant,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
    pub hint: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "parse error at {}:{}: {}\n  hint: {}\n  docs: run `platonic grammar` for the full .pt syntax.",
            self.line, self.col, self.message, self.hint
        )
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Ident(String),
    Str(String),
    Int(i64),
    LBrace,
    RBrace,
    LParen,
    RParen,
    LAngle,
    RAngle,
    Colon,
    Question,
    Comma,
    At,
    DotDotEq,
    Le,
    Ge,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
    col: usize,
}

fn lex(src: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            col += 1;
            continue;
        }
        if b == b'#' || (b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        let start_col = col;
        let tok = match b {
            b'{' => {
                i += 1;
                col += 1;
                TokenKind::LBrace
            }
            b'}' => {
                i += 1;
                col += 1;
                TokenKind::RBrace
            }
            b'(' => {
                i += 1;
                col += 1;
                TokenKind::LParen
            }
            b')' => {
                i += 1;
                col += 1;
                TokenKind::RParen
            }
            b',' => {
                i += 1;
                col += 1;
                TokenKind::Comma
            }
            b':' => {
                i += 1;
                col += 1;
                TokenKind::Colon
            }
            b'?' => {
                i += 1;
                col += 1;
                TokenKind::Question
            }
            b'@' => {
                i += 1;
                col += 1;
                TokenKind::At
            }
            b'<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    i += 2;
                    col += 2;
                    TokenKind::Le
                } else {
                    i += 1;
                    col += 1;
                    TokenKind::LAngle
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    i += 2;
                    col += 2;
                    TokenKind::Ge
                } else {
                    i += 1;
                    col += 1;
                    TokenKind::RAngle
                }
            }
            b'.' => {
                if i + 2 < bytes.len() && &bytes[i..i + 3] == b"..=" {
                    i += 3;
                    col += 3;
                    TokenKind::DotDotEq
                } else {
                    return Err(ParseError {
                        line,
                        col: start_col,
                        message: "unexpected `.`".to_string(),
                        hint: "Inclusive bounds use `..=`, e.g. `string(1..=4000)`.".to_string(),
                    });
                }
            }
            b'"' => {
                i += 1;
                col += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < bytes.len() {
                    let ch = src[i..].chars().next().ok_or_else(|| ParseError {
                        line,
                        col,
                        message: "invalid UTF-8 in string literal".to_string(),
                        hint: "Ensure the .pt file is valid UTF-8.".to_string(),
                    })?;
                    let ch_len = ch.len_utf8();
                    if ch == '"' {
                        i += 1;
                        col += 1;
                        closed = true;
                        break;
                    } else if ch == '\\' {
                        i += 1;
                        col += 1;
                        if i >= bytes.len() {
                            break;
                        }
                        let esc = bytes[i];
                        match esc {
                            b'"' => s.push('"'),
                            b'\\' => s.push('\\'),
                            b'n' => s.push('\n'),
                            b't' => s.push('\t'),
                            _ => {
                                return Err(ParseError {
                                    line,
                                    col,
                                    message: format!("unknown string escape `\\{}`", esc as char),
                                    hint: "Supported escapes are `\\\"`, `\\\\`, `\\n`, `\\t`."
                                        .to_string(),
                                });
                            }
                        }
                        i += 1;
                        col += 1;
                    } else if ch == '\n' {
                        break;
                    } else {
                        s.push(ch);
                        i += ch_len;
                        col += 1;
                    }
                }
                if !closed {
                    return Err(ParseError {
                        line,
                        col: start_col,
                        message: "unterminated string literal".to_string(),
                        hint: "Close string literals with `\"`, e.g. `@table(\"leads\")`."
                            .to_string(),
                    });
                }
                TokenKind::Str(s)
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                if b == b'-' {
                    i += 1;
                    col += 1;
                    if i >= bytes.len() || !bytes[i].is_ascii_digit() {
                        return Err(ParseError {
                            line,
                            col: start_col,
                            message: "unexpected `-` outside integer literal".to_string(),
                            hint: "Identifiers use letters, digits, and `_` (e.g. `published_at`)."
                                .to_string(),
                        });
                    }
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                    col += 1;
                }
                let raw = &src[start..i];
                let val = raw.parse::<i64>().map_err(|_| ParseError {
                    line,
                    col: start_col,
                    message: format!("integer literal `{raw}` overflows i64"),
                    hint: "Bounds must fit in a signed 64-bit integer.".to_string(),
                })?;
                TokenKind::Int(val)
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                {
                    i += 1;
                    col += 1;
                }
                TokenKind::Ident(src[start..i].to_string())
            }
            other => {
                return Err(ParseError {
                    line,
                    col: start_col,
                    message: format!("unexpected character `{}`", other as char),
                    hint: "Valid top-level items are `enum`, `record`, and `union`.".to_string(),
                });
            }
        };

        tokens.push(Token {
            kind: tok,
            line,
            col: start_col,
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        col,
    });
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.tokens[self.pos].kind
    }

    fn next(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn eat_comma(&mut self) {
        if matches!(self.peek_kind(), TokenKind::Comma) {
            self.next();
        }
    }

    fn expect_ident(&mut self, expected_what: &str, hint: &str) -> Result<String, ParseError> {
        let tok = self.next();
        match tok.kind {
            TokenKind::Ident(s) => Ok(s),
            other => Err(ParseError {
                line: tok.line,
                col: tok.col,
                message: format!("expected {expected_what}, found `{other:?}`"),
                hint: hint.to_string(),
            }),
        }
    }

    fn expect_str(&mut self, expected_what: &str, hint: &str) -> Result<String, ParseError> {
        let tok = self.next();
        match tok.kind {
            TokenKind::Str(s) => Ok(s),
            _ => Err(ParseError {
                line: tok.line,
                col: tok.col,
                message: format!("expected string literal for {expected_what}"),
                hint: hint.to_string(),
            }),
        }
    }

    fn expect_token(&mut self, kind: TokenKind, expected_str: &str, hint: &str) -> Result<(), ParseError> {
        let tok = self.next();
        if tok.kind == kind {
            Ok(())
        } else {
            Err(ParseError {
                line: tok.line,
                col: tok.col,
                message: format!("expected `{expected_str}`"),
                hint: hint.to_string(),
            })
        }
    }

    fn parse_schema(&mut self) -> Result<Schema, ParseError> {
        let mut types = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::Eof) {
            let tok = self.peek().clone();
            match &tok.kind {
                TokenKind::Ident(kw) if kw == "enum" => {
                    types.push(TypeDef::Enum(self.parse_enum()?));
                }
                TokenKind::Ident(kw) if kw == "record" => {
                    types.push(TypeDef::Record(self.parse_record()?));
                }
                TokenKind::Ident(kw) if kw == "union" => {
                    types.push(TypeDef::Union(self.parse_union()?));
                }
                TokenKind::Ident(kw) => {
                    return Err(ParseError {
                        line: tok.line,
                        col: tok.col,
                        message: format!("unknown top-level keyword `{kw}`"),
                        hint: "Top-level declarations must start with `enum`, `record`, or `union`.".to_string(),
                    });
                }
                _ => {
                    return Err(ParseError {
                        line: tok.line,
                        col: tok.col,
                        message: "expected top-level declaration (`enum`, `record`, or `union`)"
                            .to_string(),
                        hint: "Example: `record LeadInput @table(\"leads\") { email: email(<= 254) @trim }`".to_string(),
                    });
                }
            }
        }
        Ok(Schema { types })
    }

    fn parse_enum(&mut self) -> Result<EnumDef, ParseError> {
        self.next(); // `enum`
        let name = self.expect_ident("enum name", "Example: `enum LeadKind { consult support }`")?;
        self.expect_token(TokenKind::LBrace, "{", "Open enum variants with `{`.")?;
        let mut variants = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            let v = self.expect_ident(
                "enum variant name",
                "Enum variants are identifiers like `consult` or `support`.",
            )?;
            variants.push(v);
            self.eat_comma();
        }
        self.expect_token(TokenKind::RBrace, "}", "Close enum block with `}`.")?;
        Ok(EnumDef { name, variants })
    }

    fn parse_record(&mut self) -> Result<RecordDef, ParseError> {
        self.next(); // `record`
        let name = self.expect_ident(
            "record name",
            "Example: `record LeadInput @table(\"leads\") { ... }`",
        )?;
        let mut table = None;
        while matches!(self.peek_kind(), TokenKind::At) {
            let at_tok = self.next();
            let dec = self.expect_ident(
                "record decorator name",
                "Records support `@table(\"table_name\")`.",
            )?;
            if dec != "table" {
                return Err(ParseError {
                    line: at_tok.line,
                    col: at_tok.col,
                    message: format!("unknown record decorator `@{dec}`"),
                    hint: "Records support `@table(\"table_name\")`; field decorators (`@trim`, `@wire`, `@alias`) go on fields inside `{ ... }`.".to_string(),
                });
            }
            self.expect_token(
                TokenKind::LParen,
                "(",
                "Pass table name in parentheses: `@table(\"leads\")`.",
            )?;
            let tbl = self.expect_str(
                "SQL table name",
                "Use a quoted SQL table name, e.g. `@table(\"leads\")`.",
            )?;
            self.expect_token(TokenKind::RParen, ")", "Close `@table(\"...\")` with `)`.")?;
            table = Some(tbl);
        }

        self.expect_token(TokenKind::LBrace, "{", "Open record fields with `{`.")?;
        let mut fields = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            fields.push(self.parse_field()?);
            self.eat_comma();
        }
        self.expect_token(TokenKind::RBrace, "}", "Close record block with `}`.")?;
        Ok(RecordDef {
            name,
            table,
            fields,
        })
    }

    fn parse_union(&mut self) -> Result<UnionDef, ParseError> {
        self.next(); // `union`
        let name = self.expect_ident(
            "union name",
            "Example: `union DeliveryState { Pending { queued_at: iso8601 } }`",
        )?;
        self.expect_token(TokenKind::LBrace, "{", "Open union variants with `{`.")?;
        let mut variants = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            let vname = self.expect_ident(
                "union variant name",
                "Example: `Pending { queued_at: iso8601 }`",
            )?;
            self.expect_token(
                TokenKind::LBrace,
                "{",
                "Union variants carry a field block `{ ... }` (empty `{}` for unit variants).",
            )?;
            let mut fields = Vec::new();
            while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
                fields.push(self.parse_field()?);
                self.eat_comma();
            }
            self.expect_token(TokenKind::RBrace, "}", "Close union variant with `}`.")?;
            self.eat_comma();
            variants.push(UnionVariant {
                name: vname,
                fields,
            });
        }
        self.expect_token(TokenKind::RBrace, "}", "Close union block with `}`.")?;
        Ok(UnionDef { name, variants })
    }

    fn parse_field(&mut self) -> Result<Field, ParseError> {
        let name = self.expect_ident(
            "field name",
            "Fields look like `email: email(<= 254) @trim` or `page?: string(<= 512)`.",
        )?;
        let optional = if matches!(self.peek_kind(), TokenKind::Question) {
            self.next();
            true
        } else {
            false
        };
        self.expect_token(
            TokenKind::Colon,
            ":",
            "Separate field name and type with `:`, e.g. `email: email(<= 254)`.",
        )?;
        let ty = self.parse_field_type()?;
        let attrs = self.parse_field_attrs()?;
        Ok(Field {
            name,
            optional,
            ty,
            attrs,
        })
    }

    fn parse_field_type(&mut self) -> Result<FieldType, ParseError> {
        let tok = self.peek().clone();
        let name = self.expect_ident(
            "field type",
            "Valid types: `string`, `email`, `iso8601`, `int`, `bool`, `list<T>`, or a defined type name.",
        )?;

        match name.as_str() {
            "string" => {
                let range = self.maybe_parse_len_range()?;
                Ok(FieldType::Scalar(ScalarType::String(range)))
            }
            "email" => {
                let range = self.maybe_parse_len_range()?;
                Ok(FieldType::Scalar(ScalarType::Email(range)))
            }
            "iso8601" => Ok(FieldType::Scalar(ScalarType::Iso8601)),
            "bool" => Ok(FieldType::Scalar(ScalarType::Bool)),
            "int" => {
                let range = self.maybe_parse_int_range()?;
                Ok(FieldType::Scalar(ScalarType::Int(range)))
            }
            "list" => {
                self.expect_token(
                    TokenKind::LAngle,
                    "<",
                    "Specify list element type with angle brackets: `list<string(1..=64)>`.",
                )?;
                let inner = self.parse_field_type()?;
                self.expect_token(TokenKind::RAngle, ">", "Close `list<...>` with `>`.")?;
                Ok(FieldType::List(Box::new(inner)))
            }
            _ => {
                if matches!(self.peek_kind(), TokenKind::LParen) {
                    return Err(ParseError {
                        line: tok.line,
                        col: tok.col,
                        message: format!("type `{name}` does not accept constraint parentheses"),
                        hint: "Constraint bounds `(min..=max)` / `(<= max)` apply only to `string`, `email`, and `int`.".to_string(),
                    });
                }
                Ok(FieldType::Named(name))
            }
        }
    }

    fn maybe_parse_len_range(&mut self) -> Result<LenRange, ParseError> {
        if !matches!(self.peek_kind(), TokenKind::LParen) {
            return Ok(LenRange::default());
        }
        let r = self.parse_int_bounds_in_parens()?;
        let to_usize = |v: i64, line: usize, col: usize| -> Result<usize, ParseError> {
            usize::try_from(v).map_err(|_| ParseError {
                line,
                col,
                message: format!("length bound `{v}` cannot be negative"),
                hint: "String/email length bounds must be >= 0, e.g. `string(1..=4000)`."
                    .to_string(),
            })
        };
        let tok = self.peek();
        let min = match r.min {
            Some(v) => Some(to_usize(v, tok.line, tok.col)?),
            None => None,
        };
        let max = match r.max {
            Some(v) => Some(to_usize(v, tok.line, tok.col)?),
            None => None,
        };
        Ok(LenRange { min, max })
    }

    fn maybe_parse_int_range(&mut self) -> Result<IntRange, ParseError> {
        if !matches!(self.peek_kind(), TokenKind::LParen) {
            return Ok(IntRange::default());
        }
        self.parse_int_bounds_in_parens()
    }

    fn parse_int_bounds_in_parens(&mut self) -> Result<IntRange, ParseError> {
        self.next(); // `(`
        let tok = self.next();
        let range = match tok.kind {
            TokenKind::Le => {
                let n = self.expect_int(
                    "upper bound after `<=`",
                    "Example: `email(<= 254)` or `string(<= 512)`.",
                )?;
                IntRange {
                    min: None,
                    max: Some(n),
                }
            }
            TokenKind::Ge => {
                let n = self.expect_int(
                    "lower bound after `>=`",
                    "Example: `int(>= 0)` or `string(>= 1)`.",
                )?;
                IntRange {
                    min: Some(n),
                    max: None,
                }
            }
            TokenKind::Int(min) => {
                self.expect_token(
                    TokenKind::DotDotEq,
                    "..=",
                    "Use `..=` for inclusive range bounds, e.g. `string(1..=4000)`.",
                )?;
                let max = self.expect_int(
                    "upper bound after `..=`",
                    "Example: `string(1..=4000)`.",
                )?;
                IntRange {
                    min: Some(min),
                    max: Some(max),
                }
            }
            _ => {
                return Err(ParseError {
                    line: tok.line,
                    col: tok.col,
                    message: "invalid constraint inside `(...)`".to_string(),
                    hint: "Supported bounds: `(min..=max)`, `(<= max)`, or `(>= min)`."
                        .to_string(),
                });
            }
        };
        self.expect_token(TokenKind::RParen, ")", "Close constraint with `)`.")?;
        Ok(range)
    }

    fn expect_int(&mut self, what: &str, hint: &str) -> Result<i64, ParseError> {
        let tok = self.next();
        match tok.kind {
            TokenKind::Int(n) => Ok(n),
            _ => Err(ParseError {
                line: tok.line,
                col: tok.col,
                message: format!("expected integer for {what}"),
                hint: hint.to_string(),
            }),
        }
    }

    fn parse_field_attrs(&mut self) -> Result<FieldAttrs, ParseError> {
        let mut attrs = FieldAttrs::default();
        while matches!(self.peek_kind(), TokenKind::At) {
            let at_tok = self.next();
            let dec = self.expect_ident(
                "field decorator",
                "Supported field decorators: `@trim`, `@wire(\"key\")`, `@alias(\"key\")`.",
            )?;
            match dec.as_str() {
                "trim" => attrs.trim = true,
                "wire" => {
                    self.expect_token(
                        TokenKind::LParen,
                        "(",
                        "Pass wire key in parentheses: `@wire(\"publishedAt\")`.",
                    )?;
                    let k = self.expect_str(
                        "@wire key",
                        "Example: `@wire(\"publishedAt\")`.",
                    )?;
                    self.expect_token(TokenKind::RParen, ")", "Close `@wire(...)` with `)`.")?;
                    attrs.wire = Some(k);
                }
                "alias" => {
                    self.expect_token(
                        TokenKind::LParen,
                        "(",
                        "Pass alias key in parentheses: `@alias(\"published\")`.",
                    )?;
                    let k = self.expect_str(
                        "@alias key",
                        "Example: `@alias(\"published\")`.",
                    )?;
                    self.expect_token(TokenKind::RParen, ")", "Close `@alias(...)` with `)`.")?;
                    attrs.aliases.push(k);
                }
                "not_empty" | "nonempty" | "required" => {
                    return Err(ParseError {
                        line: at_tok.line,
                        col: at_tok.col,
                        message: format!("unknown decorator `@{dec}`"),
                        hint: "Use `string(1..=N) @trim` instead of `@not_empty`; non-`?` fields are already required.".to_string(),
                    });
                }
                other => {
                    return Err(ParseError {
                        line: at_tok.line,
                        col: at_tok.col,
                        message: format!("unknown field decorator `@{other}`"),
                        hint: "Supported field decorators: `@trim`, `@wire(\"key\")`, `@alias(\"key\")`.".to_string(),
                    });
                }
            }
        }
        Ok(attrs)
    }
}

/// Parse `.pt` source text into a raw `Schema` IR.
pub fn parse_pt(src: &str) -> Result<Schema, ParseError> {
    let tokens = lex(src)?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_schema()
}
