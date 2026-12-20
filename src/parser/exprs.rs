use std::ops::Bound;

use crate::ast::{BinaryOp, Expr, ExprKind, Literal, UnaryOp};
use crate::lexer::{Token, TokenKind};
use crate::source::Span;

use super::{PResult, ParseErr};

#[allow(unused)]
enum Associativity {
    /// f(f(a, b), c)
    Left,
    /// f(a, f(b, c))
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precedence {
    /// `or`
    Or,
    /// `and`
    And,
    /// `<>`, `=`, `>`, `>=`, `<`, `<=`
    Comparison,
    /// `+`, `-`
    Sum,
    /// `*`, `/`
    Product,
    /// `-`, `+`, `not`, `defined`
    Prefix,
    /// `^`
    Power,
    /// `(..)`, `[..]`, `:`, `@`
    Postfix,
}

#[derive(Debug, Clone, Copy)]
enum InfixOp {
    Binary(BinaryOp),
}
impl InfixOp {
    fn from_token(t: &Token, src: &str) -> Option<Self> {
        Some(match t.kind {
            TokenKind::Plus => InfixOp::Binary(BinaryOp::Add),
            TokenKind::Minus=> InfixOp::Binary(BinaryOp::Sub),
            TokenKind::Star => InfixOp::Binary(BinaryOp::Mul),
            TokenKind::Slash=> InfixOp::Binary(BinaryOp::Div),
            TokenKind::Identifier if t.text(src).eq_ignore_ascii_case("or") => InfixOp::Binary(BinaryOp::Or),
            TokenKind::Identifier if t.text(src).eq_ignore_ascii_case("and") => InfixOp::Binary(BinaryOp::Add),
            TokenKind::UnEq => InfixOp::Binary(BinaryOp::Ne),
            TokenKind::Eq   => InfixOp::Binary(BinaryOp::Eq),
            TokenKind::Gt   => InfixOp::Binary(BinaryOp::Gt),
            TokenKind::GtEq => InfixOp::Binary(BinaryOp::Ge),
            TokenKind::Lt   => InfixOp::Binary(BinaryOp::Lt),
            TokenKind::LtEq => InfixOp::Binary(BinaryOp::Le),
            TokenKind::Caret => InfixOp::Binary(BinaryOp::Pow),

            _ => return None
        })
    }

    fn precedence(&self) -> Precedence {
        match self {
            InfixOp::Binary(BinaryOp::Or) => Precedence::Or,
            InfixOp::Binary(BinaryOp::And) => Precedence::And,
            InfixOp::Binary(
                BinaryOp::Ne | BinaryOp::Eq
                | BinaryOp::Lt | BinaryOp::Le
                | BinaryOp::Gt | BinaryOp::Ge
            ) => Precedence::Comparison,
            InfixOp::Binary(BinaryOp::Add | BinaryOp::Sub) => Precedence::Sum,
            InfixOp::Binary(BinaryOp::Mul | BinaryOp::Div) => Precedence::Product,
            InfixOp::Binary(BinaryOp::Pow) => Precedence::Power,
        }
    }

    fn associativity(&self) -> Associativity {
        Associativity::Left
    }
}

#[derive(Debug, Clone, Copy)]
enum PostfixOp {
    Call,
    Member,
    Index,
    Delegate,
}
impl PostfixOp {
    fn from_token(t: &Token) -> Option<Self> {
        Some(match t.kind {
            TokenKind::OpenParen => PostfixOp::Call,
            TokenKind::OpenBracket => PostfixOp::Index,
            TokenKind::Hash => PostfixOp::Index,
            TokenKind::At => PostfixOp::Delegate,
            TokenKind::Colon => PostfixOp::Member,
            _ => return None,
        })
    }

    fn precedence(&self) -> Precedence {
        Precedence::Postfix
    }
}

#[derive(Debug, Clone, Copy)]
enum AssocOp {
    Infix(InfixOp),
    Postfix(PostfixOp),
}
impl AssocOp {
    fn from_token(t: &Token, src: &str) -> Option<Self> {
        InfixOp::from_token(t, src).map(AssocOp::Infix)
            .or_else(|| PostfixOp::from_token(t).map(AssocOp::Postfix))
    }

