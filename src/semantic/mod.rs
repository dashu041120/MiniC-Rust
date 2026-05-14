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
    pub is_const: bool,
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

    /// Update an existing symbol (for forward declarations)
    pub fn update(&mut self, name: &str, symbol: Symbol) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), symbol);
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
    loop_depth: usize,          // Track nesting depth for break/continue validation
    has_return: bool,            // Track whether current function has a return statement
}

impl Analyzer {
    pub fn new() -> Self {
        let mut analyzer = Self {
            symbols: SymbolTable::new(),
            current_return_type: None,
            errors: Vec::new(),
            loop_depth: 0,
            has_return: false,
        };
        // Add built-in functions
        analyzer.symbols.define(
            "print",
            Symbol {
                name: "print".to_string(),
                typ: Type::Void,
                is_function: true,
                is_const: false,
                params: vec![Type::Int], // simplified: accepts any single argument
            },
        );
        analyzer.symbols.define(
            "input",
            Symbol {
                name: "input".to_string(),
                typ: Type::Int,
                is_function: true,
                is_const: false,
                params: vec![],
            },
        );
        // Alias: write = print
        analyzer.symbols.define(
            "write",
            Symbol {
                name: "write".to_string(),
                typ: Type::Void,
                is_function: true,
                is_const: false,
                params: vec![Type::Int],
            },
        );
        // Alias: read = input
        analyzer.symbols.define(
            "read",
            Symbol {
                name: "read".to_string(),
                typ: Type::Int,
                is_function: true,
                is_const: false,
                params: vec![],
            },
        );
        analyzer
    }

