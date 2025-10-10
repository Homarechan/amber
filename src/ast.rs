// Abstract Syntax Tree (AST) module

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub functions: Vec<FunctionDef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDef {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Type,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub ty: Type,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Ident(String),
    Array(Box<Type>),
    Pointer(Box<Type>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub statements: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssignTarget {
    Ident(String),
    Deref(Box<Expression>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    VarDecl {
        ty: Type,
        name: String,
        expr: Expression,
    },
    // Assignment now supports assigning to an identifier or to a dereferenced pointer (e.g. `*p = x;`)
    Assign {
        target: AssignTarget,
        expr: Expression,
    },
    Return(Expression),
    If {
        cond: Expression,
        then_block: Block,
        else_block: Option<Block>,
    },
    For {
        var: String,
        expr: Expression,
        block: Block,
    },
    Expr(Expression),
    Free(Expression),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Number(String),
    StringLiteral(String),
    Ident(String),
    ArrayLiteral(Vec<Expression>),
    BinaryOp {
        op: BinOp,
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    UnaryOp {
        op: UnOp,
        expr: Box<Expression>,
    },
    Call {
        func: String,
        args: Vec<Expression>,
    },
    Pointer(Box<Expression>),
    AddressOf(Box<Expression>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnOp {
    Plus,
    Minus,
    Not,
    Inc,
    Dec,
}
