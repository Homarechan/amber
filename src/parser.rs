// Parser module

use crate::ast::*;
use crate::lexer::Token;
use crate::log;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;

    fn lex_and_parse(src: &str) -> Result<Program, ParseError> {
        let tokens = lexer::lex(src).unwrap();
        log::debug("[tokens]");
        for (i, t) in tokens.iter().enumerate() {
            log::debug(&format!("  {}: {:?}", i, t));
        }
        let mut parser = Parser::new(tokens);
        parser.parse_program()
    }

    #[test]
    fn parse_simple_function() {
        let src = r#"
        func main() -> i64 {
            return 42;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        assert_eq!(prog.functions.len(), 1);
        assert_eq!(prog.functions[0].name, "main");
    }

    #[test]
    fn parse_var_decl_and_expr() {
        let src = r#"
        func main() -> i64 {
            i64 x = 1 + 2 * 3;
            return x;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        let stmts = &prog.functions[0].body.statements;
        assert!(matches!(stmts[0], Statement::VarDecl { .. }));
        assert!(matches!(stmts[1], Statement::Return(_)));
    }

    #[test]
    fn parse_if_for_array_call() {
        let src = r#"
        func main() -> i64 {
            i64[] xs = [1,2,3];
            for x in xs {
                if x < 2 {
                    println(x);
                } else {
                    println(x+10);
                }
            }
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        let stmts = &prog.functions[0].body.statements;
        assert!(matches!(stmts[0], Statement::VarDecl { .. }));
        assert!(matches!(stmts[1], Statement::For { .. }));
    }

    #[test]
    fn parse_empty_and_trailing_comma_array() {
        let src = r#"
        func main() -> i64 {
            i64[] a = [];
            i64[] b = [1,];
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        let stmts = &prog.functions[0].body.statements;
        assert!(matches!(stmts[0], Statement::VarDecl { .. }));
        assert!(matches!(stmts[1], Statement::VarDecl { .. }));
    }

    #[test]
    fn parse_empty_and_trailing_comma_call() {
        let src = r#"
        func main() -> i64 {
            println();
            foo(1,);
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        let stmts = &prog.functions[0].body.statements;
        assert!(matches!(stmts[0], Statement::Expr(_)));
        assert!(matches!(stmts[1], Statement::Expr(_)));
    }

    #[test]
    fn parse_unary_pointer_and_address() {
        let src = r#"
        func main() -> i64 {
            i64* p = *x;
            i64 q = &x;
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        let stmts = &prog.functions[0].body.statements;
        assert!(matches!(stmts[0], Statement::VarDecl { .. }));
        assert!(matches!(stmts[1], Statement::VarDecl { .. }));
    }

    #[test]
    fn parse_array_arg_and_precedence_smoke() {
        let src = r#"
        func main() -> i64 {
            foo([1,2,3], 4);
            i64 x = 1 + 2 * 3;
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        let stmts = &prog.functions[0].body.statements;
        assert!(matches!(stmts[0], Statement::Expr(_)));
        assert!(matches!(stmts[1], Statement::VarDecl { .. }));
    }
}

#[derive(Debug)]
pub struct ParseError(pub String);

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> Token {
        self.tokens.get(self.pos).cloned().unwrap_or(Token::Eof)
    }

    fn next(&mut self) -> Token {
        let tok = self.peek();
        log::debug(&format!("[next] pos={}, tok={:?}", self.pos, tok));
        self.pos += 1;
        tok
    }

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut functions = Vec::new();
        while !matches!(self.peek(), Token::Eof) {
            functions.push(self.parse_function()?);
        }
        Ok(Program { functions })
    }

    pub fn parse_function(&mut self) -> Result<FunctionDef, ParseError> {
        // func FunctionName(Type Param, ...) -> ReturnType { Block }
        match self.next() {
            Token::Reserved(ref s) if s == "func" => {}
            _ => return Err(ParseError("Expected 'func'".into())),
        }
        let name = match self.next() {
            Token::Ident(s) => s.clone(),
            _ => return Err(ParseError("Expected function name".into())),
        };
        // Parse parameter list
        if self.next() != Token::LParen {
            return Err(ParseError("Expected '(' after function name".into()));
        }
        let mut params = Vec::new();
        while self.peek() != Token::RParen {
            let ty = self.parse_type()?;
            let pname = match self.next() {
                Token::Ident(s) => s,
                _ => return Err(ParseError("Expected parameter name".into())),
            };
            params.push(Param { ty, name: pname });
            if self.peek() == Token::Comma {
                self.next(); // consume comma
            } else {
                break;
            }
        }
        if self.next() != Token::RParen {
            return Err(ParseError("Expected ')' after parameter list".into()));
        }
        // Parse return type
        let return_type = if self.peek() == Token::Minus {
            self.next();
            if self.next() != Token::Gt {
                return Err(ParseError("Expected '->' for return type".into()));
            }
            self.parse_type()?
        } else {
            Type::Ident("void".into())
        };
        // Parse function body
        let body = self.parse_block()?;
        Ok(FunctionDef {
            name,
            params,
            return_type,
            body,
        })
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        // i64, i64[], *i64 など
        let base = match self.next() {
            Token::Ident(s) => Type::Ident(s),
            _ => return Err(ParseError("Expected type name".into())),
        };
        let mut ty = base;
        loop {
            match self.peek() {
                Token::LBracket => {
                    self.next();
                    if self.next() != Token::RBracket {
                        return Err(ParseError("Expected ']' for array type".into()));
                    }
                    ty = Type::Array(Box::new(ty));
                }
                Token::Star => {
                    self.next();
                    ty = Type::Pointer(Box::new(ty));
                }
                _ => break,
            }
        }
        Ok(ty)
    }

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        if self.next() != Token::LBrace {
            return Err(ParseError("Expected '{' to start block".into()));
        }
        let mut statements = Vec::new();
        while self.peek() != Token::RBrace {
            statements.push(self.parse_statement()?);
        }
        self.next(); // consume '}'
        Ok(Block { statements })
    }

    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        match self.peek() {
            Token::Reserved(ref s) if s == "return" => {
                self.next();
                let expr = self.parse_expression()?;
                if self.next() != Token::Semicolon {
                    return Err(ParseError("Expected ';' after return".into()));
                }
                Ok(Statement::Return(expr))
            }
            Token::Ident(_) => {
                // 代入文: Ident = Expr;
                let save_pos = self.pos;
                if let Token::Ident(name) = self.next() {
                    if self.peek() == Token::Assign {
                        self.next();
                        let expr = self.parse_expression()?;
                        if self.next() != Token::Semicolon {
                            return Err(ParseError("Expected ';' after assignment".into()));
                        }
                        return Ok(Statement::Assign { name, expr });
                    } else {
                        self.pos = save_pos;
                    }
                } else {
                    self.pos = save_pos;
                }
                // 変数宣言: Type Ident = Expr;
                let ty = self.parse_type()?;
                if let Token::Ident(_) = self.peek() {
                    let name = match self.next() {
                        Token::Ident(s) => s,
                        _ => return Err(ParseError("Expected variable name".into())),
                    };
                    if self.peek() == Token::Assign {
                        self.next();
                        let expr = self.parse_expression()?;
                        if self.next() != Token::Semicolon {
                            return Err(ParseError(
                                "Expected ';' after variable declaration".into(),
                            ));
                        }
                        return Ok(Statement::VarDecl { ty, name, expr });
                    } else {
                        self.pos = save_pos;
                    }
                } else {
                    self.pos = save_pos;
                }
                let expr = self.parse_expression()?;
                if self.next() != Token::Semicolon {
                    return Err(ParseError("Expected ';' after expression statement".into()));
                }
                Ok(Statement::Expr(expr))
            }
            Token::Reserved(ref s) if s == "if" => {
                self.next();
                let cond = self.parse_expression()?;
                let then_block = self.parse_block()?;
                let else_block = if self.peek() == Token::Reserved("else".into()) {
                    self.next();
                    Some(self.parse_block()?)
                } else {
                    None
                };
                Ok(Statement::If {
                    cond,
                    then_block,
                    else_block,
                })
            }
            Token::Reserved(ref s) if s == "for" => {
                self.next();
                let var = match self.next() {
                    Token::Ident(s) => s,
                    _ => return Err(ParseError("Expected loop variable name".into())),
                };
                if self.next() != Token::Reserved("in".into()) {
                    return Err(ParseError("Expected 'in' in for statement".into()));
                }
                let expr = self.parse_expression()?;
                let block = self.parse_block()?;
                Ok(Statement::For { var, expr, block })
            }
            Token::Reserved(ref s) if s == "free" => {
                self.next();
                let expr = self.parse_expression()?;
                if self.next() != Token::Semicolon {
                    return Err(ParseError("Expected ';' after free".into()));
                }
                Ok(Statement::Free(expr))
            }
            _ => {
                let expr = self.parse_expression()?;
                if self.next() != Token::Semicolon {
                    return Err(ParseError("Expected ';' after expression statement".into()));
                }
                Ok(Statement::Expr(expr))
            }
        }
    }

    fn parse_expression(&mut self) -> Result<Expression, ParseError> {
        match self.parse_binary_expr(0) {
            Ok(expr) => Ok(expr),
            Err(ParseError(msg)) if msg == "No primary expression" => {
                log::debug(&format!(
                    "[parse_expression] No primary expression at pos={}, peek={:?}",
                    self.pos,
                    self.peek()
                ));
                Err(ParseError("No primary expression".into()))
            }
            Err(ParseError(msg)) if msg == "Expected expression" => {
                log::debug(&format!(
                    "[parse_expression] Expected expression at pos={}, peek={:?}",
                    self.pos,
                    self.peek()
                ));
                Err(ParseError("Expected expression".into()))
            }
            Err(e) => Err(e),
        }
    }

    // 演算子の優先順位テーブル（簡易）
    fn get_precedence(tok: &Token) -> usize {
        match tok {
            Token::Plus | Token::Minus => 10,
            Token::Star | Token::Slash => 20,
            Token::Lt | Token::Gt | Token::Le | Token::Ge | Token::Eq | Token::Ne => 5,
            Token::And | Token::Or => 3,
            // Token::Comma は演算子ではない
            _ => 0,
        }
    }

    fn parse_primary(&mut self, is_first: bool) -> Result<Expression, ParseError> {
        match self.peek() {
            Token::Number(_) => {
                if let Token::Number(n) = self.next() {
                    Ok(Expression::Number(n))
                } else {
                    unreachable!()
                }
            }
            Token::StringLiteral(_) => {
                if let Token::StringLiteral(s) = self.next() {
                    Ok(Expression::StringLiteral(s))
                } else {
                    unreachable!()
                }
            }
            Token::Ident(_) => {
                if let Token::Ident(name) = self.next() {
                    if self.peek() == Token::LParen {
                        self.next(); // consume '('
                        let mut args = Vec::new();
                        while self.peek() != Token::RParen {
                            // Allow for empty argument list or trailing comma
                            if self.peek() == Token::Comma {
                                self.next();
                                continue;
                            }
                            args.push(self.parse_expression()?);
                            if self.peek() == Token::Comma {
                                self.next();
                            } else {
                                break;
                            }
                        }
                        if self.next() != Token::RParen {
                            return Err(ParseError("Expected ')' in function call".into()));
                        }
                        Ok(Expression::Call { func: name, args })
                    } else {
                        Ok(Expression::Ident(name))
                    }
                } else {
                    unreachable!()
                }
            }
            Token::LBracket => {
                self.next(); // consume '['
                let mut elems = Vec::new();
                let mut idx = 0;
                loop {
                    log::debug(&format!(
                        "[array literal] idx={}, peek={:?}, pos={}",
                        idx,
                        self.peek(),
                        self.pos
                    ));
                    if self.peek() == Token::RBracket {
                        break;
                    }
                    match self.parse_expression() {
                        Ok(expr) => {
                            log::debug(&format!("[array parsed element] {:?}", expr));
                            elems.push(expr)
                        }
                        Err(ParseError(msg)) if msg == "No primary expression" => {
                            log::debug(&format!("[array] No primary expression at idx={}", idx));
                            if self.peek() != Token::RBracket {
                                return Err(ParseError("Expected ']' in array literal".into()));
                            }
                            break;
                        }
                        Err(e) => return Err(e),
                    }
                    if self.peek() == Token::Comma {
                        self.next();
                    } else {
                        break;
                    }
                    idx += 1;
                }
                log::debug(&format!(
                    "[array end] peek={:?}, pos={}",
                    self.peek(),
                    self.pos
                ));
                if self.peek() != Token::RBracket {
                    return Err(ParseError("Expected ']' in array literal".into()));
                }
                self.next(); // ここでのみ ']' を消費
                Ok(Expression::ArrayLiteral(elems))
            }
            Token::Star => {
                self.next();
                let expr = self.parse_primary(false)?;
                Ok(Expression::Pointer(Box::new(expr)))
            }
            Token::Amp => {
                self.next();
                let expr = self.parse_primary(false)?;
                Ok(Expression::AddressOf(Box::new(expr)))
            }
            Token::LParen => {
                self.next();
                let expr = self.parse_expression()?;
                if self.next() != Token::RParen {
                    return Err(ParseError("Expected ')'".into()));
                }
                Ok(expr)
            }
            Token::RBracket => Err(ParseError("No primary expression".into())),
            Token::RBrace | Token::Semicolon | Token::Eof => {
                Err(ParseError("No primary expression".into()))
            }
            Token::Reserved(_) => {
                if is_first {
                    Err(ParseError("Expected expression".into()))
                } else {
                    Err(ParseError("No primary expression".into()))
                }
            }
            other => Err(ParseError(format!(
                "Unsupported primary expression: {:?}",
                other
            ))),
        }
    }

    fn parse_binary_expr(&mut self, min_prec: usize) -> Result<Expression, ParseError> {
        let mut lhs = self.parse_primary(true)?;
        loop {
            match self.peek() {
                Token::Comma
                | Token::RBrace
                | Token::RBracket
                | Token::RParen
                | Token::LBrace
                | Token::Semicolon
                | Token::Eof => break,
                Token::Reserved(_) => break,
                _ => {}
            }
            let prec = Self::get_precedence(&self.peek());
            if prec < min_prec {
                break;
            }
            let op_token = self.next();
            // 右辺は式の先頭ではない
            let rhs = match self.parse_primary(false) {
                Ok(expr) => {
                    // さらに右結合演算子があれば再帰
                    let rhs = self.parse_binary_expr(prec + 1);
                    match rhs {
                        Ok(expr2) => expr2,
                        Err(_) => expr,
                    }
                }
                Err(ParseError(msg)) if msg == "No primary expression" => {
                    break;
                }
                Err(e) => return Err(e),
            };

            log::debug(&format!(
                "Parsed binary operation: {:?} {:?} {:?}",
                lhs, op_token, rhs
            ));

            let op = match op_token {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                Token::Star => BinOp::Mul,
                Token::Slash => BinOp::Div,
                Token::Lt => BinOp::Lt,
                Token::Gt => BinOp::Gt,
                Token::Le => BinOp::Le,
                Token::Ge => BinOp::Ge,
                Token::Eq => BinOp::Eq,
                Token::Ne => BinOp::Ne,
                Token::And => BinOp::And,
                Token::Or => BinOp::Or,
                other => return Err(ParseError(format!("Unknown binary operator: {:?}", other))),
            };
            lhs = Expression::BinaryOp {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }
}