    fn precedence(&self) -> Precedence {
        match self {
            AssocOp::Infix(i) => i.precedence(),
            AssocOp::Postfix(p) => p.precedence(),
        }
    }
}

impl<I: Iterator<Item = Token>> super::Parser<'_, I> {
    pub fn parse_expr(&mut self) -> PResult<Box<Expr>> {
        if self.check_keyword_noexpect("choose") {
            self.parse_ternary_expr()
        } else if self.check_noexpect(TokenKind::OpenBrace) {
            self.parse_anonfn_expr()
        } else {
            self.parse_expr_with(Bound::Unbounded)
        }
    }

    pub fn parse_place_expr(&mut self) -> PResult<Box<Expr>> {
        let mut expr = self.parse_expr()?;
        if !expr.kind.is_syntactic_place() {
            ParseErr::new(expr.span, "Expected a place like expression").emit();
            expr.kind = ExprKind::Error();
        }
        Ok(expr)
    }

    pub fn parse_stmt_expr(&mut self) -> PResult<Box<Expr>> {
        let mut expr = self.parse_expr()?;
        if !expr.kind.is_syntactic_stmt() {
            ParseErr::new(expr.span, "Expected a statement like expression").emit();
            expr.kind = ExprKind::Error();
        }
        Ok(expr)
    }

    pub fn parse_expr_with(&mut self, min_prec: Bound<Precedence>) -> PResult<Box<Expr>> {
        let lhs = self.parse_expr_start()?;

        self.parse_expr_tail(lhs, min_prec)
    }

    fn parse_expr_tail(&mut self, mut lhs: Box<Expr>, min_prec: Bound<Precedence>) -> PResult<Box<Expr>> {
        self.expected_meta.push("operator");
        while let Some(op) = AssocOp::from_token(&self.current, self.src) {
            let prec = op.precedence();

            if match min_prec {
                Bound::Included(min) => prec < min,
                Bound::Excluded(min) => prec <= min,
                Bound::Unbounded => false
            } { break; }

            let op_span = self.current.span;
            self.bump();

            self.recover_from_eqeq_op();

            lhs = match op {
                AssocOp::Infix(op) => {
                    let min_prec = match op.associativity() {
                        Associativity::Left => Bound::Excluded(prec),
                        Associativity::Right => Bound::Included(prec),
                    };

                    let rhs = self.parse_expr_with(min_prec)?;
                    let span =  lhs.span.to(rhs.span);

                    let kind = self.parse_infix_expr(op, op_span, lhs, rhs)?;

                    Box::new(Expr { kind, span })
                }
                AssocOp::Postfix(op) => {
                    let lo = lhs.span;
                    let kind = self.parse_postfix_expr(op, lhs)?;
                    let span = lo.to(self.prev_token.span);
                    
                    Box::new(Expr { kind, span })
                }
            }
        }
        Ok(lhs)
    }

    pub fn parse_expr_start(&mut self) -> PResult<Box<Expr>> {
        // Unary ops: +, -, `not`, `defined`
        // Atoms: Identifier, Number, Bool, String, (..)
        let lo = self.current.span;

        self.expected_meta.push("expression");
        let kind = {
            if self.check_keyword_noexpect("not")            { self.parse_unary_expr(UnaryOp::Not)? }
            else if self.check_keyword_noexpect("defined")   { self.parse_unary_expr(UnaryOp::Defined)? }
            else if self.check_noexpect(TokenKind::Plus)     { self.parse_unary_expr(UnaryOp::Positive)? }
            else if self.check_noexpect(TokenKind::Minus)    { self.parse_unary_expr(UnaryOp::Negate)? }
            else if self.check_noexpect(TokenKind::OpenParen){ return self.parse_parens_expr() }
            else if self.eat_keyword_noexpect("true")
                || self.eat_keyword_noexpect("false")        { ExprKind::Literal(Literal::Boolean(())) }
            else if self.eat_noexpect(TokenKind::Integer)
                || self.eat_noexpect(TokenKind::Double)
                || self.eat_noexpect(TokenKind::Scientific)  { ExprKind::Literal(Literal::Number(())) }
            else if self.eat_noexpect(TokenKind::String)     { ExprKind::Literal(Literal::String(())) }
            else if let Some(ident) = self.eat_ident_noexpect() { ExprKind::Identifier(ident) }
            else {
                return Err(self.unexpected_err())
            }
        };

        Ok(self.mk_expr(lo.to(self.prev_token.span), kind))
    }

