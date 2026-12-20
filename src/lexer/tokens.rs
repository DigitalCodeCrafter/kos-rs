use crate::source::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub span: Span,
    pub kind: TokenKind,
}
impl Token {
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.span.lo as usize..self.span.hi as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Identifier,

    Integer,
    Double,
    Scientific,
    String,
    RawString,

    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `^`
    Caret,
    /// `<>`
    UnEq,
    /// `>=`
    GtEq,
    /// `<=`
    LtEq,
    /// `=`
    Eq,
    /// `>`
    Gt,
    /// `<`
    Lt,
    
    // delimiters
    
    /// `(`
    OpenParen,
    /// `)`
    CloseParen,
    /// `{`
    OpenBrace,
    /// `}`
    CloseBrace,
    /// `[`
    OpenBracket,
    /// `]`
    CloseBracket,

    // punctuation

    /// `,`
    Comma,
    /// `:`
    Colon,
    /// `#`
    Hash,
    /// `.`
    Dot,
    /// `@`
    At,

    // other
    Unknown,

    Eof,
}

impl TokenKind {
    pub fn descr(&self) -> &'static str {
        match self {
            TokenKind::Identifier   => "{identifier}",
            TokenKind::Integer      => "{integer}",
            TokenKind::Double       => "{double}",
            TokenKind::Scientific   => "{scientific}",
            TokenKind::String       => "{string}",
            TokenKind::RawString    => "{string}",
            TokenKind::Plus         => "'+'",
            TokenKind::Minus        => "'-'",
            TokenKind::Star         => "'*'",
            TokenKind::Slash        => "'/'",
            TokenKind::Caret        => "'^'",
            TokenKind::UnEq         => "'<>'",
            TokenKind::GtEq         => "'>='",
            TokenKind::LtEq         => "'<='",
            TokenKind::Eq           => "'='",
            TokenKind::Gt           => "'>'",
            TokenKind::Lt           => "'<'",
            TokenKind::OpenParen    => "'('",
            TokenKind::CloseParen   => "')'",
            TokenKind::OpenBrace    => "'{'",
            TokenKind::CloseBrace   => "'}'",
            TokenKind::OpenBracket  => "'['",
            TokenKind::CloseBracket => "']'",
            TokenKind::Comma        => "','",
            TokenKind::Colon        => "':'",
            TokenKind::Hash         => "'#'",
            TokenKind::Dot          => "'.'",
            TokenKind::At           => "'@'",
            TokenKind::Unknown      => "{unknown}",
            TokenKind::Eof          => "{EOF}",
        }
    }

    pub fn is_closing_delimiter_or_eof(&self) -> bool {
        matches!(self,
            | TokenKind::Eof
            | TokenKind::CloseBrace
            | TokenKind::CloseBracket
            | TokenKind::CloseParen
        )
    }
}
