use crate::ast::*;
use crate::error::{CompileError, Result};
use crate::ir::{Instruction, IrOp, IrProgram, Value};

/// IR Generator - converts AST to three-address code
pub struct IrGenerator {
    instructions: Vec<Instruction>,
    temp_counter: usize,
    label_counter: usize,
    break_labels: Vec<String>,
    continue_labels: Vec<String>,
}

impl IrGenerator {
    pub fn new() -> Self {
        Self {
            instructions: Vec::new(),
            temp_counter: 0,
            label_counter: 0,
            break_labels: Vec::new(),
            continue_labels: Vec::new(),
        }
    }

    fn new_temp(&mut self) -> Value {
        let id = self.temp_counter;
        self.temp_counter += 1;
        Value::Temp(id)
    }

    fn new_label(&mut self, prefix: &str) -> String {
        let id = self.label_counter;
        self.label_counter += 1;
        format!("{}_{}", prefix, id)
    }

    fn emit(&mut self, inst: Instruction) {
        self.instructions.push(inst);
    }

    /// Generate IR from a complete program
    pub fn generate(&mut self, program: &Program) -> Result<IrProgram> {
        for func in &program.functions {
            self.gen_function(func)?;
        }
        // Inject global variable declarations at the start of main
        if !program.globals.is_empty() {
            // Find the main function's FuncBegin and inject after it
            let main_pos = self.instructions.iter().position(|i|
                i.op == IrOp::FuncBegin &&
                i.arg1.as_ref().map(|v| v.to_string()) == Some("main".to_string())
            );
            if let Some(pos) = main_pos {
                let mut global_instrs = Vec::new();
                for (typ, name, init) in &program.globals {
                    if let Type::Array(_, size) = typ {
                        // Allocate global array
                        for i in 0..*size {
                            global_instrs.push(Instruction::new(
                                IrOp::Assign,
                                Some(Value::IntConst(0)),
                                None,
                                Some(Value::Var(format!("{}[{}]", name, i))),
                            ));
                        }
                    } else if let Some(init_expr) = init {
                        let val = self.gen_expr(init_expr)?;
                        global_instrs.push(Instruction::new(
                            IrOp::Assign,
                            Some(val),
                            None,
                            Some(Value::Var(name.clone())),
                        ));
                    }
                }
                // Insert after FuncBegin
                for (i, instr) in global_instrs.into_iter().enumerate() {
                    self.instructions.insert(pos + 1 + i, instr);
                }
            }
        }
        Ok(IrProgram {
            instructions: self.instructions.clone(),
            globals: program.globals.iter().map(|(_, name, _)| name.clone()).collect(),
        })
    }

    fn gen_function(&mut self, func: &FuncDef) -> Result<()> {
        self.emit(Instruction::new(
            IrOp::FuncBegin,
            Some(Value::Var(func.name.clone())),
            None,
            None,
        ));

        // Emit parameters
        for param in &func.params {
            self.emit(Instruction::new(
                IrOp::Param,
                Some(Value::Var(param.name.clone())),
                None,
                None,
            ));
        }

        // Generate body
        for stmt in &func.body {
            self.gen_stmt(stmt)?;
        }

        self.emit(Instruction::new(
            IrOp::FuncEnd,
            Some(Value::Var(func.name.clone())),
            None,
            None,
        ));

        Ok(())
    }

    fn gen_stmt(&mut self, stmt: &Stmt) -> Result<Option<Value>> {
        match stmt {
            Stmt::VarDecl { typ: _, name, init } => {
                if let Some(init_expr) = init {
                    let val = self.gen_expr(init_expr)?;
                    self.emit(Instruction::new(
                        IrOp::Assign,
                        Some(val),
                        None,
                        Some(Value::Var(name.clone())),
                    ));
                }
                Ok(None)
            }
            Stmt::ConstDecl { typ: _, name, init } => {
                let val = self.gen_expr(init)?;
                self.emit(Instruction::new(
                    IrOp::Assign,
                    Some(val),
                    None,
                    Some(Value::Var(name.clone())),
                ));
                Ok(None)
            }
            Stmt::ArrayDecl { typ: _, name, size } => {
                // Allocate array: initialize all elements to 0
                for i in 0..*size {
                    self.emit(Instruction::new(
                        IrOp::Assign,
                        Some(Value::IntConst(0)),
                        None,
                        Some(Value::Var(format!("{}[{}]", name, i))),
                    ));
                }
                Ok(None)
            }
            Stmt::ExprStmt(expr) => {
                self.gen_expr(expr)?;
                Ok(None)
            }
            Stmt::Return(expr) => {
                let val = if let Some(e) = expr {
                    Some(self.gen_expr(e)?)
                } else {
                    None
                };
                self.emit(Instruction::new(IrOp::Return, val, None, None));
                Ok(None)
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let cond_val = self.gen_expr(cond)?;
                let then_label = self.new_label("then");
                let else_label = self.new_label("else");
                let end_label = self.new_label("endif");

                if else_body.is_some() {
                    self.emit(Instruction::new(
                        IrOp::CJump,
                        Some(cond_val),
                        Some(Value::Label(then_label.clone())),
                        Some(Value::Label(else_label.clone())),
                    ));
                } else {
                    self.emit(Instruction::new(
                        IrOp::CJump,
                        Some(cond_val),
                        Some(Value::Label(then_label.clone())),
                        Some(Value::Label(end_label.clone())),
                    ));
                }

                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(then_label)),
                    None,
                    None,
                ));
                for s in then_body {
                    self.gen_stmt(s)?;
                }

