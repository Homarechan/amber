// Code generation module

use crate::ast::*;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Inst {
    FuncStart(String),
    PushNumber(String),
    PushString(String),
    Load(String),
    Store(String),
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Gt,
    Eq,
    Ne,
    Call(String, usize),
    Ret,
    Label(String),
    Jz(String), // jump if zero/false
    Jmp(String),
    ArrayLiteral(usize),
}

pub struct Codegen {
    pub instrs: Vec<Inst>,
    locals: HashMap<String, usize>,
    label_counter: usize,
}

impl Codegen {
    pub fn new() -> Self {
        Codegen {
            instrs: Vec::new(),
            locals: HashMap::new(),
            label_counter: 0,
        }
    }

    fn new_label(&mut self, base: &str) -> String {
        let lbl = format!("{}_{}", base, self.label_counter);
        self.label_counter += 1;
        lbl
    }

    pub fn emit(&mut self, i: Inst) {
        self.instrs.push(i);
    }

    pub fn generate(&mut self, prog: &Program) {
        for f in &prog.functions {
            self.generate_function(f);
        }
    }

    fn generate_function(&mut self, func: &FunctionDef) {
        self.locals.clear();
        self.emit(Inst::FuncStart(func.name.clone()));
        // params: just mark as locals (no stack frame handling here)
        for (i, p) in func.params.iter().enumerate() {
            self.locals.insert(p.name.clone(), i);
        }
        self.generate_block(&func.body);
        // ensure function ends with ret
        self.emit(Inst::Ret);
    }

    fn generate_block(&mut self, block: &Block) {
        for stmt in &block.statements {
            self.generate_statement(stmt);
        }
    }

    fn generate_statement(&mut self, stmt: &Statement) {
        match stmt {
            Statement::VarDecl { ty: _, name, expr } => {
                self.generate_expression(expr);
                self.emit(Inst::Store(name.clone()));
            }
            Statement::Return(expr) => {
                self.generate_expression(expr);
                self.emit(Inst::Ret);
            }
            Statement::Expr(e) => {
                self.generate_expression(e);
                // expression result left on stack (no-op)
            }
            Statement::Assign { target, expr } => {
                // Support assignment targets that can be either an identifier or a dereference.
                match target {
                    AssignTarget::Ident(name) => {
                        // Simple local store
                        self.generate_expression(expr);
                        self.emit(Inst::Store(name.clone()));
                    }
                    AssignTarget::Deref(addr_expr) => {
                        // For deref assignments we evaluate the RHS (value) then the address expression.
                        // This simple stack-machine backend does not implement an indirect store instruction,
                        // so here we generate the value and the address as placeholders.
                        // A more complete backend would consume value and address and perform a store to memory.
                        self.generate_expression(expr); // push value
                        self.generate_expression(addr_expr); // push address (pointer)
                                                             // NOTE: indirect store not modeled in this simple codegen.
                    }
                }
            }
            Statement::If {
                cond,
                then_block,
                else_block,
            } => {
                self.generate_expression(cond);
                let else_lbl = self.new_label("else");
                let end_lbl = self.new_label("endif");
                self.emit(Inst::Jz(else_lbl.clone()));
                self.generate_block(then_block);
                self.emit(Inst::Jmp(end_lbl.clone()));
                self.emit(Inst::Label(else_lbl));
                if let Some(b) = else_block {
                    self.generate_block(b);
                }
                self.emit(Inst::Label(end_lbl));
            }
            Statement::For { var, expr, block } => {
                // Expect expr to be array; generate as: push array, get len, for-loop by index
                // For simplicity, generate: evaluate array, store it into a temp local named "__arr_<n>", then loop
                self.generate_expression(expr);
                let arr_name = format!("__arr_{}", self.label_counter);
                self.label_counter += 1;
                self.emit(Inst::Store(arr_name.clone()));
                // index local
                let idx_name = format!("__idx_{}", self.label_counter);
                self.label_counter += 1;
                // init idx = 0
                self.emit(Inst::PushNumber("0".into()));
                self.emit(Inst::Store(idx_name.clone()));
                let loop_lbl = self.new_label("for_loop");
                let end_lbl = self.new_label("for_end");
                self.emit(Inst::Label(loop_lbl.clone()));
                // load idx and arr length check - omitted actual length op; just assume non-empty and loop once per element not implemented
                // For now, just generate block once with a local var binding using arr[0]
                // load arr[0] simulation: load arr then push index 0 then (no real op)
                self.emit(Inst::Load(arr_name.clone()));
                // bind var to arr (placeholder semantics)
                self.locals.insert(var.clone(), self.locals.len());
                self.emit(Inst::Store(var.clone()));
                self.generate_block(block);
                self.emit(Inst::Jmp(end_lbl.clone()));
                self.emit(Inst::Label(end_lbl));
            }
            Statement::Free(e) => {
                self.generate_expression(e);
                // no-op in this simple runtime
            }
        }
    }

