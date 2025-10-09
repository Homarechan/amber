// Semantic analysis module
//
// This file contains the semantic analyzer for the Amber language.
// Primary responsibilities:
//  - maintain symbol tables (scopes)
//  - keep function signatures
//  - type-check expressions and statements
//  - validate return statements against the enclosing function's declared return type
//
// Note: This file is a revised version that adds explicit return-type checking
// for `return` statements. Previously, return expressions were analyzed for
// correctness but not checked against the function's declared return type.
//
// The analyzer currently reports errors via `SemanticError` defined in `crate::error`.

use crate::ast::*;
use crate::error::SemanticError;
use std::collections::HashMap;

pub struct SemanticAnalyzer {
    // simple stack of symbol tables per block
    scopes: Vec<HashMap<String, Type>>,
    // function signatures: name -> (param types, return type)
    functions: HashMap<String, (Vec<Type>, Type)>,
    // current function return type while analyzing body
    current_return: Option<Type>,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        SemanticAnalyzer {
            scopes: vec![],
            functions: HashMap::new(),
            current_return: None,
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: String, ty: Type) -> Result<(), SemanticError> {
        if let Some(scope) = self.scopes.last_mut() {
            if scope.contains_key(&name) {
                return Err(SemanticError(format!("Duplicate variable {}", name)));
            }
            scope.insert(name, ty);
            Ok(())
        } else {
            Err(SemanticError("No scope to declare variable".into()))
        }
    }

    fn lookup(&self, name: &str) -> Option<Type> {
        for scope in self.scopes.iter().rev() {
            if let Some(t) = scope.get(name) {
                return Some(t.clone());
            }
        }
        None
    }

    pub fn analyze(&mut self, prog: &Program) -> Result<(), SemanticError> {
        // Register built-in/extern functions first (print: i64 -> void)
        self.functions.insert(
            "print".to_string(),
            (vec![Type::Ident("i64".into())], Type::Ident("void".into())),
        );
        // Register user-defined functions
        for func in &prog.functions {
            if self.functions.contains_key(&func.name) {
                return Err(SemanticError(format!("Duplicate function {}", func.name)));
            }
            let param_tys = func.params.iter().map(|p| p.ty.clone()).collect();
            self.functions
                .insert(func.name.clone(), (param_tys, func.return_type.clone()));
        }

        // Analyze each function body with params declared
        for func in &prog.functions {
            self.push_scope();
            // declare params
            for p in &func.params {
                self.declare(p.name.clone(), p.ty.clone())?;
            }
            self.current_return = Some(func.return_type.clone());
            self.analyze_block(&func.body)?;
            self.current_return = None;
            self.pop_scope();
        }
        Ok(())
    }

    fn analyze_block(&mut self, block: &Block) -> Result<(), SemanticError> {
        self.push_scope();
        for stmt in &block.statements {
            self.analyze_statement(stmt)?;
        }
        self.pop_scope();
        Ok(())
    }

