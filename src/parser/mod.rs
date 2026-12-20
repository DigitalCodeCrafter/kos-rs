use crate::ast::{Ident, Program};
use crate::lexer::{Lexer, Token, TokenKind};
use crate::source::{SourceFile, Span};

mod stmts;
mod exprs;
mod errors;
use errors::ParseErr;

type PResult<T> = Result<T, ParseErr>;

pub struct Parser<'a, I> {
    src: &'a str,
    tokens: I,

    prev_token: Token,
    current: Token,

    expected_tokens: Vec<TokenKind>,
    expected_keywords: Vec<&'static str>,
    expected_meta: Vec<&'static str>,
    last_unexpected: Option<Span>,
}
impl<'a, I: Iterator<Item = Token>> Parser<'a, I> {
    pub fn new(src: &'a str, tokens: impl IntoIterator<IntoIter = I>) -> Self {
        let mut tokens = tokens.into_iter();

        Parser {
            src,
            current: tokens.next().unwrap_or(Token {
                span: Span::DUMMY,
                kind: TokenKind::Eof
            }),
            prev_token: Token {
                span: Span::DUMMY,
                kind: TokenKind::Unknown,
            },
            tokens,

            expected_tokens: Vec::new(),
            expected_keywords: Vec::new(),
            expected_meta: Vec::new(),
            last_unexpected: None,
        }
    }

    pub fn parse_script(&mut self) -> Program {
        let lo = self.current.span;
        let mut stmts = Vec::new();
        let mut directives = Vec::new();

        while self.eat(TokenKind::At) {
            let Ok(dir) = self.parse_directive() else { break; };

            directives.push(dir);
        }

        loop {
            if self.current.kind == TokenKind::Eof { break; }

            let Ok(stmt) = self.parse_stmt() else { break; };            

            stmts.push(stmt);
        }

        Program { directives, stmts, span: lo.to(self.prev_token.span) }
    }

    fn bump(&mut self) -> Token {
        let next = self.tokens.next()
            .expect("ERROR: unexpected end of token stream");

        self.prev_token = self.current;

        self.expected_tokens.clear();
        self.expected_keywords.clear();
        self.expected_meta.clear();

        std::mem::replace(&mut self.current, next)
    }

    fn check(&mut self, kind: TokenKind) -> bool {
        let exists = self.current.kind == kind;
        if !exists {
            self.expected_tokens.push(kind);
        }
        exists
    }

    fn check_keyword(&mut self, word: &'static str) -> bool {
        let exists = self.current.kind == TokenKind::Identifier
            && self.current.text(self.src).eq_ignore_ascii_case(word);
        
        if !exists {
            self.expected_keywords.push(word);
        }
        exists
    }

    fn check_noexpect(&mut self, kind: TokenKind) -> bool {
        self.current.kind == kind
    }

    fn check_keyword_noexpect(&mut self, word: &'static str) -> bool {
        self.current.kind == TokenKind::Identifier
            && self.current.text(self.src).eq_ignore_ascii_case(word)
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        let exists = self.check(kind);
        if exists {
            self.bump();
        }
        exists
    }

    fn eat_keyword(&mut self, word: &'static str) -> bool {
        let exists = self.check_keyword(word);
        if exists {
            self.bump();
        }
        exists
    }

    fn eat_ident(&mut self) -> Option<Ident> {
        if self.eat(TokenKind::Identifier) {
            Some(Ident { name: (), span: self.prev_token.span })
        } else {
            None
        }
    }

    fn eat_noexpect(&mut self, kind: TokenKind) -> bool {
        let exists = self.check_noexpect(kind);
        if exists {
            self.bump();
        }
        exists
    }

    fn eat_keyword_noexpect(&mut self, word: &'static str) -> bool {
        let exists = self.check_keyword_noexpect(word);
        if exists {
            self.bump();
        }
        exists
    }

    fn eat_ident_noexpect(&mut self) -> Option<Ident> {
        if self.eat_noexpect(TokenKind::Identifier) {
            Some(Ident { name: (), span: self.prev_token.span })
        } else {
            None
        }
    }

    fn expect(&mut self, kind: TokenKind) -> PResult<()> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.unexpected_err())
        }
    }

    fn expect_keyword(&mut self, word: &'static str) -> PResult<()> {
        if self.eat_keyword(word) {
            Ok(())
        } else {
            Err(self.unexpected_err())
        }
    }

    fn expect_ident(&mut self) -> PResult<Ident> {
        if let Some(ident) = self.eat_ident() {
            Ok(ident)
        } else {
            Err(self.unexpected_err())
        }
    }

    fn parse_sequence_to_end<T>(&mut self, close: TokenKind, sep: TokenKind, mut f: impl FnMut(&mut Self) -> PResult<T>) -> PResult<Vec<T>> {
        let mut first = true;
        let mut v = Vec::new();

        while !self.check(close) {
            if self.current.kind.is_closing_delimiter_or_eof() { break; }

            if first {
                first = false;
            } else {
                match self.expect(sep) {
                    Ok(_) => {},
                    Err(sep_err) => {
                        match f(self) {
                            Ok(t) => {
                                sep_err.emit();
                                v.push(t);
                                continue;
                            }
                            Err(e) => {
                                e.cancel();
                                return Err(sep_err);
                            }
                        }
                    }
                }
            }

            let t = f(self)?;
            v.push(t);
        }

        if let Err(e) = self.expect(close) {
            e.emit();
        }

        Ok(v)
    }
}

pub fn parser_from_source_file(src: &SourceFile) -> Parser<'_, Lexer<'_>> {
    let lexer = Lexer::new(src.text(), src.id());
    Parser::new(src.text(), lexer)
}

pub fn parser_from_tokens<'a>(src: &'a str, tokens: &[Token]) -> Parser<'a, impl Iterator<Item = Token>> {
    Parser::new(src, tokens.iter().copied())
}