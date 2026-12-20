use std::fmt::{self, Write};

use super::*;

pub fn wrap_within<T: Write>(out: &mut T, tag: &str, f: impl FnOnce(&mut T) -> fmt::Result) -> fmt::Result {
    let name = tag.split_once(' ')
        .map_or(tag, |(n, _)| n);

    write!(out, "<{tag}>")?;
    f(out)?;
    write!(out, "</{name}>")
}

pub fn esc(s: &str) -> String {
    let mut new = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => new.push_str("&lt;"),
            '>' => new.push_str("&gt;"),
            '"' => new.push_str("&quot;"),
            '&' => new.push_str("&amp;"),
            '\'' => new.push_str("&apos;"),
            _ => new.push(c),
        }
    }
    new
}

pub fn format_expr(out: &mut impl Write, e: &Expr, src: &str) -> fmt::Result {
    match &e.kind {
        ExprKind::Literal(literal) => {
            let kind_str = match literal {
                Literal::Boolean(_) => "bool",
                Literal::Number(_) => "num",
                Literal::String(_) => "str",
            };
            let text = esc(&src[e.span.lo as usize..e.span.hi as usize]);
            write!(out, "<{kind_str} value=\"{text}\" />")
        }
        ExprKind::Identifier(ident) => {
            let text = &src[ident.span.lo as usize..ident.span.hi as usize];
            write!(out, "<ident name=\"{text}\" />")
        }
        ExprKind::Parens(expr) => {
            wrap_within(out, "parens", |out| format_expr(out, expr, src))
        }
        ExprKind::Unary { op, expr } => {
            let op_str = match op {
                UnaryOp::Defined => "DEFINED",
                UnaryOp::Positive => "+",
                UnaryOp::Negate => "-",
                UnaryOp::Not => "NOT",
            };
            wrap_within(out, &format!("unary op=\"{op_str}\""), |out| format_expr(out, expr, src))
        }
        ExprKind::Binary { op, left, right, .. } => {
            let op_str = match op {
                BinaryOp::Or => "OR",
                BinaryOp::And => "AND",
                BinaryOp::Lt => "&lt;",
                BinaryOp::Gt => "&gt;",
                BinaryOp::Eq => "=",
                BinaryOp::Le => "&lt;=",
                BinaryOp::Ge => "&gt;=",
                BinaryOp::Ne => "&gt;&lt;",
                BinaryOp::Add => "+",
                BinaryOp::Sub => "-",
                BinaryOp::Mul => "*",
                BinaryOp::Div => "/",
                BinaryOp::Pow => "^",
            };
            wrap_within(out, &format!("binary op=\"{op_str}\""), |out| {
                wrap_within(out, "left", |out| format_expr(out, left, src))?;
                wrap_within(out, "right", |out| format_expr(out, right, src))
            })
        }
        ExprKind::Ternary { cond, then_branch, else_branch } => {
            wrap_within(out, "ternary", |out| {
                wrap_within(out, "then", |out| format_expr(out, then_branch, src))?;
                wrap_within(out, "cond", |out| format_expr(out, cond, src))?;
                wrap_within(out, "else", |out| format_expr(out, else_branch, src))
            })
        }
        ExprKind::AnonymousFn { block } => {
            wrap_within(out, "anonfn", |out| format_block(out, block, src))
        }
        ExprKind::MemberAccess { base, member } => {
            let mem_str = &src[member.span.lo as usize..member.span.hi as usize];

            wrap_within(out, "member", |out| {
                wrap_within(out, "object", |out| format_expr(out, base, src))?;
                write!(out, "<field name=\"{mem_str}\" />")
            })
        }
        ExprKind::Call { callee, args } => {
            wrap_within(out, "call", |out| {
                wrap_within(out, "callee", |out| format_expr(out, callee, src))?;
                wrap_within(out, "args", |out| {
                    for arg in args {
                        format_expr(out, arg, src)?;
                    }
                    Ok(())
                })
            })
        }
        ExprKind::CreateDelegate { function } => {
            wrap_within(out, "create-delegate", |out| format_expr(out, function, src))
        }
        ExprKind::Index { base, index } => {
            wrap_within(out, "index", |out| {
                wrap_within(out, "object", |out| format_expr(out, base, src))?;
                wrap_within(out, "idx", |out| format_expr(out, index, src))
            })
        }
        ExprKind::Error() => write!(out, "<err src=\"{}\" />", esc(&src[e.span.lo as usize..e.span.hi as usize])),
    }
}

pub fn format_block(out: &mut impl Write, block: &Block, src: &str) -> fmt::Result {
    wrap_within(out, "block", |out| {
        for stmt in &block.stmts {
            format_stmt(out, stmt, src)?;
        }
        Ok(())
    })
}

