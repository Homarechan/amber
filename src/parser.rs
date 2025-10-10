/*
Parser module for Amber

Supports optional top-level `import` directives with resolution and cycle detection.
*/

use crate::ast::*;
use crate::lexer::Token;
use crate::log;
use std::collections::HashSet;
use std::path::Path;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    // base directory used to resolve relative imports (optional)
    base_dir: Option<String>,
    // additional search paths to consider when resolving import names
    search_paths: Vec<String>,
    // import stack used for cycle detection (stores canonical paths)
    import_stack: Vec<String>,
    // already imported canonical paths to avoid duplicate parsing
    imported_done: HashSet<String>,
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

    // Tests that rely on stdlib files present in the repository.
    #[test]
    fn parse_import_by_path_resolves_and_parses() {
        let src = r#"
        import "stdlib/vec_i64.amb";
        func main() -> i64 {
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        // Ensure main is present
        assert!(prog.functions.iter().any(|f| f.name == "main"));
        // The imported stdlib file defines vec_i64_new; ensure it was parsed and included.
        assert!(prog.functions.iter().any(|f| f.name == "vec_i64_new"));
    }

    #[test]
    fn parse_import_by_name_resolves_to_stdlib() {
        let src = r#"
        import "vec_i64";
        func main() -> i64 {
            return 0;
        }
        "#;
        let prog = lex_and_parse(src).unwrap();
        assert!(prog.functions.iter().any(|f| f.name == "main"));
        // Import by name should find amber/stdlib/vec_i64.amb and include its functions.
        assert!(prog.functions.iter().any(|f| f.name == "vec_i64_new"));
    }
}

#[derive(Debug)]
pub struct ParseError(pub String);

