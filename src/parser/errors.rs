use crate::lexer::{Token, TokenKind};
use crate::source::Span;

#[derive(Debug)]
#[must_use]
pub struct ParseErr(String, ());
impl ParseErr {
    pub fn add_tipp(&mut self, s: &str) {
        self.0 = format!("{}\n    TIPP: {}", self.0, s)
    }

    pub fn new(sp: Span, msg: &str) -> Self {
        ParseErr(format!("{msg} @ {}..{}", sp.lo, sp.hi), ())
    }

    pub fn emit(self) {
        eprintln!("ERROR: {}", self.0);
        self.cancel();
    }

    pub fn cancel(mut self) {
        self.0 = String::new();
    }
}
impl Drop for ParseErr {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            panic!("INTERNAL ERROR: '{}' was not emitted", self.0)
        }
    }
}

impl<I: Iterator<Item = Token>> super::Parser<'_, I> {
    pub fn recover_delimited(&mut self, open: TokenKind, close: TokenKind) {
        let mut depth = 0;
        loop {
            if self.current.kind == TokenKind::Eof { break; }

            if self.eat_noexpect(open) {
                depth += 1;
            } else if self.eat_noexpect(close) {
                if depth == 0 { break; }
                depth -= 1;
            } else {
                self.bump();
            }
        }
    }

    pub fn recover_parens_seq(&mut self) {
        self.recover_delimited(TokenKind::OpenParen, TokenKind::CloseParen);
    }

    pub fn recover_stmt(&mut self) {
        self.recover_delimited(TokenKind::OpenBrace, TokenKind::CloseBrace);
    }

    pub fn recover_from_eqeq_op(&mut self) {
        if let (TokenKind::Eq, TokenKind::Eq) = (self.prev_token.kind, self.current.kind)
        && self.prev_token.span.hi == self.current.span.lo {
            let sp = self.prev_token.span.to(self.current.span);
            ParseErr::new(sp, "invalid comparison operator `==`, use `=` instead").emit();
            self.bump();
        }
    }

    pub fn unexpected_err(&mut self) -> ParseErr {
        if self.current.kind != TokenKind::Eof && self.last_unexpected == Some(self.current.span) {
            todo!("FATAL ERROR: recovery failed")
        }

        let expected_count = self.expected_tokens.len() + self.expected_keywords.len() + self.expected_meta.len();
        let expected_str = self.expected_tokens.iter()
            .map(|t| t.descr())
            .chain(self.expected_keywords.iter().copied())
            .chain(self.expected_meta.iter().copied())
            .enumerate()
            .fold(String::new(), |mut b, (i, a)| {
                let is_kw = i >= self.expected_tokens.len() && i - self.expected_tokens.len() < self.expected_keywords.len();
                if is_kw { b.push('`'); }
                b.push_str(a);
                if is_kw { b.push('`'); }

                if expected_count > 2 && i == expected_count - 2 {
                    b.push_str(", or ");
                } else if expected_count == 2 && i == expected_count - 2 {
                    b.push_str(" or ");
                } else if expected_count > 1 && i < expected_count - 1 {
                    b.push_str(", ");
                }

                b
            });
        
        let found_str = if matches!(self.current.kind,
            | TokenKind::Unknown
            | TokenKind::Identifier
            | TokenKind::Integer
            | TokenKind::Double
            | TokenKind::Scientific
        ) {
            &format!("`{}`", self.current.text(self.src))
        } else {
            self.current.kind.descr()
        };

        let sp = if self.current.kind == TokenKind::Eof {
            self.prev_token.span
        } else {
            self.current.span
        };

        let msg = if expected_count > 1 {
            format!("expected one of {expected_str}, found {found_str}")
        } else if expected_count == 0 {
            format!("unexpected token: {found_str}")
        } else {
            format!("expected {expected_str}, found {found_str}")
        };
        self.last_unexpected = Some(self.current.span);

        let mut err = ParseErr::new(sp, &msg);

        if self.current.kind == TokenKind::Identifier
        && self.expected_keywords.iter().any(|w| w.eq_ignore_ascii_case("to"))
        && found_str.eq_ignore_ascii_case("`is`") {
            err.add_tipp("consider using `to` instead")
        }
        else if self.current.kind == TokenKind::Identifier
        && self.expected_keywords.iter().any(|w| w.eq_ignore_ascii_case("is"))
        && found_str.eq_ignore_ascii_case("`to`") {
            err.add_tipp("consider using `is` instead")
        }

        err
    }
}
