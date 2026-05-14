use crate::ast::*;
use crate::error::{CompileError, Result};
use crate::token::{Span, Token, TokenKind};

/// Recursive descent parser for Mini-C
pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &TokenKind {
        &self.tokens.get(self.pos).map(|t| &t.kind).unwrap_or(&TokenKind::Eof)
    }

    fn peek_token(&self) -> Token {
        self.tokens.get(self.pos).cloned().unwrap_or(Token {
            kind: TokenKind::Eof,
            span: Span::new(0, 0),
        })
    }

    fn span(&self) -> Span {
        self.peek_token().span
    }

    fn advance(&mut self) -> &Token {
        let tok = &self.tokens[self.pos];
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn expect(&mut self, expected: &TokenKind) -> Result<&Token> {
        let current = self.peek().clone();
        if current == *expected {
            Ok(self.advance())
        } else {
            Err(CompileError::ParseError {
                span: self.span(),
                message: format!("Expected '{}', found '{}'", expected, current),
            })
        }
    }

    fn expect_ident(&mut self) -> Result<String> {
        match self.peek().clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(CompileError::ParseError {
                span: self.span(),
                message: format!("Expected identifier, found '{}'", other),
            }),
        }
    }

    /// Parse the entire program
    pub fn parse_program(&mut self) -> Result<Program> {
        let mut program = Program::new();

        while *self.peek() != TokenKind::Eof {
            // Try to detect global variable declarations
            if matches!(self.peek(), TokenKind::Int | TokenKind::Float | TokenKind::Char) {
                let save_pos = self.pos;
                let typ = self.parse_type()?;
                if let TokenKind::Ident(name) = self.peek().clone() {
                    self.advance();
                    if *self.peek() == TokenKind::LParen {
                        // It's a function definition — rewind and parse normally
                        self.pos = save_pos;
                        program.functions.push(self.parse_function()?);
                    } else if *self.peek() == TokenKind::LBracket {
                        // Global array declaration: int a[50];
                        self.advance();
                        let size = match self.peek().clone() {
                            TokenKind::IntLit(n) => { self.advance(); n as usize }
                            other => return Err(CompileError::ParseError {
                                span: self.span(),
                                message: format!("Expected array size, found '{}'", other),
                            }),
                        };
                        self.expect(&TokenKind::RBracket)?;
                        self.expect(&TokenKind::Semicolon)?;
                        program.globals.push((Type::Array(Box::new(typ), size), name, None));
                    } else {
                        // Global variable declaration: int x; or int x = 1;
                        let init = if *self.peek() == TokenKind::Assign {
                            self.advance();
                            Some(self.parse_expr()?)
                        } else {
                            None
                        };
                        self.expect(&TokenKind::Semicolon)?;
                        program.globals.push((typ, name, init));
                    }
                } else {
                    self.pos = save_pos;
                    program.functions.push(self.parse_function()?);
                }
            } else {
                program.functions.push(self.parse_function()?);
            }
        }

        Ok(program)
    }

    fn parse_type(&mut self) -> Result<Type> {
        match self.peek().clone() {
            TokenKind::Int => {
                self.advance();
                Ok(Type::Int)
            }
            TokenKind::Float => {
                self.advance();
                Ok(Type::Float)
            }
            TokenKind::Void => {
                self.advance();
                Ok(Type::Void)
            }
            TokenKind::Char => {
                self.advance();
                Ok(Type::Char)
            }
            other => Err(CompileError::ParseError {
                span: self.span(),
                message: format!("Expected type, found '{}'", other),
            }),
        }
    }

    fn parse_function(&mut self) -> Result<FuncDef> {
        // Handle optional return type (default to void)
        let return_type = if matches!(self.peek(), TokenKind::Int | TokenKind::Float | TokenKind::Void | TokenKind::Char) {
            self.parse_type()?
        } else {
            Type::Void
        };
        let name = self.expect_ident()?;
        self.expect(&TokenKind::LParen)?;

        let mut params = Vec::new();
        if *self.peek() != TokenKind::RParen {
            params.push(self.parse_param()?);
            while *self.peek() == TokenKind::Comma {
                self.advance();
                params.push(self.parse_param()?);
            }
        }
        self.expect(&TokenKind::RParen)?;

        // Handle forward declarations (no body)
        if *self.peek() == TokenKind::Semicolon {
            self.advance();
            return Ok(FuncDef {
                return_type,
                name,
                params,
                body: Vec::new(),
                is_forward_decl: true,
            });
        }

        self.expect(&TokenKind::LBrace)?;

        let mut body = Vec::new();
        while *self.peek() != TokenKind::RBrace {
            body.push(self.parse_stmt()?);
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(FuncDef {
            return_type,
            name,
            params,
            body,
            is_forward_decl: false,
        })
    }

    fn parse_param(&mut self) -> Result<Param> {
        let typ = self.parse_type()?;
        // Handle unnamed parameters: int, int -> int _p0, int _p1
        let name = if matches!(self.peek(), TokenKind::Comma | TokenKind::RParen) {
            format!("_p{}", self.param_counter())
        } else {
            self.expect_ident()?
        };
        Ok(Param { typ, name })
    }

    fn param_counter(&mut self) -> usize {
        // Use a static counter for unnamed params
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn parse_stmt(&mut self) -> Result<Stmt> {
        match self.peek().clone() {
            TokenKind::Const => self.parse_const_decl(),
            TokenKind::Int | TokenKind::Float | TokenKind::Void | TokenKind::Char => {
                let typ = self.parse_type()?;
                let name = self.expect_ident()?;
                // Array declaration: int a[50];
                if *self.peek() == TokenKind::LBracket {
                    self.advance();
                    let size = match self.peek().clone() {
                        TokenKind::IntLit(n) => { self.advance(); n as usize }
                        other => return Err(CompileError::ParseError {
                            span: self.span(),
                            message: format!("Expected array size, found '{}'", other),
                        }),
                    };
                    self.expect(&TokenKind::RBracket)?;
                    self.expect(&TokenKind::Semicolon)?;
                    return Ok(Stmt::ArrayDecl { typ, name, size });
                }
                let init = if *self.peek() == TokenKind::Assign {
                    self.advance();
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                // Handle multi-var: int x, y, z;
                if *self.peek() == TokenKind::Comma {
                    let mut stmts = vec![Stmt::VarDecl { typ: typ.clone(), name, init }];
                    while *self.peek() == TokenKind::Comma {
                        self.advance();
                        let name2 = self.expect_ident()?;
                        let init2 = if *self.peek() == TokenKind::Assign {
                            self.advance();
                            Some(self.parse_expr()?)
                        } else {
                            None
                        };
                        stmts.push(Stmt::VarDecl { typ: typ.clone(), name: name2, init: init2 });
                    }
                    self.expect(&TokenKind::Semicolon)?;
                    Ok(Stmt::Stmts(stmts))
                } else {
                    self.expect(&TokenKind::Semicolon)?;
                    Ok(Stmt::VarDecl { typ, name, init })
                }
            }
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::Do => self.parse_do_while(),
            TokenKind::For => self.parse_for(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => {
                self.advance();
                self.expect(&TokenKind::Semicolon)?;
                Ok(Stmt::Break)
            }
            TokenKind::Continue => {
                self.advance();
                self.expect(&TokenKind::Semicolon)?;
                Ok(Stmt::Continue)
            }
            TokenKind::Print => {
                self.advance();
                self.expect(&TokenKind::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                self.expect(&TokenKind::Semicolon)?;
                Ok(Stmt::Print(expr))
            }
            TokenKind::LBrace => {
                self.advance();
                let mut stmts = Vec::new();
                while *self.peek() != TokenKind::RBrace {
                    stmts.push(self.parse_stmt()?);
                }
                self.expect(&TokenKind::RBrace)?;
                Ok(Stmt::Block(stmts))
            }
            _ => {
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::Semicolon)?;
                // Transform read(x); into x = read();
                if let Expr::Call { ref name, ref args } = expr {
                    if (name == "read" || name == "input") && args.len() == 1 {
                        if let Expr::Ident(var_name) = &args[0] {
                            return Ok(Stmt::ExprStmt(Expr::Assign {
                                name: var_name.clone(),
                                value: Box::new(Expr::Call {
                                    name: "read".to_string(),
                                    args: vec![],
                                }),
                            }));
                        }
                    }
                }
                Ok(Stmt::ExprStmt(expr))
            }
        }
    }

    fn parse_if(&mut self) -> Result<Stmt> {
        self.expect(&TokenKind::If)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;

        let then_body = if *self.peek() == TokenKind::LBrace {
            self.advance();
            let mut stmts = Vec::new();
            while *self.peek() != TokenKind::RBrace {
                stmts.push(self.parse_stmt()?);
            }
            self.expect(&TokenKind::RBrace)?;
            stmts
        } else {
            vec![self.parse_stmt()?]
        };

        let else_body = if *self.peek() == TokenKind::Else {
            self.advance();
            Some(if *self.peek() == TokenKind::LBrace {
                self.advance();
                let mut stmts = Vec::new();
                while *self.peek() != TokenKind::RBrace {
                    stmts.push(self.parse_stmt()?);
                }
                self.expect(&TokenKind::RBrace)?;
                stmts
            } else {
                vec![self.parse_stmt()?]
            })
        } else {
            None
        };

        Ok(Stmt::If {
            cond,
            then_body,
            else_body,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt> {
        self.expect(&TokenKind::While)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;

        let body = if *self.peek() == TokenKind::LBrace {
            self.advance();
            let mut stmts = Vec::new();
            while *self.peek() != TokenKind::RBrace {
                stmts.push(self.parse_stmt()?);
            }
            self.expect(&TokenKind::RBrace)?;
            stmts
        } else {
            vec![self.parse_stmt()?]
        };

        Ok(Stmt::While { cond, body })
    }

    fn parse_for(&mut self) -> Result<Stmt> {
        self.expect(&TokenKind::For)?;
        self.expect(&TokenKind::LParen)?;

        let init = if *self.peek() == TokenKind::Semicolon {
            self.advance();
            None
        } else {
            Some(Box::new(self.parse_stmt()?))
        };

        let cond = if *self.peek() == TokenKind::Semicolon {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect(&TokenKind::Semicolon)?;

        let update = if *self.peek() == TokenKind::RParen {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect(&TokenKind::RParen)?;

        let body = if *self.peek() == TokenKind::LBrace {
            self.advance();
            let mut stmts = Vec::new();
            while *self.peek() != TokenKind::RBrace {
                stmts.push(self.parse_stmt()?);
            }
            self.expect(&TokenKind::RBrace)?;
            stmts
        } else {
            vec![self.parse_stmt()?]
        };

        Ok(Stmt::For {
            init,
            cond,
            update,
            body,
        })
    }

    /// Parse const declaration: const int x = 10;
    fn parse_const_decl(&mut self) -> Result<Stmt> {
        self.expect(&TokenKind::Const)?;
        let typ = self.parse_type()?;
        let name = self.expect_ident()?;
        self.expect(&TokenKind::Assign)?;
        let init = self.parse_expr()?;
        self.expect(&TokenKind::Semicolon)?;
        Ok(Stmt::ConstDecl { typ, name, init })
    }

    /// Parse do-while: do { ... } while (cond);
    fn parse_do_while(&mut self) -> Result<Stmt> {
        self.expect(&TokenKind::Do)?;
        let body = if *self.peek() == TokenKind::LBrace {
            self.advance();
            let mut stmts = Vec::new();
            while *self.peek() != TokenKind::RBrace {
                stmts.push(self.parse_stmt()?);
            }
            self.expect(&TokenKind::RBrace)?;
            stmts
        } else {
            vec![self.parse_stmt()?]
        };
        self.expect(&TokenKind::While)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        self.expect(&TokenKind::Semicolon)?;
        Ok(Stmt::DoWhile { body, cond })
    }

    fn parse_return(&mut self) -> Result<Stmt> {
        self.expect(&TokenKind::Return)?;
        if *self.peek() == TokenKind::Semicolon {
            self.advance();
            Ok(Stmt::Return(None))
        } else {
            let expr = self.parse_expr()?;
            self.expect(&TokenKind::Semicolon)?;
            Ok(Stmt::Return(Some(expr)))
        }
    }

    // Expression parsing with precedence climbing
    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr> {
        let mut left = self.parse_and()?;
        while *self.peek() == TokenKind::Or {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::BinOp {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr> {
        let mut left = self.parse_equality()?;
        while *self.peek() == TokenKind::And {
            self.advance();
            let right = self.parse_equality()?;
            left = Expr::BinOp {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek() {
                TokenKind::Eq => BinOp::Eq,
                TokenKind::Ne => BinOp::Ne,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr> {
        let mut left = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::Le => BinOp::Le,
                TokenKind::Ge => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let right = self.parse_additive()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplicative()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        match self.peek().clone() {
            TokenKind::Minus => {
                self.advance();
                let operand = self.parse_primary()?;
                Ok(Expr::UnaryOp {
                    op: UnaryOp::Neg,
                    operand: Box::new(operand),
                })
            }
            TokenKind::Not => {
                self.advance();
                let operand = self.parse_primary()?;
                Ok(Expr::UnaryOp {
                    op: UnaryOp::Not,
                    operand: Box::new(operand),
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        match self.peek().clone() {
            TokenKind::IntLit(n) => {
                self.advance();
                Ok(Expr::IntLit(n))
            }
            TokenKind::FloatLit(n) => {
                self.advance();
                Ok(Expr::FloatLit(n))
            }
            TokenKind::StringLit(s) => {
                self.advance();
                Ok(Expr::StringLit(s))
            }
            TokenKind::CharLit(c) => {
                self.advance();
                Ok(Expr::CharLit(c))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if *self.peek() == TokenKind::LParen {
                    // Function call
                    self.advance();
                    let mut args = Vec::new();
                    if *self.peek() != TokenKind::RParen {
                        args.push(self.parse_expr()?);
                        while *self.peek() == TokenKind::Comma {
                            self.advance();
                            args.push(self.parse_expr()?);
                        }
                    }
                    self.expect(&TokenKind::RParen)?;
                    Ok(Expr::Call { name, args })
                } else if *self.peek() == TokenKind::LBracket {
                    // Array access: a[i] or a[i] = value
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&TokenKind::RBracket)?;
                    if *self.peek() == TokenKind::Assign {
                        // Array assignment: a[i] = value
                        self.advance();
                        let value = self.parse_expr()?;
                        Ok(Expr::ArrayAssign {
                            name,
                            index: Box::new(index),
                            value: Box::new(value),
                        })
                    } else {
                        Ok(Expr::ArrayAccess {
                            name,
                            index: Box::new(index),
                        })
                    }
                } else if *self.peek() == TokenKind::Assign {
                    // Assignment
                    self.advance();
                    let value = self.parse_expr()?;
                    Ok(Expr::Assign {
                        name,
                        value: Box::new(value),
                    })
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                Ok(expr)
            }
            TokenKind::Input => {
                self.advance();
                // input() as expression
                self.expect(&TokenKind::LParen)?;
                let mut args = Vec::new();
                if *self.peek() != TokenKind::RParen {
                    args.push(self.parse_expr()?);
                    while *self.peek() == TokenKind::Comma {
                        self.advance();
                        args.push(self.parse_expr()?);
                    }
                }
                self.expect(&TokenKind::RParen)?;
                Ok(Expr::Call { name: "input".to_string(), args })
            }
            other => Err(CompileError::ParseError {
                span: self.span(),
                message: format!("Expected expression, found '{}'", other),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn parse(src: &str) -> Program {
        let mut lexer = Lexer::new(src);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_program().unwrap()
    }

    #[test]
    fn test_simple_function() {
        let prog = parse("int main() { return 0; }");
        assert_eq!(prog.functions.len(), 1);
        assert_eq!(prog.functions[0].name, "main");
        assert_eq!(prog.functions[0].return_type, Type::Int);
    }

    #[test]
    fn test_arithmetic() {
        let prog = parse("int main() { int x = 1 + 2 * 3; return x; }");
        assert_eq!(prog.functions.len(), 1);
    }

    #[test]
    fn test_if_else() {
        let prog = parse(
            "int main() { int x = 10; if (x > 5) { x = 1; } else { x = 0; } return x; }",
        );
        assert_eq!(prog.functions.len(), 1);
    }

    #[test]
    fn test_while() {
        let prog = parse("int main() { int i = 0; while (i < 10) { i = i + 1; } return i; }");
        assert_eq!(prog.functions.len(), 1);
    }
}