impl Parser {
    /// Backwards-compatible constructor that uses default search paths and no base dir.
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            pos: 0,
            base_dir: None,
            // default search paths: current directory and 'stdlib' subdir
            search_paths: vec![".".into(), "stdlib".into()],
            import_stack: Vec::new(),
            imported_done: HashSet::new(),
        }
    }

    /// Constructor that allows configuring a base directory and extra search paths.
    /// `base_dir` is used to resolve relative imports (when import path contains a '/'
    /// or when a path is explicitly relative like "./foo.amb").
    pub fn with_search_paths(
        tokens: Vec<Token>,
        base_dir: Option<String>,
        search_paths: Vec<String>,
    ) -> Self {
        Parser {
            tokens,
            pos: 0,
            base_dir,
            search_paths,
            import_stack: Vec::new(),
            imported_done: HashSet::new(),
        }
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
            // Support optional top-level imports; when encountered, resolve and parse files and
            // merge their function definitions into the returned Program.
            if let Token::Reserved(ref s) = self.peek() {
                if s == "import" {
                    let imported = self.parse_import()?;
                    functions.extend(imported);
                    continue;
                }
            }
            functions.push(self.parse_function()?);
        }
        Ok(Program { functions })
    }

    /// Parse an import directive and return the FunctionDefs defined by the imported file(s).
    fn parse_import(&mut self) -> Result<Vec<FunctionDef>, ParseError> {
        // consume 'import'
        match self.next() {
            Token::Reserved(ref s) if s == "import" => {}
            _ => return Err(ParseError("Expected 'import'".into())),
        }
        // expect a string literal (or identifier as fallback)
        let name = match self.next() {
            Token::StringLiteral(s) => s,
            Token::Ident(s) => s,
            _ => return Err(ParseError("Expected import path string".into())),
        };
        // optional semicolon
        if self.peek() == Token::Semicolon {
            self.next();
        }

        // Build candidate search list. We respect configured search_paths first,
        // then fallback to common locations (amber/, amber/stdlib/).
        let mut candidates: Vec<String> = Vec::new();

        if name.contains('/') || name.contains('\\') || name.starts_with('.') {
            if let Some(bd) = &self.base_dir {
                candidates.push(format!("{}/{}", bd.trim_end_matches('/'), name));
            }
            candidates.push(name.clone());
            candidates.push(format!("amber/{}", name));
        } else {
            // Try configured search paths first
            for sp in &self.search_paths {
                candidates.push(format!("{}/{}.amb", sp.trim_end_matches('/'), name));
                candidates.push(format!("{}/{}", sp.trim_end_matches('/'), name));
            }
            // Common fallbacks
            candidates.push(format!("amber/{}.amb", name));
            candidates.push(format!("amber/{}", name));
            candidates.push(format!("amber/stdlib/{}.amb", name));
            candidates.push(format!("amber/stdlib/{}", name));
            candidates.push(format!("{}.amb", name));
            candidates.push(name.clone());
        }

        // Collect files to load (allow directories containing .amb files)
        let mut files_to_load: Vec<String> = Vec::new();
        for cand in candidates {
            if let Ok(md) = std::fs::metadata(&cand) {
                if md.is_file() {
                    files_to_load.push(cand);
                    break;
                } else if md.is_dir() {
                    if let Ok(entries) = std::fs::read_dir(&cand) {
                        let mut ambs: Vec<String> = entries
                            .filter_map(|e| e.ok())
                            .filter_map(|e| {
                                let p = e.path();
                                if p.is_file() {
                                    if let Some(ext) = p.extension() {
                                        if ext == "amb" {
                                            return p.to_str().map(|s| s.to_string());
                                        }
                                    }
                                }
                                None
                            })
                            .collect();
                        ambs.sort();
                        files_to_load.extend(ambs);
                        break;
                    }
                }
            }
        }

        if files_to_load.is_empty() {
            return Err(ParseError(format!("Could not resolve import '{}'", name)));
        }

        // Parse each file and collect functions, with cycle detection and deduplication.
        let mut imported_functions: Vec<FunctionDef> = Vec::new();
        for fpath in files_to_load {
            // canonicalize to detect cycles and duplicates robustly
            let canon_path = match std::fs::canonicalize(&fpath) {
                Ok(p) => p,
                Err(_) => std::path::PathBuf::from(&fpath),
            };
            let canon_str = canon_path.to_string_lossy().into_owned();

            // If this path is already on the import stack, we have a cycle.
            if self.import_stack.contains(&canon_str) {
                return Err(ParseError(format!(
                    "Import cycle detected when importing '{}'",
                    canon_str
                )));
            }
            // If we've already fully imported this path previously, skip it.
            if self.imported_done.contains(&canon_str) {
                continue;
            }

            // Mark as in-progress on the stack so nested imports can detect cycles.
            self.import_stack.push(canon_str.clone());

            // Read and lex the file
            let content = std::fs::read_to_string(&fpath).map_err(|e| {
                ParseError(format!("Failed to read import file '{}': {}", fpath, e))
            })?;
            let toks = crate::lexer::lex(&content).map_err(|e| ParseError(e))?;

            // Determine parent dir of the imported file to use as base_dir for its imports
            let parent_dir = canon_path
                .parent()
                .and_then(|p| p.to_str())
                .map(|s| s.to_string());

            // Construct a nested parser that inherits search paths and current import state.
            let mut nested = Parser {
                tokens: toks,
                pos: 0,
                base_dir: parent_dir,
                search_paths: self.search_paths.clone(),
                import_stack: self.import_stack.clone(),
                imported_done: self.imported_done.clone(),
            };

            // Parse the nested program (this may recursively import other files)
            let prog = nested.parse_program()?;
            imported_functions.extend(prog.functions);

            // Pop the stack entry and record that we've completed importing this file.
            self.import_stack.pop();
            self.imported_done.insert(canon_str);
        }

        Ok(imported_functions)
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
        // i64, i64[], *i64 etc.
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
            Token::Ident(_) | Token::Star => {
                // Support assignment to identifiers and to dereferenced pointers:
                //  - Ident = Expr;
                //  - *(...) = Expr;
                let save_pos = self.pos;

                // Try identifier assignment first (e.g., `x = expr;`)
                if let Token::Ident(name) = self.next() {
                    if self.peek() == Token::Assign {
                        self.next();
                        let expr = self.parse_expression()?;
                        if self.next() != Token::Semicolon {
                            return Err(ParseError("Expected ';' after assignment".into()));
                        }
                        return Ok(Statement::Assign {
                            target: crate::ast::AssignTarget::Ident(name),
                            expr,
                        });
                    } else {
                        // not an assignment, rewind
                        self.pos = save_pos;
                    }
                } else {
                    // if next() wasn't an Ident, rewind to try other forms
                    self.pos = save_pos;
                }

                // Try deref assignment (e.g., `*(p + 2) = expr;`)
                if self.peek() == Token::Star {
                    let save2 = self.pos;
                    // parse_primary will consume the '*' and the inner primary to produce Expression::Pointer(...)
                    match self.parse_primary(true) {
                        Ok(lhs_expr) => {
                            if self.peek() == Token::Assign {
                                self.next();
                                let expr = self.parse_expression()?;
                                if self.next() != Token::Semicolon {
                                    return Err(ParseError("Expected ';' after assignment".into()));
                                }
                                return Ok(Statement::Assign {
                                    target: crate::ast::AssignTarget::Deref(Box::new(lhs_expr)),
                                    expr,
                                });
                            } else {
                                // not an assignment; rewind
                                self.pos = save2;
                            }
                        }
                        Err(_) => {
                            self.pos = save2;
                        }
                    }
                }

                // Fall back to previous logic: variable declaration or expression statement.
                // Variable declaration: Type Ident = Expr;
                let ty = match self.parse_type() {
                    Ok(t) => t,
                    Err(_) => {
                        // Not a type starting here; rewind and try expression statement.
                        self.pos = save_pos;
                        let expr = self.parse_expression()?;
                        if self.next() != Token::Semicolon {
                            return Err(ParseError(
                                "Expected ';' after expression statement".into(),
                            ));
                        }
                        return Ok(Statement::Expr(expr));
                    }
                };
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
                        // Not a declaration; rewind to saved position and parse as expr stmt.
                        self.pos = save_pos;
                        let expr = self.parse_expression()?;
                        if self.next() != Token::Semicolon {
                            return Err(ParseError(
                                "Expected ';' after expression statement".into(),
                            ));
                        }
                        return Ok(Statement::Expr(expr));
                    }
                } else {
                    // Not a declaration; rewind and parse expression
                    self.pos = save_pos;
                    let expr = self.parse_expression()?;
                    if self.next() != Token::Semicolon {
                        return Err(ParseError("Expected ';' after expression statement".into()));
                    }
                    Ok(Statement::Expr(expr))
                }
            }
            Token::Reserved(ref s) if s == "if" => {
                self.next();
                let cond = self.parse_expression()?;
                let then_block = self.parse_block()?;
                let else_block = if let Token::Reserved(ref t) = self.peek() {
                    if t == "else" {
                        self.next();
                        Some(self.parse_block()?)
                    } else {
                        None
                    }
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
                // expect 'in'
                if let Token::Reserved(ref r) = self.next() {
                    if r != "in" {
                        return Err(ParseError("Expected 'in' in for statement".into()));
                    }
                } else {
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

    // precedence table (simple)
    fn get_precedence(tok: &Token) -> usize {
        match tok {
            Token::Plus | Token::Minus => 10,
            Token::Star | Token::Slash => 20,
            Token::Lt | Token::Gt | Token::Le | Token::Ge | Token::Eq | Token::Ne => 5,
            Token::And | Token::Or => 3,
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
                self.next(); // consume ']'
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
            Token::Reserved(ref s) => {
                // Allow certain reserved words to be used as function names (syscall, alloc, free)
                // so calls like `syscall(...)`, `alloc(...)`, `free(...)` parse as function calls.
                if s == "syscall" || s == "alloc" || s == "free" {
                    // consume the reserved token and treat it as a function name
                    let name = match self.next() {
                        Token::Reserved(n) => n,
                        _ => s.clone(),
                    };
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
                        // Reserved used without call; fall back to original behavior
                        if is_first {
                            Err(ParseError("Expected expression".into()))
                        } else {
                            Err(ParseError("No primary expression".into()))
                        }
                    }
                } else {
                    if is_first {
                        Err(ParseError("Expected expression".into()))
                    } else {
                        Err(ParseError("No primary expression".into()))
                    }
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
            // rhs is not a primary start
            let rhs = match self.parse_primary(false) {
                Ok(expr) => {
                    // if there's a higher precedence operator to the right, parse it
                    let rhs_res = self.parse_binary_expr(prec + 1);
                    match rhs_res {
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
