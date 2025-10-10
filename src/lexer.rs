// Lexer module

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Token {
    Ident(String),
    Number(String),
    StringLiteral(String),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semicolon,
    Comma,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Pipe,
    Bang,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
    And,
    Or,
    Inc,
    Dec,
    Reserved(String),
    Eof,
}

pub fn lex(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    let reserved = [
        "import", "func", "return", "for", "while", "if", "else", "case", "match", "async",
        "await", "in",
    ];

    while let Some(&ch) = chars.peek() {
        // Skip whitespace
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        // Comments: support both line '//' and block '/* ... */'
        if ch == '/' {
            chars.next();
            if let Some(&next) = chars.peek() {
                if next == '/' {
                    // consume second '/'
                    chars.next();
                    while let Some(&c) = chars.peek() {
                        if c == '\n' {
                            break;
                        }
                        chars.next();
                    }
                    continue;
                } else if next == '*' {
                    // consume '*' and skip until closing '*/'
                    chars.next(); // consume '*'
                    loop {
                        match chars.next() {
                            Some('*') => {
                                if let Some(&'/') = chars.peek() {
                                    chars.next(); // consume '/'
                                    break;
                                } else {
                                    // continue scanning inside comment
                                    continue;
                                }
                            }
                            Some(_) => continue,
                            None => {
                                // EOF reached before comment closed; treat as end of input
                                break;
                            }
                        }
                    }
                    continue;
                } else {
                    tokens.push(Token::Slash);
                    continue;
                }
            } else {
                tokens.push(Token::Slash);
                continue;
            }
        }
        match ch {
            '(' => {
                tokens.push(Token::LParen);
                chars.next();
            }
            ')' => {
                tokens.push(Token::RParen);
                chars.next();
            }
            '{' => {
                tokens.push(Token::LBrace);
                chars.next();
            }
            '}' => {
                tokens.push(Token::RBrace);
                chars.next();
            }
            '[' => {
                tokens.push(Token::LBracket);
                chars.next();
            }
            ']' => {
                tokens.push(Token::RBracket);
                chars.next();
            }
            ';' => {
                tokens.push(Token::Semicolon);
                chars.next();
            }
            ',' => {
                tokens.push(Token::Comma);
                chars.next();
            }
            '=' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Eq);
                } else {
                    tokens.push(Token::Assign);
                }
            }
            '!' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Ne);
                } else {
                    tokens.push(Token::Bang);
                }
            }
            '<' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Le);
                } else {
                    tokens.push(Token::Lt);
                }
            }
            '>' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Ge);
                } else {
                    tokens.push(Token::Gt);
                }
            }
            '+' => {
                chars.next();
                if let Some(&'+') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Inc);
                } else {
                    tokens.push(Token::Plus);
                }
            }
            '-' => {
                chars.next();
                if let Some(&'-') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Dec);
                } else {
                    tokens.push(Token::Minus);
                }
            }
            '*' => {
                tokens.push(Token::Star);
                chars.next();
            }
            '%' => {
                tokens.push(Token::Percent);
                chars.next();
            }
            '&' => {
                chars.next();
                if let Some(&'&') = chars.peek() {
                    chars.next();
                    tokens.push(Token::And);
                } else {
                    tokens.push(Token::Amp);
                }
            }
            '|' => {
                chars.next();
                if let Some(&'|') = chars.peek() {
                    chars.next();
                    tokens.push(Token::Or);
                } else {
                    tokens.push(Token::Pipe);
                }
            }
            '"' => {
                chars.next(); // consume "
                let mut s = String::new();
                while let Some(&c2) = chars.peek() {
                    chars.next();
                    if c2 == '"' {
                        break;
                    }
                    s.push(c2);
                }
                tokens.push(Token::StringLiteral(s));
            }
            c if c.is_ascii_digit() => {
                let mut n = String::new();
                while let Some(&d) = chars.peek() {
                    if d.is_ascii_digit() {
                        n.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Number(n));
            }
            c if is_ident_start(c) => {
                let mut id = String::new();
                while let Some(&d) = chars.peek() {
                    if is_ident_continue(d) {
                        id.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if reserved.contains(&id.as_str()) {
                    tokens.push(Token::Reserved(id));
                } else {
                    tokens.push(Token::Ident(id));
                }
            }
            other => return Err(format!("Unexpected character: {}", other)),
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lex_simple() {
        let src = "print(\"Hello\", 123);";
        let toks = lex(src).unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Ident("print".into()),
                Token::LParen,
                Token::StringLiteral("Hello".into()),
                Token::Comma,
                Token::Number("123".into()),
                Token::RParen,
                Token::Semicolon,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn lex_comment_and_reserved() {
        let src = "// this is a comment\nfunc main() return;";
        let toks = lex(src).unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Reserved("func".into()),
                Token::Ident("main".into()),
                Token::LParen,
                Token::RParen,
                Token::Reserved("return".into()),
                Token::Semicolon,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn lex_operators_and_symbols() {
        let src = "a = b + c * 2 - 1 / d && e || !f;";
        let toks = lex(src).unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Ident("a".into()),
                Token::Assign,
                Token::Ident("b".into()),
                Token::Plus,
                Token::Ident("c".into()),
                Token::Star,
                Token::Number("2".into()),
                Token::Minus,
                Token::Number("1".into()),
                Token::Slash,
                Token::Ident("d".into()),
                Token::And,
                Token::Ident("e".into()),
                Token::Or,
                Token::Bang,
                Token::Ident("f".into()),
                Token::Semicolon,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn lex_array_and_pointer() {
        let src = "i64[] xs = alloc(i64, 10); *xs = 42;";
        let toks = lex(src).unwrap();
        assert_eq!(
            toks,
            vec![
                Token::Ident("i64".into()),
                Token::LBracket,
                Token::RBracket,
                Token::Ident("xs".into()),
                Token::Assign,
                Token::Ident("alloc".into()),
                Token::LParen,
                Token::Ident("i64".into()),
                Token::Comma,
                Token::Number("10".into()),
                Token::RParen,
                Token::Semicolon,
                Token::Star,
                Token::Ident("xs".into()),
                Token::Assign,
                Token::Number("42".into()),
                Token::Semicolon,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn lex_multiline_and_complex() {
        let src = r#"
        // fib function
        func fib(i64 n) -> i64 {
            if n < 2 {
                return n;
            } else {
                return fib(n-1) + fib(n-2);
            }
        }
        "#;
        let toks = lex(src).unwrap();
        assert!(toks.contains(&Token::Reserved("func".into())));
        assert!(toks.contains(&Token::Reserved("if".into())));
        assert!(toks.contains(&Token::Reserved("return".into())));
        assert!(toks.contains(&Token::Lt));
        assert!(toks.contains(&Token::Plus));
        assert!(toks.contains(&Token::Minus));
        assert!(toks.contains(&Token::LBrace));
        assert!(toks.contains(&Token::RBrace));
    }
}
