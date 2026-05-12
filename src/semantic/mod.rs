use crate::ast::*;
use crate::error::{CompileError, Result};
use crate::token::Span;
use std::collections::HashMap;

/// Symbol information
#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub typ: Type,
    pub is_function: bool,
    pub params: Vec<Type>,
}

/// Symbol table with scopes
#[derive(Debug)]
pub struct SymbolTable {
    scopes: Vec<HashMap<String, Symbol>>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub fn define(&mut self, name: &str, symbol: Symbol) -> bool {
        if let Some(scope) = self.scopes.last_mut() {
            if scope.contains_key(name) {
                return false; // Already defined in current scope
            }
            scope.insert(name.to_string(), symbol);
            true
        } else {
            false
        }
    }

    pub fn lookup(&self, name: &str) -> Option<&Symbol> {
        for scope in self.scopes.iter().rev() {
            if let Some(symbol) = scope.get(name) {
                return Some(symbol);
            }
        }
        None
    }
}

/// Semantic analyzer
pub struct Analyzer {
    symbols: SymbolTable,
    current_return_type: Option<Type>,
    errors: Vec<CompileError>,
}

impl Analyzer {
    pub fn new() -> Self {
        let mut analyzer = Self {
            symbols: SymbolTable::new(),
            current_return_type: None,
            errors: Vec::new(),
        };
        // Add built-in functions
        analyzer.symbols.define(
            "print",
            Symbol {
                name: "print".to_string(),
                typ: Type::Void,
                is_function: true,
                params: vec![Type::Int], // simplified
            },
        );
        analyzer.symbols.define(
            "input",
            Symbol {
                name: "input".to_string(),
                typ: Type::Int,
                is_function: true,
                params: vec![],
            },
        );
        analyzer
    }

    /// Analyze the entire program
    pub fn analyze(&mut self, program: &Program) -> Result<()> {
        // First pass: register all functions
        for func in &program.functions {
            if !self.symbols.define(
                &func.name,
                Symbol {
                    name: func.name.clone(),
                    typ: func.return_type.clone(),
                    is_function: true,
                    params: func.params.iter().map(|p| p.typ.clone()).collect(),
                },
            ) {
                self.errors.push(CompileError::SemanticError {
                    span: Span::new(0, 0),
                    message: format!("Redefinition of function '{}'", func.name),
                });
            }
        }

        // Second pass: analyze function bodies
        for func in &program.functions {
            self.analyze_function(func)?;
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors[0].clone())
        }
    }

    fn analyze_function(&mut self, func: &FuncDef) -> Result<()> {
        self.symbols.push_scope();
        self.current_return_type = Some(func.return_type.clone());

        // Define parameters
        for param in &func.params {
            if !self.symbols.define(
                &param.name,
                Symbol {
                    name: param.name.clone(),
                    typ: param.typ.clone(),
                    is_function: false,
                    params: vec![],
                },
            ) {
                self.errors.push(CompileError::SemanticError {
                    span: Span::new(0, 0),
                    message: format!("Redefinition of parameter '{}'", param.name),
                });
            }
        }

        for stmt in &func.body {
            self.analyze_stmt(stmt)?;
        }

        self.symbols.pop_scope();
        Ok(())
    }

    fn analyze_stmt(&mut self, stmt: &Stmt) -> Result<()> {
        match stmt {
            Stmt::VarDecl { typ, name, init } => {
                if let Some(init_expr) = init {
                    self.analyze_expr(init_expr)?;
                }
                if !self.symbols.define(
                    name,
                    Symbol {
                        name: name.clone(),
                        typ: typ.clone(),
                        is_function: false,
                        params: vec![],
                    },
                ) {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("Redefinition of variable '{}'", name),
                    });
                }
            }
            Stmt::ExprStmt(expr) => {
                self.analyze_expr(expr)?;
            }
            Stmt::Return(expr) => {
                if let Some(e) = expr {
                    self.analyze_expr(e)?;
                }
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                self.analyze_expr(cond)?;
                self.symbols.push_scope();
                for s in then_body {
                    self.analyze_stmt(s)?;
                }
                self.symbols.pop_scope();
                if let Some(else_stmts) = else_body {
                    self.symbols.push_scope();
                    for s in else_stmts {
                        self.analyze_stmt(s)?;
                    }
                    self.symbols.pop_scope();
                }
            }
            Stmt::While { cond, body } => {
                self.analyze_expr(cond)?;
                self.symbols.push_scope();
                for s in body {
                    self.analyze_stmt(s)?;
                }
                self.symbols.pop_scope();
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
            } => {
                self.symbols.push_scope();
                if let Some(init_stmt) = init {
                    self.analyze_stmt(init_stmt)?;
                }
                if let Some(cond_expr) = cond {
                    self.analyze_expr(cond_expr)?;
                }
                if let Some(upd) = update {
                    self.analyze_expr(upd)?;
                }
                for s in body {
                    self.analyze_stmt(s)?;
                }
                self.symbols.pop_scope();
            }
            Stmt::Block(stmts) => {
                self.symbols.push_scope();
                for s in stmts {
                    self.analyze_stmt(s)?;
                }
                self.symbols.pop_scope();
            }
            Stmt::Print(expr) => {
                self.analyze_expr(expr)?;
            }
            Stmt::Break | Stmt::Continue => {}
        }
        Ok(())
    }

    fn analyze_expr(&mut self, expr: &Expr) -> Result<Type> {
        match expr {
            Expr::IntLit(_) => Ok(Type::Int),
            Expr::FloatLit(_) => Ok(Type::Float),
            Expr::StringLit(_) => Ok(Type::String),
            Expr::Ident(name) => {
                if let Some(sym) = self.symbols.lookup(name) {
                    Ok(sym.typ.clone())
                } else {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("Undefined variable '{}'", name),
                    });
                    Ok(Type::Int) // recovery
                }
            }
            Expr::BinOp { left, right, .. } => {
                let _lt = self.analyze_expr(left)?;
                let _rt = self.analyze_expr(right)?;
                Ok(Type::Int) // simplified
            }
            Expr::UnaryOp { operand, .. } => {
                self.analyze_expr(operand)?;
                Ok(Type::Int)
            }
            Expr::Call { name, args } => {
                let sym_info = self.symbols.lookup(name).cloned();
                if let Some(sym) = sym_info {
                    if !sym.is_function {
                        self.errors.push(CompileError::SemanticError {
                            span: Span::new(0, 0),
                            message: format!("'{}' is not a function", name),
                        });
                    }
                    for arg in args {
                        self.analyze_expr(arg)?;
                    }
                    Ok(sym.typ)
                } else {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("Undefined function '{}'", name),
                    });
                    Ok(Type::Int)
                }
            }
            Expr::Assign { name, value } => {
                self.analyze_expr(value)?;
                if self.symbols.lookup(name).is_none() {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("Undefined variable '{}'", name),
                    });
                }
                Ok(Type::Int)
            }
        }
    }
}
