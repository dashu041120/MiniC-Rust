use crate::error::{CompileError, Result};
use crate::token::{Span, Token, TokenKind};

/// Lexer for the Mini-C language
pub struct Lexer {
    source: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.source.get(self.pos).copied()
    }

    fn peek_ahead(&self, offset: usize) -> Option<char> {
        self.source.get(self.pos + offset).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.source.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn skip_line_comment(&mut self) {
        while let Some(ch) = self.peek() {
            if ch == '\n' {
                break;
            }
            self.advance();
        }
    }

    fn skip_block_comment(&mut self) -> Result<()> {
        let start = Span::new(self.line, self.col);
        self.advance(); // skip *
        loop {
            match self.peek() {
                None => {
                    return Err(CompileError::LexError {
                        span: start,
                        message: "Unterminated block comment".to_string(),
                    });
                }
                Some('*') => {
                    self.advance();
                    if self.peek() == Some('/') {
                        self.advance();
                        return Ok(());
                    }
                }
                Some(_) => {
                    self.advance();
                }
            }
        }
    }

    fn read_number(&mut self) -> Token {
        let start = Span::new(self.line, self.col);
        let mut num_str = String::new();
        let mut is_float = false;

        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                num_str.push(ch);
                self.advance();
            } else if ch == '.' && !is_float {
                is_float = true;
                num_str.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        if is_float {
            let val: f64 = num_str.parse().unwrap_or(0.0);
            Token::new(TokenKind::FloatLit(val), start)
        } else {
            let val: i64 = num_str.parse().unwrap_or(0);
            Token::new(TokenKind::IntLit(val), start)
        }
    }

    fn read_string(&mut self) -> Result<Token> {
        let start = Span::new(self.line, self.col);
        self.advance(); // skip opening quote
        let mut s = String::new();

        loop {
            match self.peek() {
                None => {
                    return Err(CompileError::LexError {
                        span: start,
                        message: "Unterminated string literal".to_string(),
                    });
                }
                Some('"') => {
                    self.advance();
                    return Ok(Token::new(TokenKind::StringLit(s), start));
                }
                Some('\\') => {
                    self.advance();
                    match self.peek() {
                        Some('n') => {
                            s.push('\n');
                            self.advance();
                        }
                        Some('t') => {
                            s.push('\t');
                            self.advance();
                        }
                        Some('\\') => {
                            s.push('\\');
                            self.advance();
                        }
                        Some('"') => {
                            s.push('"');
                            self.advance();
                        }
                        Some(ch) => {
                            s.push(ch);
                            self.advance();
                        }
                        None => {
                            return Err(CompileError::LexError {
                                span: start,
                                message: "Unterminated string literal".to_string(),
                            });
                        }
                    }
                }
                Some(ch) => {
                    s.push(ch);
                    self.advance();
                }
            }
        }
    }

    fn read_ident_or_keyword(&mut self) -> Token {
        let start = Span::new(self.line, self.col);
        let mut ident = String::new();

        while let Some(ch) = self.peek() {
            if ch.is_alphanumeric() || ch == '_' {
                ident.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        let kind = match ident.as_str() {
            "int" => TokenKind::Int,
            "float" => TokenKind::Float,
            "void" => TokenKind::Void,
            "char" => TokenKind::Char,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "do" => TokenKind::Do,
            "return" => TokenKind::Return,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "const" => TokenKind::Const,
            "print" => TokenKind::Print,
            "input" => TokenKind::Input,
            _ => TokenKind::Ident(ident),
        };

        Token::new(kind, start)
    }

    /// Tokenize the entire source into a vector of tokens
    pub fn tokenize(&mut self) -> Result<Vec<Token>> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace();

            if self.pos >= self.source.len() {
                tokens.push(Token::new(TokenKind::Eof, Span::new(self.line, self.col)));
                break;
            }

            let ch = self.peek().unwrap();
            let span = Span::new(self.line, self.col);

            match ch {
                '/' => {
                    self.advance();
                    if self.peek() == Some('/') {
                        self.skip_line_comment();
                    } else if self.peek() == Some('*') {
                        self.skip_block_comment()?;
                    } else {
                        tokens.push(Token::new(TokenKind::Slash, span));
                    }
                }
                '+' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Plus, span));
                }
                '-' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Minus, span));
                }
                '*' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Star, span));
                }
                '%' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Percent, span));
                }
                '(' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::LParen, span));
                }
                ')' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::RParen, span));
                }
                '{' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::LBrace, span));
                }
                '}' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::RBrace, span));
                }
                '[' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::LBracket, span));
                }
                ']' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::RBracket, span));
                }
                ';' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Semicolon, span));
                }
                ',' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Comma, span));
                }
                '.' => {
                    self.advance();
                    tokens.push(Token::new(TokenKind::Dot, span));
                }
                '=' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::Eq, span));
                    } else {
                        tokens.push(Token::new(TokenKind::Assign, span));
                    }
                }
                '!' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::Ne, span));
                    } else {
                        tokens.push(Token::new(TokenKind::Not, span));
                    }
                }
                '<' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::Le, span));
                    } else {
                        tokens.push(Token::new(TokenKind::Lt, span));
                    }
                }
                '>' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::Ge, span));
                    } else {
                        tokens.push(Token::new(TokenKind::Gt, span));
                    }
                }
                '&' => {
                    self.advance();
                    if self.peek() == Some('&') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::And, span));
                    } else {
                        tokens.push(Token::new(TokenKind::Amp, span));
                    }
                }
                '|' => {
                    self.advance();
                    if self.peek() == Some('|') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::Or, span));
                    } else {
                        return Err(CompileError::LexError {
                            span,
                            message: format!("Unexpected character: '|'"),
                        });
                    }
                }
                '"' => {
                    tokens.push(self.read_string()?);
                }
                '\'' => {
                    // Char literal: 'x' or '\n' etc.
                    self.advance(); // skip opening quote
                    let ch = match self.peek() {
                        Some('\\') => {
                            self.advance();
                            match self.peek() {
                                Some('n') => { self.advance(); '\n' }
                                Some('t') => { self.advance(); '\t' }
                                Some('\\') => { self.advance(); '\\' }
                                Some('\'') => { self.advance(); '\'' }
                                Some('0') => { self.advance(); '\0' }
                                Some(c) => { self.advance(); c }
                                None => {
                                    return Err(CompileError::LexError {
                                        span,
                                        message: "Unterminated char literal".to_string(),
                                    });
                                }
                            }
                        }
                        Some(c) => { self.advance(); c }
                        None => {
                            return Err(CompileError::LexError {
                                span,
                                message: "Unterminated char literal".to_string(),
                            });
                        }
                    };
                    if self.peek() != Some('\'') {
                        return Err(CompileError::LexError {
                            span,
                            message: "Unterminated char literal".to_string(),
                        });
                    }
                    self.advance(); // skip closing quote
                    tokens.push(Token::new(TokenKind::CharLit(ch), span));
                }
                _ if ch.is_ascii_digit() => {
                    tokens.push(self.read_number());
                }
                _ if ch.is_alphabetic() || ch == '_' => {
                    tokens.push(self.read_ident_or_keyword());
                }
                _ => {
                    return Err(CompileError::LexError {
                        span,
                        message: format!("Unexpected character: '{}'", ch),
                    });
                }
            }
        }

        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_tokens() {
        let mut lexer = Lexer::new("int x = 42;");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens.len(), 6); // int, x, =, 42, ;, EOF
        assert_eq!(tokens[0].kind, TokenKind::Int);
        assert_eq!(tokens[1].kind, TokenKind::Ident("x".to_string()));
        assert_eq!(tokens[2].kind, TokenKind::Assign);
        assert_eq!(tokens[3].kind, TokenKind::IntLit(42));
        assert_eq!(tokens[4].kind, TokenKind::Semicolon);
    }

    #[test]
    fn test_operators() {
        let mut lexer = Lexer::new("a + b * c == d && !e");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Ident("a".to_string()));
        assert_eq!(tokens[1].kind, TokenKind::Plus);
        assert_eq!(tokens[2].kind, TokenKind::Ident("b".to_string()));
        assert_eq!(tokens[3].kind, TokenKind::Star);
        assert_eq!(tokens[4].kind, TokenKind::Ident("c".to_string()));
        assert_eq!(tokens[5].kind, TokenKind::Eq);
        assert_eq!(tokens[6].kind, TokenKind::Ident("d".to_string()));
        assert_eq!(tokens[7].kind, TokenKind::And);
        assert_eq!(tokens[8].kind, TokenKind::Not);
        assert_eq!(tokens[9].kind, TokenKind::Ident("e".to_string()));
    }

    #[test]
    fn test_string_literal() {
        let mut lexer = Lexer::new(r#""hello world""#);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenKind::StringLit("hello world".to_string()));
    }

    #[test]
    fn test_comments() {
        let mut lexer = Lexer::new("int x; // comment\nint y;");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Int);
        assert_eq!(tokens[1].kind, TokenKind::Ident("x".to_string()));
        assert_eq!(tokens[2].kind, TokenKind::Semicolon);
        assert_eq!(tokens[3].kind, TokenKind::Int);
        assert_eq!(tokens[4].kind, TokenKind::Ident("y".to_string()));
    }
}
