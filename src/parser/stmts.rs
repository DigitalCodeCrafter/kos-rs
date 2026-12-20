use crate::ast::{Assignment, Block, Declaration, Directive, Stmt, StmtKind, UndeclareOption, Visibility};
use crate::lexer::{Token, TokenKind};

use super::{PResult, ParseErr};


impl<I: Iterator<Item = Token>> super::Parser<'_, I> {
    pub fn parse_stmt(&mut self) -> PResult<Stmt> {
        let lo = self.current.span;

        self.expected_meta.push("statement");
        let kind = if self.eat_noexpect(TokenKind::Dot) {
            StmtKind::Empty
        } else if self.check_noexpect(TokenKind::OpenBrace) {
            StmtKind::Block(self.parse_block()?)
        } else if self.eat_noexpect(TokenKind::At) {
            self.parse_directive()?;
            ParseErr::new(lo.to(self.prev_token.span), "directives should be placed at the top of the file.").emit();
            StmtKind::Error()
        } else if self.eat_keyword_noexpect("set") {
            self.parse_set_stmt()?
        } else if self.eat_keyword_noexpect("if") {
            self.parse_if_stmt()?
        } else if self.eat_keyword_noexpect("until") {
            self.parse_until_stmt()?
        } else if self.eat_keyword_noexpect("from") {
            self.parse_from_stmt()?
        } else if self.eat_keyword_noexpect("unlock") {
            let target = self.parse_undeclare_option()?;
            StmtKind::Unlock { target }
        } else if self.eat_keyword_noexpect("print") {
            self.parse_print_stmt()?
        } else if self.eat_keyword_noexpect("toggle") {
            StmtKind::Toggle { target: self.parse_place_expr()? }
        } else if self.eat_keyword_noexpect("wait") {
            self.parse_wait_stmt()?
        } else if self.eat_keyword_noexpect("when") {
            self.parse_when_stmt()?
        } else if self.eat_keyword_noexpect("stage") {
            StmtKind::Stage
        } else if self.eat_keyword_noexpect("clearscreen") {
            StmtKind::Clearscreen
        } else if self.eat_keyword_noexpect("add") {
            StmtKind::Add { node: self.parse_expr()? }
        } else if self.eat_keyword_noexpect("remove") {
            StmtKind::Remove { node: self.parse_expr()? }
        } else if self.eat_keyword_noexpect("log") {
            self.parse_log_stmt()?
        } else if self.eat_keyword_noexpect("break") {
            StmtKind::Break
        } else if self.eat_keyword_noexpect("preserve") {
            StmtKind::Preserve
        } else if self.check_keyword_noexpect("parameter")
        || self.check_keyword_noexpect("function")
        || self.check_keyword_noexpect("lock")
        || self.check_keyword_noexpect("global")
        || self.check_keyword_noexpect("local")
        || self.eat_keyword_noexpect("declare") {
            self.parse_declaration_stmt()?
        } else if self.eat_keyword_noexpect("return") {
            StmtKind::Return { value: self.parse_expr().map_err(|e| e.cancel()).ok() }
        } else if self.eat_keyword_noexpect("switch") {
            self.expect_keyword("to")?;
            StmtKind::Switch { volume: self.parse_expr()? }
        } else if self.eat_keyword_noexpect("edit") {
            StmtKind::Edit { path: self.parse_expr()? }
        } else if self.eat_keyword_noexpect("run") {
            self.parse_run_stmt()?
        } else if self.eat_keyword_noexpect("compile") {
            self.parse_compile_stmt()?
        } else if self.eat_keyword_noexpect("list") {
            self.parse_list_stmt()?
        } else if self.eat_keyword_noexpect("for") {
            self.parse_for_stmt()?
        } else if self.eat_keyword_noexpect("unset") {
            let target = self.parse_undeclare_option()?;
            StmtKind::Unset { target }
        } else if self.eat_keyword_noexpect("reboot") {
            StmtKind::Reboot
        } else if self.eat_keyword_noexpect("shutdown") {
            StmtKind::Shutdown
        } else {
            self.parse_expr_stmt()?
        };
        
        if kind.requires_eoi() {
            self.expect(TokenKind::Dot)?;
        } else {
            self.eat(TokenKind::Dot);
        }

        let span = lo.to(self.prev_token.span);
        Ok(Stmt { kind, span })
    }

    pub fn parse_block(&mut self) -> PResult<Box<Block>> {
        let lo = self.current.span;
        self.expect(TokenKind::OpenBrace)?;

        let mut stmts = Vec::new();

        while !self.eat(TokenKind::CloseBrace) {
            if self.current.kind == TokenKind::Eof { break; }

            let stmt = match self.parse_stmt() {
                Ok(s) => s,
                Err(e) => {
                    e.emit();

                    self.recover_stmt();
                    Stmt { kind: StmtKind::Error(), span: self.current.span }
                }
            };

            stmts.push(stmt);
        }
        let span = lo.to(self.prev_token.span);
        
        Ok(Box::new(Block { stmts, span }))
    }

    pub fn parse_directive(&mut self) -> PResult<Directive> {
        let ctor = if self.eat_keyword("clobberbuiltins") {
            Directive::ClobberBuiltins
        } else if self.eat_keyword("lazyglobal") {
            Directive::LazyGlobal
        } else {
            return Err(self.unexpected_err());
        };

        let value = if self.eat_keyword("on") {
            true
        } else if self.eat_keyword("off") {
            false
        } else {
            return Err(self.unexpected_err());
        };

        self.expect(TokenKind::Dot)?;

        Ok((ctor)(value))
    }

    fn parse_set_stmt(&mut self) -> PResult<StmtKind> {
        let mut assignments = Vec::new();

        loop {
            if self.current.kind == TokenKind::Eof { break; }
            let lo = self.current.span;

            let target = self.parse_place_expr()?;

            self.expect_keyword("to")?;

            let value = self.parse_expr()?;

            assignments.push(Assignment {
                span: lo.to(value.span),
                target,
                value,
            });

            if !self.eat(TokenKind::Comma) { break; }
        }

        Ok(StmtKind::Set { assignments })
    }

    fn parse_if_stmt(&mut self) -> PResult<StmtKind> {
        let cond = self.parse_expr()?;

        let then_branch = Box::new(self.parse_stmt()?);

        self.eat(TokenKind::Dot);

        let else_branch = if self.eat_keyword("else") {
            let stmt = self.parse_stmt()?;
            Some(Box::new(stmt))
        } else {
            None
        };

        Ok(StmtKind::If { cond, then_branch, else_branch })
    }

    fn parse_until_stmt(&mut self) -> PResult<StmtKind> {
        let cond = self.parse_expr()?;

        let body = Box::new(self.parse_stmt()?);

        Ok(StmtKind::Until { cond, body })
    }

    fn parse_from_stmt(&mut self) -> PResult<StmtKind> {
        let init = self.parse_block()?;

        self.expect_keyword("until")?;
        let cond = self.parse_expr()?;

        self.expect_keyword("step")?;
        let step = self.parse_block()?;

        self.expect_keyword("do")?;
        let body = Box::new(self.parse_stmt()?);

        Ok(StmtKind::FromLoop { init, cond, step, body }    )
    }
    
    fn parse_undeclare_option(&mut self) -> PResult<UndeclareOption> {
        if self.eat_keyword("all") {
            Ok(UndeclareOption::All)
        } else {
            let ident = self.expect_ident()?;
            Ok(UndeclareOption::One(ident))
        }
    }
    
    fn parse_print_stmt(&mut self) -> PResult<StmtKind> {
        let value = self.parse_expr()?;
        
        if !self.eat_keyword("at") {
            return Ok(StmtKind::Print { value });
        }

        self.expect(TokenKind::OpenParen)?;
        let lo = self.prev_token.span;
        let args = self.parse_sequence_to_end(TokenKind::CloseParen, TokenKind::Comma, Self::parse_expr)?;

        let len = args.len();
        if let Ok([column, row]) = TryInto::<[_; 2]>::try_into(args) {
            Ok(StmtKind::Printat { value, column, row })
        } else {
            ParseErr::new(lo.to(self.prev_token.span), &format!("expected 2 arguments, found {len}")).emit();
            Ok(StmtKind::Error())
        }
    }
    
    fn parse_wait_stmt(&mut self) -> PResult<StmtKind> {
        let has_until = self.eat_keyword("until");
        let expr = self.parse_expr()?;

        if has_until {
            Ok(StmtKind::WaitUntil { cond: expr })
        } else {
            Ok(StmtKind::Wait { time: expr })
        }
    }
    
    fn parse_when_stmt(&mut self) -> PResult<StmtKind> {
        let cond = self.parse_expr()?;

        self.expect_keyword("then")?;

        let body = Box::new(self.parse_stmt()?);

        Ok(StmtKind::WhenTrigger { cond, body })
    }

    fn parse_log_stmt(&mut self) -> PResult<StmtKind> {
        let value = self.parse_expr()?;

        self.expect_keyword("to")?;

        let path = self.parse_expr()?;

        Ok(StmtKind::Log { value, path })
    }

    fn parse_declaration_stmt(&mut self) -> PResult<StmtKind> {
        let vis = if self.eat_keyword("local") {
            Some(Visibility::Local)
        } else if self.eat_keyword("global") {
            Some(Visibility::Global)
        } else {
            None
        };

        let decl = if self.eat_keyword("parameter") {
            self.parse_parameter_decl(vis)?
        } else if self.eat_keyword("function") {
            self.parse_function_decl(vis)?
        } else if self.eat_keyword("lock") {
            self.parse_lock_decl(vis)?
        } else {
            self.parse_variable_decl(vis)?
        };

        Ok(StmtKind::Declare(decl))
    }

    fn parse_parameter_decl(&mut self, vis: Option<Visibility>) -> PResult<Declaration> {
        let mut params = Vec::new();

        loop {
            if self.current.kind == TokenKind::Eof { break; }

            let name = self.expect_ident()?;

            let value = if self.eat_keyword("is") || self.eat_keyword("to") {
                Some(self.parse_expr()?)
            } else {
                None
            };

            params.push((name, value));

            if !self.eat(TokenKind::Comma) { break; }
        }

        Ok(Declaration::Prameter { vis, params })
    }

    fn parse_function_decl(&mut self, vis: Option<Visibility>) -> PResult<Declaration> {
        let name = self.expect_ident()?;

        let body = self.parse_block()?;

        Ok(Declaration::Function { vis, name, body })
    }

    fn parse_lock_decl(&mut self, vis: Option<Visibility>) -> PResult<Declaration> {
        let name = self.expect_ident()?;

        self.expect_keyword("to")?;

        let expr = self.parse_expr()?;

        Ok(Declaration::Lock { vis, name, expr })
    }

    fn parse_variable_decl(&mut self, vis: Option<Visibility>) -> PResult<Declaration> {
        let mut vars = Vec::new();

        loop {
            if self.current.kind == TokenKind::Eof { break; }

            let name = self.expect_ident()?;

            if !self.eat_keyword("is")
            && !self.eat_keyword("to") {
                return Err(self.unexpected_err())
            }

            let value = self.parse_expr()?;

            vars.push((name, value));

            if !self.eat(TokenKind::Comma) { break; }
        }

        Ok(Declaration::Variable { vis, vars })
    }

    fn parse_run_stmt(&mut self) -> PResult<StmtKind> {
        // let once = self.eat_keyword("once");

        todo!("`run` has very weird syntax and is not yet implemented.")
    }

    fn parse_compile_stmt(&mut self) -> PResult<StmtKind> {
        let file = self.parse_expr()?;

        let out = if self.eat_keyword("to") {
            Some(self.parse_expr()?)
        } else {
            None
        };

        Ok(StmtKind::Compile { file, out })
    }

    fn parse_list_stmt(&mut self) -> PResult<StmtKind> {
        let kind = self.eat_ident();

        if kind.is_some() && self.eat_keyword("in") {
            let var = self.expect_ident()?;

            return Ok(StmtKind::List { kind, var: Some(var) })
        }

        Ok(StmtKind::List { kind, var: None })
    }

    fn parse_for_stmt(&mut self) -> PResult<StmtKind> {
        let var = self.expect_ident()?;

        self.expect_keyword("in")?;

        let iter = self.parse_place_expr()?;

        let body = Box::new(self.parse_stmt()?);

        Ok(StmtKind::For { var, iter, body })
    }

    fn parse_expr_stmt(&mut self) -> PResult<StmtKind> {
        let expr = self.parse_stmt_expr()?;

        if self.eat_keyword("on") {
            Ok(StmtKind::OnOf { target: expr, value: true })
        } else if self.eat_keyword("off") {
            Ok(StmtKind::OnOf { target: expr, value: false })
        } else {
            Ok(StmtKind::Expr(expr))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use crate::source::{FileId, Span};

    use super::*;

    pub fn debug_stmt_xml(s: &Stmt, src: &str) {
        struct Emit;
        impl std::fmt::Write for Emit {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                print!("{s}");
                Ok(())
            }
        }

        crate::ast::debug_xml::format_stmt(&mut Emit, s, src)
            .unwrap();
    }

    #[test]
    fn test_name() {
        let src = r#"
    local trgtSteer is facing.
    local trgtThrott is 0.
    local shipBounds is ship:bounds.
    local lock trueAltRadadr to shipBounds:bottomaltradar.

    lock steering to trgtSteer.
    lock throttle to trgtThrott.

    function setup {
        set trgtSteer to lookDirUp(-velocity:orbit, -body:position).
        set trgtThrott to 0.

        stage.
        rcs on.
        sas off.
        gear on.

        wait until vAng(facing:forevector, trgtSteer:forevector) < 2.
        wait 3.
    }

    function setPe {

        set ship:control:fore to 1.
        wait 0.5.
        set trgtThrott to 1.
        wait 0.1.
        set ship:control:neutralize to true.

        until periapsis <= 3000 {
            set trgtThrott to clamp((periapsis - 3000) / 1000, 0.1, 1).
            set trgtSteer to lookDirUp(-velocity:orbit, -body:position).
        }

        set trgtThrott to 0.

        until eta:periapsis <= 2 { set trgtSteer to lookDirUp(-velocity:orbit, -body:position). }
    }

    function calcTVspd {
        return -trueAltRadadr/vxcl(-body:position, velocity:surface):mag.
    }

    function calcAnge {
        parameter vel, pos, tval.
        set tVspd to calcTVspd().
        set tvAcc to (tVspd - verticalSpeed) / 5.

        local vAcc is (body:mu / pos:sqrmagnitude) - (vxcl(pos, vel):sqrmagnitude / pos:mag) + tvAcc.
        return arcCos(clamp(vAcc / (availableThrust / ship:mass * tval), -1, 1)).
    }

    function descent {

        set ship:control:fore to 1.
        wait 0.5.
        set trgtThrott to 1.
        wait 0.1.
        set ship:control:neutralize to true.

        until vxcl(-body:position, velocity:surface):mag < 10 {
            local myPos is -body:position.

            set calculatedAngle to calcAnge(velocity:orbit, myPos, trgtThrott).

            print "Target Angle:    " + round(calculatedAngle) + "°         " at (0, 6).

            set trgtSteer to lookDirUp(vectorCircleScaling(myPos, -vxcl(myPos, velocity:surface), calculatedAngle), myPos).

            wait 0.
        }
    }

    function hover {

    }

    function land {
        until trueAltRadadr < 1 {
            local myPos is -body:position.

            set trgtThrott to verticalSpeed ^ 2 / (2 * (trueAltRadadr-1) * (availableThrust / ship:mass - body:mu / myPos:sqrmagnitude)).

            local steerTgt is myPos:normalized + vxcl(myPos, -velocity:surface) * 0.1.
            if vAng(steerTgt, myPos) > 5 {
                set trgtSteer to lookDirUp(myPos:normalized + vxcl(myPos, -velocity:surface):normalized * tan(5), facing:topvector).
            } else {
                set trgtSteer to lookDirUp(steerTgt, facing:topvector).
            }
        }
    }

    function abortSequence {
        parameter state.

        if state = 0 {

        } else if state = 1 {

        } else if state = 2 {

        }

        return.
    }

    function clamp {
        parameter value, minimum, maximum.
        return max(min(value, maximum), minimum).
    }

    function vectorCircleScaling {
        parameter v1, v2, angle.

        return v1:normalized * cos(angle) + v2:normalized * sin(angle).
    }

    setup().
    setPe().
    descent().
    hover().
    land().
        "#;

        let mut tokens: Vec<_> = crate::lexer::tokenize(src, FileId::UNKNOWN).collect();
        tokens.push(Token { span: Span::new(src.len() as u32, src.len() as u32, FileId::UNKNOWN), kind: TokenKind::Eof });

        let mut parser = crate::parser::Parser::new(src, tokens);

        while parser.tokens.len() > 1 {
            match parser.parse_stmt() {
                Ok(stmt) => {
                    debug_stmt_xml(&stmt, src);
                    println!();
                }
                Err(e) => {
                    e.emit();
                    parser.bump();
                }
            }
        }
    }

    #[test]
    fn test_prog() {
        let src = r#"
        
        set water + 2 to 0.
        if water == 10 {
            @lazyglobal off.

            print.


            i adwi daoj di0890 klyf89b ze
            WE ARE SKIPPED
        }
        
        "#;

        let mut tokens: Vec<_> = crate::lexer::tokenize(src, FileId::UNKNOWN).collect();
        tokens.push(Token { span: Span::new(src.len() as u32, src.len() as u32, FileId::UNKNOWN), kind: TokenKind::Eof });

        let mut parser = crate::parser::Parser::new(src, tokens);

        while parser.tokens.len() > 1 {
            match parser.parse_stmt() {
                Ok(stmt) => {
                    debug_stmt_xml(&stmt, src);
                    println!();
                }
                Err(e) => {
                    print!("`parse_stmt()` returned Err: ");
                    std::io::stdout().flush().unwrap();

                    e.emit();
                    parser.bump();
                }
            }
        }
    }
}