    fn analyze_statement(&mut self, stmt: &Statement) -> Result<(), SemanticError> {
        match stmt {
            Statement::VarDecl { ty, name, expr } => {
                let expr_ty = self.expr_type(expr)?;
                // allow empty array literal when declared type is array
                if let Expression::ArrayLiteral(elems) = expr {
                    if elems.is_empty() {
                        // accept as-is, declared type must be array
                        match ty {
                            Type::Array(_) => return self.declare(name.clone(), ty.clone()),
                            _ => {
                                return Err(SemanticError(
                                    "Type mismatch: declared non-array, got empty array".into(),
                                ))
                            }
                        }
                    }
                }
                if expr_ty != *ty {
                    return Err(SemanticError(format!(
                        "Type mismatch for {}: declared {:?}, found {:?}",
                        name, ty, expr_ty
                    )));
                }
                self.declare(name.clone(), ty.clone())
            }
            Statement::Assign { name, expr } => {
                let ty = self
                    .lookup(name)
                    .ok_or_else(|| SemanticError(format!("Undefined variable {}", name)))?;
                let expr_ty: Type = self.expr_type(expr)?;
                if expr_ty != ty {
                    return Err(SemanticError(format!(
                        "Type mismatch for {}: declared {:?}, found {:?}",
                        name, ty, expr_ty
                    )));
                }
                Ok(())
            }
            Statement::Return(expr) => {
                // Analyze the return expression and ensure it matches current function return type
                let expr_ty = self.expr_type(expr)?;
                match &self.current_return {
                    Some(ret_ty) => {
                        // If the function declares `void`, returning an expression is an error.
                        if let Type::Ident(id) = ret_ty {
                            if id == "void" {
                                return Err(SemanticError(
                                    "Return with a value in a void function".into(),
                                ));
                            }
                        }
                        if &expr_ty != ret_ty {
                            return Err(SemanticError(format!(
                                "Return type mismatch: expected {:?}, found {:?}",
                                ret_ty, expr_ty
                            )));
                        }
                        Ok(())
                    }
                    None => Err(SemanticError("Return statement outside of function".into())),
                }
            }
            Statement::If {
                cond,
                then_block,
                else_block,
            } => {
                self.analyze_expression(cond)?;
                self.analyze_block(then_block)?;
                if let Some(b) = else_block {
                    self.analyze_block(b)?;
                }
                Ok(())
            }
            Statement::For { var, expr, block } => {
                let expr_ty = self.expr_type(expr)?;
                // expr must be array -> loop var is element type
                if let Type::Array(elem_ty) = expr_ty {
                    self.push_scope();
                    self.declare(var.clone(), (*elem_ty).clone())?;
                    self.analyze_block(block)?;
                    self.pop_scope();
                    Ok(())
                } else {
                    Err(SemanticError("For-loop expression must be an array".into()))
                }
            }
            Statement::Expr(e) | Statement::Free(e) => self.analyze_expression(e),
        }
    }

    fn analyze_expression(&mut self, expr: &Expression) -> Result<(), SemanticError> {
        // leverage expr_type for full checks
        self.expr_type(expr).map(|_| ())
    }

