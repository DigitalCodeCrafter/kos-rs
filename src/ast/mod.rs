use crate::source::Span;

pub mod debug_xml;

#[derive(Debug)]
pub struct Program {
    pub directives: Vec<Directive>,
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug)]
pub struct Ident {
    pub name: (),
    pub span: Span,
}

#[derive(Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span
}

#[derive(Debug)]
pub enum StmtKind {
    Empty,

    Block(Box<Block>),

    Expr(Box<Expr>),

    OnOf {
        target: Box<Expr>,
        value: bool,
    },

    Set {
        assignments: Vec<Assignment>,
    },

    If {
        cond: Box<Expr>,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },

    Until {
        cond: Box<Expr>,
        body: Box<Stmt>,
    },

    FromLoop {
        init: Box<Block>,
        cond: Box<Expr>,
        step: Box<Block>,
        body: Box<Stmt>,
    },

    For {
        var: Ident,
        iter: Box<Expr>,
        body: Box<Stmt>
    },

    Declare(Declaration),

    Wait {
        time: Box<Expr>,
    },

    WaitUntil {
        cond: Box<Expr>,
    },

    Break,

    Preserve,

    Return {
        value: Option<Box<Expr>>,
    },

    Unlock {
        target: UndeclareOption
    },

    Unset {
        target: UndeclareOption
    },

    WhenTrigger {
        cond: Box<Expr>,
        body: Box<Stmt>,
    },

    OnTrigger {
        expr: Box<Expr>,
        body: Box<Stmt>,
    },

    Toggle {
        target: Box<Expr>,
    },

    // Run {
    //     once: bool,
    //     file: Box<Expr>,
    //     args: Vec<Box<Expr>>,
    // },

    Compile {
        file: Box<Expr>,
        out: Option<Box<Expr>>,
    },

    List {
        kind: Option<Ident>,
        var: Option<Ident>,
    },

    Print {
        value: Box<Expr>,
    },

    Printat {
        value: Box<Expr>,
        column: Box<Expr>,
        row: Box<Expr>,
    },

    Stage,

    Clearscreen,

    Add {
        node: Box<Expr>,
    },

    Remove {
        node: Box<Expr>,
    },

    Log {
        value: Box<Expr>,
        path: Box<Expr>,
    },

    Switch {
        volume: Box<Expr>,
    },

    Edit {
        path: Box<Expr>,
    },

    Reboot,

    Shutdown,

    Error()
}
impl StmtKind {
    pub fn requires_eoi(&self) -> bool {
        !matches!(self,
            | StmtKind::Empty
            | StmtKind::Error(..)
            | StmtKind::Block(..)
            | StmtKind::If { .. }
            | StmtKind::Until { .. }
            | StmtKind::FromLoop { .. }
            | StmtKind::OnTrigger { .. }
            | StmtKind::WhenTrigger { .. }
            | StmtKind::Declare(Declaration::Function { .. })
            | StmtKind::For { .. }
        )
    }
}

#[derive(Debug)]
pub enum Directive {
    LazyGlobal(bool),
    ClobberBuiltins(bool),
}

#[derive(Debug)]
pub struct Assignment {
    pub target: Box<Expr>,
    pub value: Box<Expr>,
    pub span: Span,
}

#[derive(Debug)]
pub enum Declaration {
    Variable {
        vis: Option<Visibility>,
        vars: Vec<(Ident, Box<Expr>)>,
    },

    Prameter {
        vis: Option<Visibility>,
        params: Vec<(Ident, Option<Box<Expr>>)>,
    },

    Function {
        vis: Option<Visibility>,
        name: Ident,
        body: Box<Block>,
    },

    Lock {
        vis: Option<Visibility>,
        name: Ident,
        expr: Box<Expr>,
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Global,
    Local,
}

#[derive(Debug)]
pub enum UndeclareOption {
    All,
    One(Ident),
}

// ----- Expressions ---------

#[derive(Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug)]
pub enum ExprKind {
    Literal(Literal),

    Identifier(Ident),

    Parens(Box<Expr>),

    Unary {
        op: UnaryOp,
        expr: Box<Expr>
    },

    Binary {
        op: BinaryOp,
        op_span: Span,
        left: Box<Expr>,
        right: Box<Expr>,
    },

    Ternary {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,  
    },

    AnonymousFn {
        block: Box<Block>,
    },

    MemberAccess {
        base: Box<Expr>,
        member: Ident,
    },

    Call {
        callee: Box<Expr>,
        args: Vec<Box<Expr>>,
    },

    CreateDelegate {
        function: Box<Expr>,
    },

    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },

    Error(),
}

impl ExprKind {
    pub fn is_syntactic_place(&self) -> bool {
        matches!(self,
            | ExprKind::Identifier(_)
            | ExprKind::MemberAccess { .. }
            | ExprKind::Index { .. }
        )
    }
    
    pub fn is_syntactic_stmt(&self) -> bool {
        matches!(self,
            | ExprKind::Identifier(_)
            | ExprKind::Parens(_)
            | ExprKind::Literal(_)
            | ExprKind::MemberAccess { .. }
            | ExprKind::Index { .. }
            | ExprKind::Call { .. }
            | ExprKind::CreateDelegate { .. }
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub enum UnaryOp {
    /// `defined` (variable declaration test)
    Defined,
    /// `+` (positive prefix)
    Positive,
    /// `-` (negation)
    Negate,
    /// `not` (logical not)
    Not,
}

#[derive(Debug, Clone, Copy)]
pub enum BinaryOp {
    /// `or` (logical or)
    Or,
    /// `and` (logical and)
    And,

    /// `<` (less than)
    Lt,
    /// `>` (greater than)
    Gt,
    /// `=` (equal to)
    Eq,
    /// `<=` (less than or equal to)
    Le,
    /// `>=` (greater than or equal to)
    Ge,
    /// `<>` (not equal to)
    Ne,

    /// `+` (addition)
    Add,
    /// `-` (subtraction)
    Sub,
    /// `*` (multiplication)
    Mul,
    /// `/` (division)
    Div,
    /// `^` (exponentiation)
    Pow,
}

#[derive(Debug)]
pub enum Literal {
    Number(()),
    String(()),
    Boolean(()),
}