pub fn format_stmt(out: &mut impl Write, s: &Stmt, src: &str) -> fmt::Result {
    match &s.kind {
        StmtKind::Empty => write!(out, "<empty />"),
        StmtKind::Block(block) => format_block(out, block, src),
        StmtKind::Expr(expr) => {
            wrap_within(out, "expr-stmt", |out| format_expr(out, expr, src))
        }
        StmtKind::OnOf { target, value } => {
            wrap_within(out, "on-off", |out| {
                wrap_within(out, "place", |out| format_expr(out, target, src))?;
                write!(out, "<state value=\"{}\" />", if *value { "true" } else { "false" })
            })
        }
        StmtKind::Set { assignments } => {
            wrap_within(out, "set", |out| {
                for a in assignments {
                    wrap_within(out, "assign", |out| {
                        wrap_within(out, "place", |out| format_expr(out, &a.target, src))?;
                        wrap_within(out, "value", |out| format_expr(out, &a.value, src))
                    })?;
                }
                Ok(())
            })
        }
        StmtKind::If { cond, then_branch, else_branch } => {
            wrap_within(out, "if", |out| {
                wrap_within(out, "cond", |out| format_expr(out, cond, src))?;
                wrap_within(out, "then", |out| format_stmt(out, then_branch, src))?;
                if let Some(else_branch) = else_branch {
                    wrap_within(out, "else", |out| format_stmt(out, else_branch, src))?;
                }
                Ok(())
            })
        }
        StmtKind::Until { cond, body } => {
            wrap_within(out, "until", |out| {
                wrap_within(out, "cond", |out| format_expr(out, cond, src))?;
                wrap_within(out, "body", |out| format_stmt(out, body, src))
            })
        }
        StmtKind::FromLoop { init, cond, step, body } => {
            wrap_within(out, "from", |out| {
                wrap_within(out, "init", |out| format_block(out, init, src))?;
                wrap_within(out, "cond", |out| format_expr(out, cond, src))?;
                wrap_within(out, "step", |out| format_block(out, step, src))?;
                wrap_within(out, "body", |out| format_stmt(out, body, src))
            })
        }
        StmtKind::For { var, iter, body } => {
            let var_str = &src[var.span.lo as usize..var.span.hi as usize];

            wrap_within(out, "for", |out| {
                write!(out, "<var name=\"{var_str}\"/>")?;
                wrap_within(out, "iter", |out| format_expr(out, iter, src))?;
                wrap_within(out, "body", |out| format_stmt(out, body, src))
            })
        }
        StmtKind::Declare(decl) => format_decl(out, decl, src),
        StmtKind::Wait { time } => {
            wrap_within(out, "wait-time", |out| format_expr(out, time, src))
        }
        StmtKind::WaitUntil { cond } => {
            wrap_within(out, "wait-until", |out| format_expr(out, cond, src))
        }
        StmtKind::Break => write!(out, "<break />"),
        StmtKind::Preserve => write!(out, "<preserve />"),
        StmtKind::Return { value: None } => write!(out, "<return />"),
        StmtKind::Return { value: Some(value) } => {
            wrap_within(out, "return", |out| format_expr(out, value, src))
        }
        StmtKind::Unlock { target: UndeclareOption::All } => write!(out, "<unlock-all />"),
        StmtKind::Unlock { target: UndeclareOption::One(ident) } => write!(out, "<unlock name=\"{}\" />", &src[ident.span.lo as usize..ident.span.hi as usize]),
        StmtKind::Unset { target: UndeclareOption::All } => write!(out, "<unset-all />"),
        StmtKind::Unset { target: UndeclareOption::One(ident) } => write!(out, "<unset name=\"{}\" />", &src[ident.span.lo as usize..ident.span.hi as usize]),
        StmtKind::WhenTrigger { cond, body } => {
            wrap_within(out, "when-trigger", |out| {
                wrap_within(out, "cond", |out| format_expr(out, cond, src))?;
                wrap_within(out, "body", |out| format_stmt(out, body, src))
            })
        }
        StmtKind::OnTrigger { expr, body } => {
            wrap_within(out, "on-trigger", |out| {
                wrap_within(out, "expr", |out| format_expr(out, expr, src))?;
                wrap_within(out, "body", |out| format_stmt(out, body, src))
            })
        }
        StmtKind::Toggle { target } => {
            wrap_within(out, "toggle", |out| format_expr(out, target, src))
        }
        StmtKind::Compile { file, out: out_file } => {
            wrap_within(out, "compile", |out| {
                wrap_within(out, "file", |out| format_expr(out, file, src))?;
                if let Some(out_file) = out_file {
                    wrap_within(out, "out", |out| format_expr(out, out_file, src))?;
                }
                Ok(())
            })
        }
        StmtKind::List { kind, var } => {
            wrap_within(out, "create-list", |out| {
                if let Some(kind) = kind {
                    write!(out, "<kind name=\"{}\" />", &src[kind.span.lo as usize..kind.span.hi as usize])?;
                }
                if let Some(var) = var {
                    write!(out, "<var name=\"{}\" />", &src[var.span.lo as usize..var.span.hi as usize])?;
                }
                Ok(())
            })
        }
        StmtKind::Print { value } => {
            wrap_within(out, "print", |out| format_expr(out, value, src))
        }
        StmtKind::Printat { value, column, row } => {
            wrap_within(out, "print-at", |out| {
                wrap_within(out, "value", |out| format_expr(out, value, src))?;
                wrap_within(out, "col", |out| format_expr(out, column, src))?;
                wrap_within(out, "row", |out| format_expr(out, row, src))
            })
        }
        StmtKind::Stage => write!(out, "<stage />"),
        StmtKind::Clearscreen => write!(out, "<clearscreen />"),
        StmtKind::Add { node } => {
            wrap_within(out, "add-node", |out| format_expr(out, node, src))
        }
        StmtKind::Remove { node } => {
            wrap_within(out, "remove-node", |out| format_expr(out, node, src))
        }
        StmtKind::Log { value, path } => {
            wrap_within(out, "log", |out| {
                wrap_within(out, "value", |out| format_expr(out, value, src))?;
                wrap_within(out, "out", |out| format_expr(out, path, src))
            })
        }
        StmtKind::Switch { volume } => {
            wrap_within(out, "switch", |out| format_expr(out, volume, src))
        }
        StmtKind::Edit { path } => {
            wrap_within(out, "edit", |out| format_expr(out, path, src))
        }
        StmtKind::Reboot => write!(out, "<reboot />"),
        StmtKind::Shutdown => write!(out, "<shutdown />"),
        StmtKind::Error() => write!(out, "<err src=\"{}\" />", esc(&src[s.span.lo as usize..s.span.hi as usize])),
    }
}

