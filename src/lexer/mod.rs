use crate::source::FileId;

mod tokens;
mod lexer;

pub use tokens::Token;
pub use tokens::TokenKind;
pub use lexer::Lexer;

pub fn tokenize(src: &str, file: FileId) -> impl Iterator<Item = Token> {
    let mut lexer = Lexer::new(src, file);
    std::iter::from_fn(move || {
        let token = lexer.next_token();
        if token.kind != TokenKind::Eof { Some(token) } else { None }
    })
}