    fn expr_type(&mut self, expr: &Expression) -> Result<Type, SemanticError> {
        match expr {
            Expression::Number(_) => Ok(Type::Ident("i64".into())),
            Expression::StringLiteral(_) => Ok(Type::Ident("string".into())),
            Expression::Ident(name) => {
                if let Some(t) = self.lookup(name) {
                    Ok(t)
                } else {
                    Err(SemanticError(format!("Undefined variable {}", name)))
                }
            }
            Expression::ArrayLiteral(elems) => {
                if elems.is_empty() {
                    return Err(SemanticError(
                        "Cannot infer type of empty array literal".into(),
                    ));
                }
                let first_ty = self.expr_type(&elems[0])?;
                for e in elems.iter().skip(1) {
                    let t = self.expr_type(e)?;
                    if t != first_ty {
                        return Err(SemanticError(
                            "Array literal elements have mismatched types".into(),
                        ));
                    }
                }
                Ok(Type::Array(Box::new(first_ty)))
            }
            Expression::BinaryOp { op, lhs, rhs } => {
                let lty = self.expr_type(lhs)?;
                let rty = self.expr_type(rhs)?;
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        if lty == Type::Ident("i64".into()) && rty == Type::Ident("i64".into()) {
                            Ok(Type::Ident("i64".into()))
                        } else {
                            Err(SemanticError("Arithmetic operands must be i64".into()))
                        }
                    }
                    BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge | BinOp::Eq | BinOp::Ne => {
                        if lty == Type::Ident("i64".into()) && rty == Type::Ident("i64".into()) {
                            Ok(Type::Ident("bool".into()))
                        } else {
                            Err(SemanticError("Comparison operands must be i64".into()))
                        }
                    }
                    BinOp::And | BinOp::Or => {
                        if lty == Type::Ident("bool".into()) && rty == Type::Ident("bool".into()) {
                            Ok(Type::Ident("bool".into()))
                        } else {
                            Err(SemanticError("Logical operands must be bool".into()))
                        }
                    }
                }
            }
            Expression::UnaryOp { op, expr } => {
                let et = self.expr_type(expr)?;
                match op {
                    UnOp::Plus | UnOp::Minus => {
                        if et == Type::Ident("i64".into()) {
                            Ok(Type::Ident("i64".into()))
                        } else {
                            Err(SemanticError("Unary +/- requires i64".into()))
                        }
                    }
                    UnOp::Not => {
                        if et == Type::Ident("bool".into()) {
                            Ok(Type::Ident("bool".into()))
                        } else {
                            Err(SemanticError("! requires bool".into()))
                        }
                    }
                    _ => Err(SemanticError("Unsupported unary operator".into())),
                }
            }
            Expression::Call { func, args } => {
                if let Some((param_tys, ret_ty)) = self.functions.get(func) {
                    let param_tys_cloned: Vec<Type> = param_tys.clone();
                    let ret_ty_cloned = ret_ty.clone();
                    if param_tys_cloned.len() != args.len() {
                        return Err(SemanticError(format!(
                            "Function {} expects {} args, got {}",
                            func,
                            param_tys_cloned.len(),
                            args.len()
                        )));
                    }
                    for (i, a) in args.iter().enumerate() {
                        let at = self.expr_type(a)?;
                        if at != param_tys_cloned[i] {
                            return Err(SemanticError(format!(
                                "Function {} arg {} type mismatch: expected {:?}, found {:?}",
                                func, i, param_tys_cloned[i], at
                            )));
                        }
                    }
                    Ok(ret_ty_cloned)
                } else {
                    Err(SemanticError(format!("Undefined function {}", func)))
                }
            }
            Expression::Pointer(e) => {
                let et = self.expr_type(e)?;
                // dereference: require pointer and return inner
                if let Type::Pointer(inner) = et {
                    Ok(*inner)
                } else {
                    Err(SemanticError("Dereference requires pointer type".into()))
                }
            }
            Expression::AddressOf(e) => {
                let et = self.expr_type(e)?;
                Ok(Type::Pointer(Box::new(et)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser::Parser;

    fn lex_parse_analyze(src: &str) -> Result<(), SemanticError> {
        let tokens = lexer::lex(src).unwrap();
        let mut p = Parser::new(tokens);
        let prog = p.parse_program().unwrap();
        let mut s = SemanticAnalyzer::new();
        s.analyze(&prog)
    }

    #[test]
    fn semantic_ok_simple() {
        let src = r#"
         func main() -> i64 {
             i64 x = 1;
             return x;
         }
         "#;
        assert!(lex_parse_analyze(src).is_ok());
    }

    #[test]
    fn semantic_error_undefined() {
        let src = r#"
         func main() -> i64 {
             i64 x = y;
             return 0;
         }
         "#;
        assert!(lex_parse_analyze(src).is_err());
    }

    #[test]
    fn semantic_error_return_mismatch() {
        let src = r#"
         func main() -> i64 {
             string s = "hello";
             return s;
         }
         "#;
        // returning `string` from function declared as `i64` should be an error
        assert!(lex_parse_analyze(src).is_err());
    }

    #[test]
    fn semantic_error_return_in_void() {
        let src = r#"
         func main() -> void {
             i64 x = 1;
             return x;
         }
         "#;
        // returning a value from a `void` function should be an error
        assert!(lex_parse_analyze(src).is_err());
    }

    #[test]
    fn semantic_ok_return_bool() {
        let src = r#"
         func is_negative(i64 x) -> bool {
             return x < 0;
         }
         "#;
        assert!(lex_parse_analyze(src).is_ok());
    }
}