pub fn format_decl(out: &mut impl Write, decl: &Declaration, src: &str) -> fmt::Result {
    match decl {
        Declaration::Variable { vis, vars } => {
            let tag_str = if let Some(vis) = vis {
                &format!("declare-vars vis=\"{}\"", if *vis == Visibility::Global { "global" } else { "local" })
            } else {
                "declare-vars"
            };

            wrap_within(out, tag_str, |out| {
                for var in vars {
                    wrap_within(out, "assign", |out| {
                        write!(out, "<var name=\"{}\" />", &src[var.0.span.lo as usize..var.0.span.hi as usize])?;
                        wrap_within(out, "value", |out| format_expr(out, &var.1, src))
                    })?;
                }
                Ok(())
            })
        }
        Declaration::Prameter { vis, params } => {
            let tag_str = if let Some(vis) = vis {
                &format!("declare-params vis=\"{}\"", if *vis == Visibility::Global { "global" } else { "local" })
            } else {
                "declare-params"
            };

            wrap_within(out, tag_str, |out| {
                for param in params {
                    if let Some(value) = &param.1 {
                        wrap_within(out, "assign", |out| {
                            write!(out, "<var name=\"{}\" />", &src[param.0.span.lo as usize..param.0.span.hi as usize])?;
                            wrap_within(out, "value", |out| format_expr(out, value, src))
                        })?;
                    } else {
                        write!(out, "<var name=\"{}\" />", &src[param.0.span.lo as usize..param.0.span.hi as usize])?;
                    }
                }
                Ok(())
            })
        }
        Declaration::Function { vis, name, body } => {
            let name_str = &src[name.span.lo as usize..name.span.hi as usize];

            let tag_str = if let Some(vis) = vis {
                format!("declare-func name=\"{name_str}\" vis=\"{}\"", if *vis == Visibility::Global { "global" } else { "local" })
            } else {
                format!("declare-func name=\"{name_str}\"")
            };

            wrap_within(out, &tag_str, |out| format_block(out, body, src))
        }
        Declaration::Lock { vis, name, expr } => {
            let tag_str = if let Some(vis) = vis {
                &format!("declare-lock vis=\"{}\"", if *vis == Visibility::Global { "global" } else { "local" })
            } else {
                "declare-lock"
            };

            wrap_within(out, tag_str, |out| {
                write!(out, "<var name=\"{}\" />", &src[name.span.lo as usize..name.span.hi as usize])?;
                wrap_within(out, "value", |out| format_expr(out, expr, src))
            })
        }
    }
}