    fn generate_expression(&mut self, expr: &Expression) {
        match expr {
            Expression::Number(n) => self.emit(Inst::PushNumber(n.clone())),
            Expression::StringLiteral(s) => self.emit(Inst::PushString(s.clone())),
            Expression::Ident(name) => self.emit(Inst::Load(name.clone())),
            Expression::ArrayLiteral(elems) => {
                for e in elems {
                    self.generate_expression(e);
                }
                self.emit(Inst::ArrayLiteral(elems.len()));
            }
            Expression::BinaryOp { op, lhs, rhs } => {
                self.generate_expression(lhs);
                self.generate_expression(rhs);
                match op {
                    BinOp::Add => self.emit(Inst::Add),
                    BinOp::Sub => self.emit(Inst::Sub),
                    BinOp::Mul => self.emit(Inst::Mul),
                    BinOp::Div => self.emit(Inst::Div),
                    BinOp::Lt => self.emit(Inst::Lt),
                    BinOp::Gt => self.emit(Inst::Gt),
                    BinOp::Eq => self.emit(Inst::Eq),
                    BinOp::Ne => self.emit(Inst::Ne),
                    other => {
                        let _ = other;
                        self.emit(Inst::Add);
                    }
                }
            }
            Expression::UnaryOp { op, expr } => {
                self.generate_expression(expr);
                match op {
                    UnOp::Plus => {}
                    UnOp::Minus => self.emit(Inst::Sub),
                    _ => {}
                }
            }
            Expression::Call { func, args } => {
                for a in args {
                    self.generate_expression(a);
                }
                self.emit(Inst::Call(func.clone(), args.len()));
            }
            Expression::Pointer(e) => {
                self.generate_expression(e);
                // pointer ops not modeled
            }
            Expression::AddressOf(e) => {
                self.generate_expression(e);
            }
        }
    }

    pub fn into_strings(self) -> Vec<String> {
        let mut out = Vec::new();
        for i in self.instrs {
            let s = match i {
                Inst::FuncStart(n) => format!("func {}", n),
                Inst::PushNumber(n) => format!("push {}", n),
                Inst::PushString(s) => format!("push_str \"{}\"", s),
                Inst::Load(n) => format!("load {}", n),
                Inst::Store(n) => format!("store {}", n),
                Inst::Add => "add".into(),
                Inst::Sub => "sub".into(),
                Inst::Mul => "mul".into(),
                Inst::Div => "div".into(),
                Inst::Lt => "lt".into(),
                Inst::Gt => "gt".into(),
                Inst::Eq => "eq".into(),
                Inst::Ne => "ne".into(),
                Inst::Call(f, n) => format!("call {} {}", f, n),
                Inst::Ret => "ret".into(),
                Inst::Label(l) => format!("{}:", l),
                Inst::Jz(l) => format!("jz {}", l),
                Inst::Jmp(l) => format!("jmp {}", l),
                Inst::ArrayLiteral(n) => format!("array {}", n),
            };
            out.push(s);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser::Parser;

    fn gen(src: &str) -> Vec<String> {
        let tokens = lexer::lex(src).unwrap();
        let mut p = Parser::new(tokens);
        let prog = p.parse_program().unwrap();
        let mut cg = Codegen::new();
        cg.generate(&prog);
        cg.into_strings()
    }

    #[test]
    fn codegen_simple_return() {
        let src = r#"
		func main() -> i64 {
			return 42;
		}
		"#;
        let out = gen(src);
        assert!(out.contains(&"push 42".into()));
        assert!(out.contains(&"ret".into()));
    }

    #[test]
    fn codegen_var_and_expr() {
        let src = r#"
		func main() -> i64 {
			i64 x = 1 + 2 * 3;
			return x;
		}
		"#;
        let out = gen(src);
        // expect pushes and mul/add and store
        assert!(out.iter().any(|s| s.starts_with("push ")));
        assert!(out.iter().any(|s| s == "mul" || s == "add"));
        assert!(out.iter().any(|s| s.starts_with("store ")));
    }
}