    /// Analyze the entire program
    pub fn analyze(&mut self, program: &Program) -> Result<()> {
        // First pass: register all functions
        for func in &program.functions {
            let sym = Symbol {
                name: func.name.clone(),
                typ: func.return_type.clone(),
                is_function: true,
                is_const: false,
                params: func.params.iter().map(|p| p.typ.clone()).collect(),
            };
            if !self.symbols.define(&func.name, sym.clone()) {
                // Already defined — allow if either is a forward declaration
                if func.is_forward_decl {
                    // Forward declaration after existing def, skip
                } else {
                    // Actual definition — check if existing was a forward declaration
                    // (forward declarations are registered with empty params or is_forward_decl)
                    // Since we can't check is_forward_decl on Symbol, just allow the update
                    self.symbols.update(&func.name, sym);
                }
            }
        }

        // Register global variables
        for (typ, name, _) in &program.globals {
            self.symbols.define(
                name,
                Symbol {
                    name: name.clone(),
                    typ: typ.clone(),
                    is_function: false,
                    is_const: false,
                    params: vec![],
                },
            );
        }

        // Second pass: analyze function bodies (skip forward declarations)
        for func in &program.functions {
            if !func.is_forward_decl {
                self.analyze_function(func)?;
            }
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors[0].clone())
        }
    }

    /// Return all collected errors (for multi-error reporting)
    pub fn get_errors(&self) -> &[CompileError] {
        &self.errors
    }

    fn analyze_function(&mut self, func: &FuncDef) -> Result<()> {
        self.symbols.push_scope();
        self.current_return_type = Some(func.return_type.clone());
        self.has_return = false;

        // Define parameters
        for param in &func.params {
            if !self.symbols.define(
                &param.name,
                Symbol {
                    name: param.name.clone(),
                    typ: param.typ.clone(),
                    is_function: false,
                    is_const: false,
                    params: vec![],
                },
            ) {
                self.errors.push(CompileError::SemanticError {
                    span: Span::new(0, 0),
                    message: format!("[301] Redefinition of parameter '{}'", param.name),
                });
            }
        }

        for stmt in &func.body {
            self.analyze_stmt(stmt)?;
        }

        // [307] Check return type consistency
        if func.return_type != Type::Void && !self.has_return {
            self.errors.push(CompileError::SemanticError {
                span: Span::new(0, 0),
                message: format!("[307] Non-void function '{}' missing return statement", func.name),
            });
        }

        self.symbols.pop_scope();
        Ok(())
    }

    fn analyze_stmt(&mut self, stmt: &Stmt) -> Result<()> {
        match stmt {
            Stmt::VarDecl { typ, name, init } => {
                if let Some(init_expr) = init {
                    let init_type = self.analyze_expr(init_expr)?;
                    // [310] Type mismatch in initialization
                    if *typ != Type::Void && init_type != Type::Void && *typ != init_type {
                        // Allow Int<->Float implicit in practice, but flag mismatch
                        if !matches!(
                            (typ, &init_type),
                            (Type::Int, Type::Float) | (Type::Float, Type::Int)
                        ) {
                            self.errors.push(CompileError::SemanticError {
                                span: Span::new(0, 0),
                                message: format!(
                                    "[310] Type mismatch: cannot initialize '{}' (type {}) with expression of type {}",
                                    name, typ, init_type
                                ),
                            });
                        }
                    }
                }
                // [301] Variable redefinition in same scope
                if !self.symbols.define(
                    name,
                    Symbol {
                        name: name.clone(),
                        typ: typ.clone(),
                        is_function: false,
                        is_const: false,
                        params: vec![],
                    },
                ) {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[301] Redefinition of variable '{}' in current scope", name),
                    });
                }
            }
            Stmt::ConstDecl { typ, name, init } => {
                let init_type = self.analyze_expr(init)?;
                if *typ != Type::Void && init_type != Type::Void && *typ != init_type {
                    if !matches!(
                        (typ, &init_type),
                        (Type::Int, Type::Float) | (Type::Float, Type::Int)
                    ) {
                        self.errors.push(CompileError::SemanticError {
                            span: Span::new(0, 0),
                            message: format!(
                                "[310] Type mismatch: cannot initialize const '{}' (type {}) with expression of type {}",
                                name, typ, init_type
                            ),
                        });
                    }
                }
                if !self.symbols.define(
                    name,
                    Symbol {
                        name: name.clone(),
                        typ: typ.clone(),
                        is_function: false,
                        is_const: true,
                        params: vec![],
                    },
                ) {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[301] Redefinition of constant '{}' in current scope", name),
                    });
                }
            }
            Stmt::ArrayDecl { typ, name, size } => {
                if !self.symbols.define(
                    name,
                    Symbol {
                        name: name.clone(),
                        typ: Type::Array(Box::new(typ.clone()), *size),
                        is_function: false,
                        is_const: false,
                        params: vec![],
                    },
                ) {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[301] Redefinition of array '{}'", name),
                    });
                }
            }
            Stmt::ExprStmt(expr) => {
                self.analyze_expr(expr)?;
            }
            Stmt::Return(expr) => {
                self.has_return = true;
                if let Some(e) = expr {
                    let ret_type = self.analyze_expr(e)?;
                    // Check return type mismatch (skip for void functions)
                    if let Some(expected) = &self.current_return_type {
                        if *expected != Type::Void && ret_type != Type::Void && *expected != ret_type {
                            if !matches!(
                                (expected, &ret_type),
                                (Type::Int, Type::Float) | (Type::Float, Type::Int)
                            ) {
                                self.errors.push(CompileError::SemanticError {
                                    span: Span::new(0, 0),
                                    message: format!(
                                        "[307] Return type mismatch: expected {}, got {}",
                                        expected, ret_type
                                    ),
                                });
                            }
                        }
                    }
                } else {
                    // Return without value in non-void function
                    if let Some(ret_type) = &self.current_return_type {
                        if *ret_type != Type::Void {
                            self.errors.push(CompileError::SemanticError {
                                span: Span::new(0, 0),
                                message: format!(
                                    "[307] Non-void function requires a return value (expected {})",
                                    ret_type
                                ),
                            });
                        }
                    }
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
                self.loop_depth += 1;
                for s in body {
                    self.analyze_stmt(s)?;
                }
                self.loop_depth -= 1;
                self.symbols.pop_scope();
            }
            Stmt::DoWhile { body, cond } => {
                self.symbols.push_scope();
                self.loop_depth += 1;
                for s in body {
                    self.analyze_stmt(s)?;
                }
                self.loop_depth -= 1;
                self.symbols.pop_scope();
                self.analyze_expr(cond)?;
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
                self.loop_depth += 1;
                for s in body {
                    self.analyze_stmt(s)?;
                }
                self.loop_depth -= 1;
                self.symbols.pop_scope();
            }
            Stmt::Block(stmts) => {
                self.symbols.push_scope();
                for s in stmts {
                    self.analyze_stmt(s)?;
                }
                self.symbols.pop_scope();
            }
            Stmt::Stmts(stmts) => {
                for s in stmts {
                    self.analyze_stmt(s)?;
                }
            }
            Stmt::Print(expr) => {
                self.analyze_expr(expr)?;
            }
            Stmt::Break => {
                // [308] Break outside of loop
                if self.loop_depth == 0 {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: "[308] 'break' statement not within a loop".to_string(),
                    });
                }
            }
            Stmt::Continue => {
                // [308] Continue outside of loop
                if self.loop_depth == 0 {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: "[308] 'continue' statement not within a loop".to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    fn analyze_expr(&mut self, expr: &Expr) -> Result<Type> {
        match expr {
            Expr::IntLit(_) => Ok(Type::Int),
            Expr::FloatLit(_) => Ok(Type::Float),
            Expr::StringLit(_) => Ok(Type::String),
            Expr::CharLit(_) => Ok(Type::Char),
            Expr::Ident(name) => {
                if let Some(sym) = self.symbols.lookup(name) {
                    Ok(sym.typ.clone())
                } else {
                    // [302] Undefined variable
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[302] Undefined variable '{}'", name),
                    });
                    Ok(Type::Int) // recovery
                }
            }
            Expr::BinOp { op, left, right } => {
                let lt = self.analyze_expr(left)?;
                let rt = self.analyze_expr(right)?;
                // [310] Type mismatch in binary operation
                if lt != Type::Void && rt != Type::Void && lt != rt {
                    // Allow Int<->Float mixed arithmetic
                    if !matches!(
                        (&lt, &rt),
                        (Type::Int, Type::Float) | (Type::Float, Type::Int)
                    ) {
                        self.errors.push(CompileError::SemanticError {
                            span: Span::new(0, 0),
                            message: format!(
                                "[310] Type mismatch in '{}' operation: {} vs {}",
                                op, lt, rt
                            ),
                        });
                    }
                }
                // Determine result type
                match op {
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
                    | BinOp::And | BinOp::Or => Ok(Type::Int), // boolean result
                    _ => {
                        if lt == Type::Float || rt == Type::Float {
                            Ok(Type::Float)
                        } else {
                            Ok(Type::Int)
                        }
                    }
                }
            }
            Expr::UnaryOp { op: _, operand } => {
                let t = self.analyze_expr(operand)?;
                Ok(t)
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
                    // [305] Argument count mismatch
                    if name != "print" && name != "write" && args.len() != sym.params.len() {
                        self.errors.push(CompileError::SemanticError {
                            span: Span::new(0, 0),
                            message: format!(
                                "[305] Function '{}' expects {} arguments, got {}",
                                name,
                                sym.params.len(),
                                args.len()
                            ),
                        });
                    }
                    // [306] Argument type mismatch
                    for (i, arg) in args.iter().enumerate() {
                        let arg_type = self.analyze_expr(arg)?;
                        if i < sym.params.len() && name != "print" && name != "write" {
                            let expected_type = &sym.params[i];
                            if arg_type != Type::Void && *expected_type != arg_type {
                                if !matches!(
                                    (expected_type, &arg_type),
                                    (Type::Int, Type::Float) | (Type::Float, Type::Int)
                                ) {
                                    self.errors.push(CompileError::SemanticError {
                                        span: Span::new(0, 0),
                                        message: format!(
                                            "[306] Argument {} of '{}': expected {}, got {}",
                                            i + 1,
                                            name,
                                            expected_type,
                                            arg_type
                                        ),
                                    });
                                }
                            }
                        }
                    }
                    Ok(sym.typ)
                } else {
                    // [304] Undefined function
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[304] Undefined function '{}'", name),
                    });
                    for arg in args {
                        self.analyze_expr(arg)?;
                    }
                    Ok(Type::Int)
                }
            }
            Expr::Assign { name, value } => {
                self.analyze_expr(value)?;
                if let Some(sym) = self.symbols.lookup(name) {
                    // [309] Cannot modify a constant
                    if sym.is_const {
                        self.errors.push(CompileError::SemanticError {
                            span: Span::new(0, 0),
                            message: format!("[309] Cannot assign to constant '{}'", name),
                        });
                    }
                    Ok(sym.typ.clone())
                } else {
                    // [302] Undefined variable
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[302] Undefined variable '{}'", name),
                    });
                    Ok(Type::Int)
                }
            }
            Expr::ArrayAccess { name, index } => {
                self.analyze_expr(index)?;
                if let Some(sym) = self.symbols.lookup(name) {
                    match &sym.typ {
                        Type::Array(inner, _) => Ok(inner.as_ref().clone()),
                        _ => {
                            self.errors.push(CompileError::SemanticError {
                                span: Span::new(0, 0),
                                message: format!("[302] '{}' is not an array", name),
                            });
                            Ok(Type::Int)
                        }
                    }
                } else {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[302] Undefined variable '{}'", name),
                    });
                    Ok(Type::Int)
                }
            }
            Expr::ArrayAssign { name, index, value } => {
                self.analyze_expr(index)?;
                self.analyze_expr(value)?;
                if let Some(sym) = self.symbols.lookup(name) {
                    match &sym.typ {
                        Type::Array(_, _) => Ok(sym.typ.clone()),
                        _ => {
                            self.errors.push(CompileError::SemanticError {
                                span: Span::new(0, 0),
                                message: format!("[302] '{}' is not an array", name),
                            });
                            Ok(Type::Int)
                        }
                    }
                } else {
                    self.errors.push(CompileError::SemanticError {
                        span: Span::new(0, 0),
                        message: format!("[302] Undefined variable '{}'", name),
                    });
                    Ok(Type::Int)
                }
            }
        }
    }
}
