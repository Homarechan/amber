// Semantic analysis module

use crate::ast::*;
use crate::error::SemanticError;
use std::collections::HashMap;

pub struct SemanticAnalyzer {
    // simple stack of symbol tables per block
    scopes: Vec<HashMap<String, Type>>,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        SemanticAnalyzer { scopes: vec![] }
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
        for func in &prog.functions {
            self.push_scope();
            // declare params
            for p in &func.params {
                self.declare(p.name.clone(), p.ty.clone())?;
            }
            self.analyze_block(&func.body)?;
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
                self.analyze_expression(expr)?;
                self.declare(name.clone(), ty.clone())
            }
            Statement::Return(expr) => self.analyze_expression(expr),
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
                self.analyze_expression(expr)?;
                self.push_scope();
                // loop var in new scope
                self.declare(var.clone(), Type::Ident("i64".into()))?;
                self.analyze_block(block)?;
                self.pop_scope();
                Ok(())
            }
            Statement::Expr(e) | Statement::Free(e) => self.analyze_expression(e),
        }
    }

    fn analyze_expression(&mut self, expr: &Expression) -> Result<(), SemanticError> {
        match expr {
            Expression::Number(_) | Expression::StringLiteral(_) => Ok(()),
            Expression::Ident(name) => {
                if self.lookup(name).is_none() {
                    return Err(SemanticError(format!("Undefined variable {}", name)));
                }
                Ok(())
            }
            Expression::ArrayLiteral(elems) => {
                for e in elems {
                    self.analyze_expression(e)?;
                }
                Ok(())
            }
            Expression::BinaryOp { lhs, rhs, .. } => {
                self.analyze_expression(lhs)?;
                self.analyze_expression(rhs)
            }
            Expression::UnaryOp { expr, .. } => self.analyze_expression(expr),
            Expression::Call { func: _, args } => {
                for a in args {
                    self.analyze_expression(a)?;
                }
                Ok(())
            }
            Expression::Pointer(e) | Expression::AddressOf(e) => self.analyze_expression(e),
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
}
