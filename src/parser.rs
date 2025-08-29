// Parser module

use crate::ast::*;
use crate::lexer::Token;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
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
                // 変数宣言: Type Ident = Expr;
                let ty = self.parse_type()?;
                let name = match self.next() {
                    Token::Ident(s) => s,
                    _ => return Err(ParseError("Expected variable name".into())),
                };
                if self.next() != Token::Assign {
                    return Err(ParseError("Expected '=' in variable declaration".into()));
                }
                let expr = self.parse_expression()?;
                if self.next() != Token::Semicolon {
                    return Err(ParseError("Expected ';' after variable declaration".into()));
                }
                Ok(Statement::VarDecl { ty, name, expr })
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
                // 式文
                let expr = self.parse_expression()?;
                if self.next() != Token::Semicolon {
                    return Err(ParseError("Expected ';' after expression statement".into()));
                }
                Ok(Statement::Expr(expr))
            }
        }
    }

    fn parse_expression(&mut self) -> Result<Expression, ParseError> {
        // 仮実装: 数値リテラルのみ
        match self.next() {
            Token::Number(n) => Ok(Expression::Number(n)),
            _ => Err(ParseError("Unsupported expression".into())),
        }
    }
}