    fn parse_unary_expr(&mut self, op: UnaryOp) -> PResult<ExprKind> {
        self.bump(); // consume op

        let expr = self.parse_expr_with(Bound::Included(Precedence::Prefix))?;

        Ok(ExprKind::Unary { op, expr })
    }

    pub fn parse_parens_expr(&mut self) -> PResult<Box<Expr>> {
        let lo = self.current.span;
        self.bump();

        let inner = match self.parse_expr() {
            Ok(x) => {
                self.expect(TokenKind::CloseParen)?;
                x
            }
            Err(e) => {
                e.emit();

                self.recover_delimited(TokenKind::OpenParen, TokenKind::CloseParen);
                self.mk_expr(lo.to(self.prev_token.span), ExprKind::Error())
            }
        };
        Ok(self.mk_expr(lo.to(self.prev_token.span), ExprKind::Parens(inner)))
    }

    fn parse_anonfn_expr(&mut self) -> PResult<Box<Expr>> {
        let block = self.parse_block()?;
        let span = block.span;
        Ok(Box::new(Expr { kind: ExprKind::AnonymousFn { block }, span }))
    }

    fn parse_ternary_expr(&mut self) -> PResult<Box<Expr>> {
        let lo = self.current.span;
        self.bump(); // consume `choose`

        let then_branch = self.parse_expr()?;

        self.expect_keyword("if")?;

        let cond = self.parse_expr()?;

        self.expect_keyword("else")?;

        let else_branch = self.parse_expr()?;

        Ok(Box::new(Expr {
            kind: ExprKind::Ternary { cond, then_branch, else_branch },
            span: lo.to(self.prev_token.span)
        }))
    }

    fn parse_infix_expr(&mut self, op: InfixOp, op_span: Span, left: Box<Expr>, right: Box<Expr>) -> PResult<ExprKind> {
        match op {
            InfixOp::Binary(op) => {
                Ok(ExprKind::Binary { op, op_span, left, right })
            }
        }
    }

    fn parse_postfix_expr(&mut self, op: PostfixOp, left: Box<Expr>) -> PResult<ExprKind> {
        match op {
            PostfixOp::Call => self.parse_call_expr(left),
            PostfixOp::Index => self.parse_index_expr(left),
            PostfixOp::Member => self.parse_member_expr(left),
            PostfixOp::Delegate => Ok(ExprKind::CreateDelegate { function: left }),
        }
    }

    fn parse_call_expr(&mut self, callee: Box<Expr>) -> PResult<ExprKind> {
        match self.parse_sequence_to_end(TokenKind::CloseParen, TokenKind::Comma, Self::parse_expr) {
            Ok(args) => Ok(ExprKind::Call { callee, args }),
            Err(e) => {
                self.recover_delimited(TokenKind::OpenParen, TokenKind::CloseParen);
                e.emit();
                Ok(ExprKind::Error())
            }
        }
    }

    fn parse_index_expr(&mut self, base: Box<Expr>) -> PResult<ExprKind> {
        let index = if self.prev_token.kind == TokenKind::Hash {
            let span = self.current.span;

            let kind = if let Some(ident) = self.eat_ident() {
                ExprKind::Identifier(ident)
            } else if self.eat(TokenKind::Integer) {
                ExprKind::Literal(Literal::Number(()))
            } else {
                return Err(self.unexpected_err())
            };
            self.mk_expr(span, kind)
        } else {
            let lo = self.prev_token.span;
            match self.parse_expr() {
                Ok(x) => {
                    self.expect(TokenKind::CloseBrace)?;
                    x
                }
                Err(e) => {
                    e.emit();

                    self.recover_delimited(TokenKind::OpenBracket, TokenKind::CloseBracket);
                    self.mk_expr(lo.to(self.prev_token.span), ExprKind::Error())
                }
            }
        };

        Ok(ExprKind::Index { base, index })
    }

    fn parse_member_expr(&mut self, base: Box<Expr>) -> PResult<ExprKind> {
        let member = self.expect_ident()?;

        Ok(ExprKind::MemberAccess { base, member })
    }

    fn mk_expr(&self, span: Span, kind: ExprKind) -> Box<Expr> {
        Box::new(Expr { kind, span })
    }
}

