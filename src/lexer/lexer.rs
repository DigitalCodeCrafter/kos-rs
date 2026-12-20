use std::str::CharIndices;
use crate::source::{FileId, Span};

use crate::lexer::{Token, TokenKind};


pub struct Lexer<'a> {
    file: FileId,
    chars: CharIndices<'a>,
    pos: usize,
}
impl<'a> Lexer<'a> {
    pub fn new(src: &'a str, file: FileId) -> Self {
        Lexer {
            file,
            chars: src.char_indices(),
            pos: 0,
        }
    }

    pub fn as_str(&self) -> &'a str {
        self.chars.as_str()
    }

    fn bump(&mut self) -> Option<char> {
        let (pos, c) = self.chars.next()?;
        debug_assert_eq!(self.pos, pos);
        self.pos = pos + c.len_utf8();
        Some(c)
    }

    fn peek(&self) -> Option<char> {
        Some(self.chars.clone().next()?.1)
    }

    fn peek_next(&self) -> Option<char> {
        let mut iter = self.chars.clone();
        iter.next()?;
        Some(iter.next()?.1)
    }

    pub fn is_eof(&self) -> bool {
        self.as_str().is_empty()
    }

    fn eat_while(&mut self, mut predicate: impl FnMut(char) -> bool) {
        while let Some(c) = self.peek() && predicate(c) {
            self.bump();
        }
    }
}

impl Lexer<'_> {
    pub fn next_token(&mut self) -> Token {
        self.skip_whitespace_and_comments();

        let start = self.pos;
        let Some(c) = self.bump() else {
            return self.new_token(self.pos, TokenKind::Eof)
        };

        let kind = match c {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '^' => TokenKind::Caret,

            '<' if self.peek() == Some('>') => {
                self.bump();
                TokenKind::UnEq
            }
            '<' if self.peek() == Some('=') => {
                self.bump();
                TokenKind::LtEq
            }
            '<' => TokenKind::Lt,

            '>' if self.peek() == Some('=') => {
                self.bump();
                TokenKind::GtEq
            }
            '>' => TokenKind::Gt,
            
            '=' => TokenKind::Eq,

            '(' => TokenKind::OpenParen,
            ')' => TokenKind::CloseParen,
            '{' => TokenKind::OpenBrace,
            '}' => TokenKind::CloseBrace,
            '[' => TokenKind::OpenBracket,
            ']' => TokenKind::CloseBracket,

            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            '#' => TokenKind::Hash,

            '.' if let Some('0'..='9') = self.peek() => self.number(true),
            '.' => TokenKind::Dot,

            '@' if self.peek() == Some('"') => {
                self.bump();
                if !self.eat_string() {
                    todo!("ERROR: unterminated string")
                }
                TokenKind::RawString
            }

            '@' => TokenKind::At,

            '"' => {
                if !self.eat_string() {
                    todo!("ERROR: unterminated string")
                }
                TokenKind::String
            }

            c if is_id_start(c) => self.identifier(),
            '0'..='9' => self.number(false),

            _ => { println!("[lexer]: unknwon token '{c}'"); TokenKind::Unknown }
        };

        self.new_token(start, kind)
    }

    fn new_token(&self, start: usize, kind: TokenKind) -> Token {
        Token { span: Span::new(start as u32, self.pos as u32, self.file), kind }
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            self.eat_while(|c| c.is_whitespace());
            if self.as_str().starts_with("//") {
                self.bump();
                self.bump();
                self.eat_while(|c| c != '\n');
                self.bump();
            } else {
                break;
            }
        }
    }

    fn number(&mut self, starts_with_decimal: bool) -> TokenKind {
        self.eat_digits();

        match self.peek() {
            Some('.') if !starts_with_decimal
            && let Some('0'..='9') = self.peek_next() => {
                self.bump();
                self.number(true)
            }
            Some('e' | 'E') => {
                self.bump();
                if !self.eat_exponent() {
                    todo!("ERROR: missing digits in exponent")
                }
                TokenKind::Scientific
            }
            _ if starts_with_decimal => TokenKind::Double,
            _ => TokenKind::Integer,
        }
    }

    fn eat_digits(&mut self) -> bool {
        let mut has_digits = false;
        loop {
            match self.peek() {
                Some('_') => self.bump(),
                Some('0'..='9') => {
                    has_digits = true;
                    self.bump()
                }
                _ => break,
            };
        }
        has_digits
    }

    fn eat_exponent(&mut self) -> bool {
        if let Some('+' | '-') = self.peek() {
            self.bump();
        }
        self.eat_digits()
    }

    fn eat_string(&mut self) -> bool {
        while let Some(c) = self.bump() {
            match c {
                '"' if self.peek() == Some('"') => {
                    self.bump();
                }
                '"' => {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn identifier(&mut self) -> TokenKind {
        self.eat_while(is_id_continue);

        TokenKind::Identifier
    }
}

impl Iterator for Lexer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        Some(self.next_token())
    }
}

fn is_id_start(c: char) -> bool {
    c == '_' || c.is_ascii_alphabetic()
}

fn is_id_continue(c: char) -> bool {
    c == '_' || c.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_symbols() {
        let src = "- + ^ / * < > <= >= = <> {} () [] @ . # : ,";
        let mut lexer = Lexer::new(src, FileId::UNKNOWN);

        let expected = {
            use TokenKind::*;
            [
                Minus, Plus, Caret, Slash, Star,
                Lt, Gt, LtEq, GtEq, Eq, UnEq,
                OpenBrace, CloseBrace,
                OpenParen, CloseParen,
                OpenBracket, CloseBracket,
                At, Dot, Hash, Colon, Comma,
                Eof,
            ]
        };

        for e in expected {
            let before = lexer.as_str();
            assert_eq!(e, lexer.next_token().kind, "{:?}", before);
        }
    }

    #[test]
    fn test_values_and_skip() {
        let src = "\"simple \"\"\"\" string\" // here we have a comment\n @\"a raw @\"\"\"\" string\" followed_by 0 .1 3.4e-5";
        let mut lexer = Lexer::new(src, FileId::UNKNOWN);

        let expected = {
            use TokenKind::*;
            [
                (String, "\"simple \"\"\"\" string\""),
                (RawString, "@\"a raw @\"\"\"\" string\""),
                (Identifier, "followed_by"),
                (Integer, "0"),
                (Double, ".1"),
                (Scientific, "3.4e-5"),
                (Eof, ""),
            ]
        };

        for e in expected {
            let before = lexer.as_str();
            let tok = lexer.next_token();
            assert_eq!(e, (tok.kind, &src[tok.span.lo as usize..tok.span.hi as usize]), "{:?}", before);
        }
    }

    #[test]
    #[should_panic]
    fn test_unlimited() {
        let src = "\"unterminated string hehehe";
        let mut lexer = Lexer::new(src, FileId::UNKNOWN);

        lexer.next_token();
    }

    #[test]
    #[should_panic]
    fn test_no_exponent() {
        let src = "1.2e heheheh";
        let mut lexer = Lexer::new(src, FileId::UNKNOWN);

        lexer.next_token();
    }

    #[test]
    #[should_panic]
    fn test_unknown() {
        let src = "$2";
        let mut lexer = Lexer::new(src, FileId::UNKNOWN);

        lexer.next_token();
    }
}