                if else_body.is_some() {
                    self.emit(Instruction::new(
                        IrOp::Jump,
                        Some(Value::Label(end_label.clone())),
                        None,
                        None,
                    ));
                    self.emit(Instruction::new(
                        IrOp::Label,
                        Some(Value::Label(else_label)),
                        None,
                        None,
                    ));
                    for s in else_body.as_ref().unwrap() {
                        self.gen_stmt(s)?;
                    }
                }

                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(end_label)),
                    None,
                    None,
                ));
                Ok(None)
            }
            Stmt::While { cond, body } => {
                let loop_label = self.new_label("loop");
                let end_label = self.new_label("endwhile");
                let cond_label = self.new_label("cond");

                self.break_labels.push(end_label.clone());
                self.continue_labels.push(cond_label.clone());

                self.emit(Instruction::new(
                    IrOp::Jump,
                    Some(Value::Label(cond_label.clone())),
                    None,
                    None,
                ));
                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(loop_label.clone())),
                    None,
                    None,
                ));

                for s in body {
                    self.gen_stmt(s)?;
                }

                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(cond_label.clone())),
                    None,
                    None,
                ));
                let cond_val = self.gen_expr(cond)?;
                self.emit(Instruction::new(
                    IrOp::CJump,
                    Some(cond_val),
                    Some(Value::Label(loop_label)),
                    Some(Value::Label(end_label.clone())),
                ));

                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(end_label.clone())),
                    None,
                    None,
                ));

                self.break_labels.pop();
                self.continue_labels.pop();
                Ok(None)
            }
            Stmt::DoWhile { body, cond } => {
                let loop_label = self.new_label("doloop");
                let end_label = self.new_label("enddowhile");
                let cond_label = self.new_label("docond");

                self.break_labels.push(end_label.clone());
                self.continue_labels.push(cond_label.clone());

                // Loop body
                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(loop_label.clone())),
                    None,
                    None,
                ));
                for s in body {
                    self.gen_stmt(s)?;
                }

                // Condition
                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(cond_label)),
                    None,
                    None,
                ));
                let cond_val = self.gen_expr(cond)?;
                self.emit(Instruction::new(
                    IrOp::CJump,
                    Some(cond_val),
                    Some(Value::Label(loop_label)),
                    Some(Value::Label(end_label.clone())),
                ));

                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(end_label)),
                    None,
                    None,
                ));

                self.break_labels.pop();
                self.continue_labels.pop();
                Ok(None)
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
            } => {
                let loop_label = self.new_label("for");
                let end_label = self.new_label("endfor");
                let cond_label = self.new_label("forcond");
                let update_label = self.new_label("forupdate");

                self.break_labels.push(end_label.clone());
                self.continue_labels.push(update_label.clone());

                // Init
                if let Some(init_stmt) = init {
                    self.gen_stmt(init_stmt)?;
                }

                // Jump to condition
                self.emit(Instruction::new(
                    IrOp::Jump,
                    Some(Value::Label(cond_label.clone())),
                    None,
                    None,
                ));

                // Loop body
                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(loop_label.clone())),
                    None,
                    None,
                ));
                for s in body {
                    self.gen_stmt(s)?;
                }

                // Update
                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(update_label.clone())),
                    None,
                    None,
                ));
                if let Some(upd) = update {
                    self.gen_expr(upd)?;
                }

                // Condition
                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(cond_label)),
                    None,
                    None,
                ));
                if let Some(cond_expr) = cond {
                    let cond_val = self.gen_expr(cond_expr)?;
                    self.emit(Instruction::new(
                        IrOp::CJump,
                        Some(cond_val),
                        Some(Value::Label(loop_label)),
                        Some(Value::Label(end_label.clone())),
                    ));
                } else {
                    self.emit(Instruction::new(
                        IrOp::Jump,
                        Some(Value::Label(loop_label)),
                        None,
                        None,
                    ));
                }

                self.emit(Instruction::new(
                    IrOp::Label,
                    Some(Value::Label(end_label.clone())),
                    None,
                    None,
                ));

                self.break_labels.pop();
                self.continue_labels.pop();
                Ok(None)
            }
            Stmt::Block(stmts) | Stmt::Stmts(stmts) => {
                for s in stmts {
                    self.gen_stmt(s)?;
                }
                Ok(None)
            }
            Stmt::Break => {
                if let Some(label) = self.break_labels.last() {
                    self.emit(Instruction::new(
                        IrOp::Jump,
                        Some(Value::Label(label.clone())),
                        None,
                        None,
                    ));
                }
                Ok(None)
            }
            Stmt::Continue => {
                if let Some(label) = self.continue_labels.last() {
                    self.emit(Instruction::new(
                        IrOp::Jump,
                        Some(Value::Label(label.clone())),
                        None,
                        None,
                    ));
                }
                Ok(None)
            }
            Stmt::Print(expr) => {
                let val = self.gen_expr(expr)?;
                self.emit(Instruction::new(IrOp::Print, Some(val), None, None));
                Ok(None)
            }
        }
    }

    fn gen_expr(&mut self, expr: &Expr) -> Result<Value> {
        match expr {
            Expr::IntLit(n) => Ok(Value::IntConst(*n)),
            Expr::FloatLit(n) => Ok(Value::FloatConst(*n)),
            Expr::StringLit(s) => Ok(Value::StringConst(s.clone())),
            Expr::CharLit(c) => Ok(Value::IntConst(*c as i64)),
            Expr::Ident(name) => Ok(Value::Var(name.clone())),
            Expr::BinOp { op, left, right } => {
                let l = self.gen_expr(left)?;
                let r = self.gen_expr(right)?;
                let result = self.new_temp();

                let ir_op = match op {
                    BinOp::Add => IrOp::Add,
                    BinOp::Sub => IrOp::Sub,
                    BinOp::Mul => IrOp::Mul,
                    BinOp::Div => IrOp::Div,
                    BinOp::Mod => IrOp::Mod,
                    BinOp::Eq => IrOp::Eq,
                    BinOp::Ne => IrOp::Ne,
                    BinOp::Lt => IrOp::Lt,
                    BinOp::Gt => IrOp::Gt,
                    BinOp::Le => IrOp::Le,
                    BinOp::Ge => IrOp::Ge,
                    BinOp::And => IrOp::And,
                    BinOp::Or => IrOp::Or,
                };

                self.emit(Instruction::new(ir_op, Some(l), Some(r), Some(result.clone())));
                Ok(result)
            }
            Expr::UnaryOp { op, operand } => {
                let val = self.gen_expr(operand)?;
                let result = self.new_temp();
                let ir_op = match op {
                    UnaryOp::Neg => IrOp::Neg,
                    UnaryOp::Not => IrOp::Not,
                };
                self.emit(Instruction::new(ir_op, Some(val), None, Some(result.clone())));
                Ok(result)
            }
            Expr::Call { name, args } => {
                // Evaluate arguments
                let mut arg_vals = Vec::new();
                for arg in args {
                    let val = self.gen_expr(arg)?;
                    arg_vals.push(val);
                }

                // Emit PARAM instructions
                for val in &arg_vals {
                    self.emit(Instruction::new(IrOp::Param, Some(val.clone()), None, None));
                }

                let result = self.new_temp();
                self.emit(Instruction::new(
                    IrOp::Call,
                    Some(Value::Var(name.clone())),
                    Some(Value::IntConst(arg_vals.len() as i64)),
                    Some(result.clone()),
                ));
                Ok(result)
            }
            Expr::Assign { name, value } => {
                let val = self.gen_expr(value)?;
                self.emit(Instruction::new(
                    IrOp::Assign,
                    Some(val),
                    None,
                    Some(Value::Var(name.clone())),
                ));
                Ok(Value::Var(name.clone()))
            }
            Expr::ArrayAccess { name, index } => {
                let idx = self.gen_expr(index)?;
                let result = self.new_temp();
                self.emit(Instruction::new(
                    IrOp::Load,
                    Some(Value::Var(name.clone())),
                    Some(idx),
                    Some(result.clone()),
                ));
                Ok(result)
            }
            Expr::ArrayAssign { name, index, value } => {
                let idx = self.gen_expr(index)?;
                let val = self.gen_expr(value)?;
                self.emit(Instruction::new(
                    IrOp::Store,
                    Some(val.clone()),
                    Some(idx),
                    Some(Value::Var(name.clone())),
                ));
                Ok(val)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn gen_ir(src: &str) -> IrProgram {
        let mut lexer = Lexer::new(src);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        let program = parser.parse_program().unwrap();
        let mut gen = IrGenerator::new();
        gen.generate(&program).unwrap()
    }

    #[test]
    fn test_simple_gen() {
        let ir = gen_ir("int main() { int x = 10; return x; }");
        assert!(!ir.instructions.is_empty());
        let display = ir.display_tac();
        assert!(display.contains("x"));
    }
}