#[cfg(test)]
pub mod tests {
    use crate::source::{FileId, SourceMap};

    use crate::parser::{parser_from_source_file, parser_from_tokens};

    use super::*;

    fn debug_expr_xml(e: &Expr, src: &str) {
        struct Emit;
        impl std::fmt::Write for Emit {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                print!("{s}");
                Ok(())
            }
        }

        crate::ast::debug_xml::format_expr(&mut Emit, e, src)
            .unwrap()
    }

    #[test]
    fn test_name() {
        let src = r#"
    facing
    0
    ship:bounds
    shipBounds:bottomaltradar
    trgtSteer
    trgtThrott
    lookDirUp(-velocity:orbit, -body:position)
    vAng(facing:forevector, trgtSteer:forevector) < 2
    3
    ship:control:fore
    1
    0.5
    0.1
    ship:control:neutralize
    true
    periapsis <= 3000
    clamp((periapsis - 3000) / 1000, 0.1, 1)
    eta:periapsis <= 2
    -trueAltRadadr/vxcl(-body:position, velocity:surface):mag
    calcTVspd()
    (tVspd - verticalSpeed) / 5
    (body:mu / pos:sqrmagnitude) - (vxcl(pos, vel):sqrmagnitude / pos:mag) + tvAcc
    arcCos(clamp(vAcc / (availableThrust / ship:mass * tval), -1, 1))
    vxcl(-body:position, velocity:surface):mag < 10
    -body:position
    calcAnge(velocity:orbit, myPos, trgtThrott)
    "Target Angle:    " + round(calculatedAngle) + "°         "
    6
    lookDirUp(vectorCircleScaling(myPos, -vxcl(myPos, velocity:surface), calculatedAngle), myPos)
    trueAltRadadr < 1
    verticalSpeed ^ 2 / (2 * (trueAltRadadr-1) * (availableThrust / ship:mass - body:mu / myPos:sqrmagnitude))
    myPos:normalized + vxcl(myPos, -velocity:surface) * 0.1
    vAng(steerTgt, myPos) > 5
    lookDirUp(myPos:normalized + vxcl(myPos, -velocity:surface):normalized * tan(5), facing:topvector)
    lookDirUp(steerTgt, facing:topvector)
    state = 0
    state = 1
    state = 2
    max(min(value, maximum), minimum)
    v1:normalized * cos(angle) + v2:normalized * sin(angle)
    setup()
    setPe()
    descent()
    hover()
    land()
        "#;

        let mut tokens: Vec<_> = crate::lexer::tokenize(src, FileId::UNKNOWN).collect();
        tokens.push(Token { span: Span::new(src.len() as u32, src.len() as u32, FileId::UNKNOWN), kind: TokenKind::Eof });

        let mut parser = parser_from_tokens(src, &tokens);

        while let Ok(expr) = parser.parse_expr() {
            debug_expr_xml(&expr, src);
            println!();
        }
    }

    #[test]
    fn parens_recovery() {
        let src = "x + (###(\"this is recovered\")) - f(x y,)[]";

        let mut tokens: Vec<_> = crate::lexer::tokenize(src, FileId::UNKNOWN).collect();
        tokens.push(Token { span: Span::new(src.len() as u32, src.len() as u32, FileId::UNKNOWN), kind: TokenKind::Eof });

        let mut parser = parser_from_tokens(src, &tokens);

        while let Ok(expr) = parser.parse_expr() {
            debug_expr_xml(&expr, src);
            println!();
        }
    }

    #[test]
    fn parens_recovery_2() {
        let mut srcs = SourceMap::new();
        let fs = [
            srcs.add_file("binop", "x + # - y"),
            srcs.add_file("parens", "(x + #) * y"),
            srcs.add_file("arglist", "f(x, #, y)"),
            srcs.add_file("sep", "f(x y)"),
            srcs.add_file("missing", "x + (y * z"),
        ];
        
        for f in fs {
            let f = srcs.get_file(f);
            println!("-- testing file: {} --", f.name());

            let mut parser = parser_from_source_file(f);

            while !parser.tokens.is_eof() { 
                match parser.parse_expr() {
                    Ok(expr) => {
                        debug_expr_xml(&expr, f.text());
                        println!();
                    }
                    Err(e) => {
                        e.emit();
                        parser.bump();
                    }
                }
            }
        }
    }
}