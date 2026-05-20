use crate::error::{CompileError, Result};
use crate::ir::{IrOp, IrProgram, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Runtime value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RuntimeValue {
    Int(i64),
    Float(f64),
    String(String),
    Void,
}

impl std::fmt::Display for RuntimeValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeValue::Int(n) => write!(f, "{}", n),
            RuntimeValue::Float(n) => write!(f, "{}", n),
            RuntimeValue::String(s) => write!(f, "{}", s),
            RuntimeValue::Void => write!(f, "void"),
        }
    }
}

/// Execution trace step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStep {
    pub pc: usize,
    pub instruction: String,
    pub variables: HashMap<String, RuntimeValue>,
    pub output: Option<String>,
}

/// Stack frame for function calls
struct Frame {
    return_pc: usize,
    variables: HashMap<String, RuntimeValue>,
    temps: HashMap<usize, RuntimeValue>,
    return_target: Option<Value>,
    was_in_function: bool,
}

/// IR Interpreter
pub struct Interpreter {
    program: IrProgram,
    variables: HashMap<String, RuntimeValue>,
    temps: HashMap<usize, RuntimeValue>,
    pc: usize,
    call_stack: Vec<Frame>,
    trace: Vec<TraceStep>,
    output: Vec<String>,
    current_line: String,
    params: Vec<RuntimeValue>,
    func_table: HashMap<String, usize>,
    in_function: bool,
    halted: bool,
}

impl Interpreter {
    pub fn new(program: IrProgram) -> Self {
        let mut func_table = HashMap::new();
        // Build function table
        for (i, inst) in program.instructions.iter().enumerate() {
            if inst.op == IrOp::FuncBegin {
                if let Some(Value::Var(name)) = &inst.arg1 {
                    func_table.insert(name.clone(), i + 1);
                }
            }
        }
        Self {
            program,
            variables: HashMap::new(),
            temps: HashMap::new(),
            pc: 0,
            call_stack: Vec::new(),
            trace: Vec::new(),
            output: Vec::new(),
            current_line: String::new(),
            params: Vec::new(),
            func_table,
            in_function: false,
            halted: false,
        }
    }

    fn get_value(&self, val: &Value) -> RuntimeValue {
        match val {
            Value::Var(name) => self
                .variables
                .get(name)
                .cloned()
                .unwrap_or(RuntimeValue::Int(0)),
            Value::Temp(id) => self
                .temps
                .get(id)
                .cloned()
                .unwrap_or(RuntimeValue::Int(0)),
            Value::IntConst(n) => RuntimeValue::Int(*n),
            Value::FloatConst(n) => RuntimeValue::Float(*n),
            Value::StringConst(s) => RuntimeValue::String(s.clone()),
            Value::Label(_) => RuntimeValue::Void,
        }
    }

    fn set_value(&mut self, val: &Value, value: RuntimeValue) {
        match val {
            Value::Var(name) => {
                self.variables.insert(name.clone(), value);
            }
            Value::Temp(id) => {
                self.temps.insert(*id, value);
            }
            _ => {}
        }
    }

    fn find_label(&self, label: &str) -> Option<usize> {
        for (i, inst) in self.program.instructions.iter().enumerate() {
            if inst.op == IrOp::Label {
                if let Some(Value::Label(name)) = &inst.arg1 {
                    if name == label {
                        return Some(i);
                    }
                }
            }
        }
        None
    }

    /// Run the program and return output
    pub fn run(&mut self) -> Result<Vec<String>> {
        self.pc = 0;
        self.variables.clear();
        self.temps.clear();
        self.output.clear();
        self.current_line.clear();
        self.trace.clear();
        self.params.clear();

        // Find main function entry
        if let Some(&main_pc) = self.func_table.get("main") {
            self.pc = main_pc;
        }

        self.halted = false;
        let max_steps = 100000;
        let mut steps = 0;
        while self.pc < self.program.instructions.len() && steps < max_steps && !self.halted {
            self.execute_instruction()?;
            steps += 1;
        }

        // Flush remaining line
        if !self.current_line.is_empty() {
            self.output.push(self.current_line.clone());
            self.current_line.clear();
        }

        Ok(self.output.clone())
    }

    /// Run with detailed tracing
    pub fn run_with_trace(&mut self) -> Result<Vec<TraceStep>> {
        self.pc = 0;
        self.variables.clear();
        self.temps.clear();
        self.output.clear();
        self.current_line.clear();
        self.trace.clear();
        self.params.clear();
        self.halted = false;

        if let Some(&main_pc) = self.func_table.get("main") {
            self.pc = main_pc;
        }

        let max_steps = 100000;
        let mut steps = 0;
        while self.pc < self.program.instructions.len() && steps < max_steps && !self.halted {
            self.execute_instruction()?;
            steps += 1;
        }

        Ok(self.trace.clone())
    }

    fn execute_instruction(&mut self) -> Result<()> {
        if self.pc >= self.program.instructions.len() {
            return Ok(());
        }

        let inst = self.program.instructions[self.pc].clone();
        let inst_str = inst.to_string();

        match &inst.op {
            IrOp::Label => {
                self.pc += 1;
            }
            IrOp::FuncBegin => {
                // If we're at the top level (call stack empty) and not entering
                // main for the first time, we fell through past main's FuncEnd.
                // Halt execution to avoid running other function definitions.
                // func_table stores pc+1, so check pc == main_pc - 1
                let main_func_begin = self.func_table.get("main").map(|&pc| pc.wrapping_sub(1));
                let is_main_entry = main_func_begin == Some(self.pc);
                if self.call_stack.is_empty() && !is_main_entry {
                    self.halted = true;
                    return Ok(());
                }
                self.in_function = true;
                self.pc += 1;
            }
            IrOp::FuncEnd => {
                self.in_function = false;
                self.pc += 1;
            }
            IrOp::Jump => {
                let target = inst.arg1.as_ref().unwrap();
                if let Value::Label(label) = target {
                    self.pc = self.find_label(label).ok_or_else(|| {
                        CompileError::RuntimeError {
                            message: format!("Undefined label: {}", label),
                        }
                    })?;
                }
            }
            IrOp::CJump => {
                let cond = self.get_value(inst.arg1.as_ref().unwrap());
                let cond_bool = match cond {
                    RuntimeValue::Int(n) => n != 0,
                    RuntimeValue::Float(n) => n != 0.0,
                    _ => false,
                };

                // CJump format: CJump(cond, true_target, false_target)
                // "fall" means fall through to next instruction
                if cond_bool {
                    // Condition is true - go to true target (arg2)
                    let target = inst.arg2.as_ref().unwrap();
                    if let Value::Label(label) = target {
                        if label == "fall" {
                            self.pc += 1;
                        } else {
                            self.pc = self.find_label(label).ok_or_else(|| {
                                CompileError::RuntimeError {
                                    message: format!("Undefined label: {}", label),
                                }
                            })?;
                        }
                    } else {
                        self.pc += 1;
                    }
                } else {
                    // Condition is false - go to false target (result)
                    let target = inst.result.as_ref().unwrap();
                    if let Value::Label(label) = target {
                        if label == "fall" {
                            self.pc += 1;
                        } else {
                            self.pc = self.find_label(label).ok_or_else(|| {
                                CompileError::RuntimeError {
                                    message: format!("Undefined label: {}", label),
                                }
                            })?;
                        }
                    } else {
                        self.pc += 1;
                    }
                }
            }
            IrOp::Assign => {
                let val = self.get_value(inst.arg1.as_ref().unwrap());
                let result = inst.result.as_ref().unwrap();
                self.set_value(result, val);
                self.pc += 1;
            }
            IrOp::Load => {
                // Load array element: result = arg1[arg2]
                let arr_name = inst.arg1.as_ref().unwrap().to_string();
                let idx = self.get_value(inst.arg2.as_ref().unwrap());
                let i = match idx {
                    RuntimeValue::Int(n) => n,
                    _ => return Err(CompileError::RuntimeError {
                        message: "Array index must be integer".to_string(),
                    }),
                };
                let key = format!("{}[{}]", arr_name, i);
                let val = self.get_value(&Value::Var(key));
                self.set_value(inst.result.as_ref().unwrap(), val);
                self.pc += 1;
            }
            IrOp::Store => {
                // Store to array element: arg1 -> result[arg2]
                let val = self.get_value(inst.arg1.as_ref().unwrap());
                let idx = self.get_value(inst.arg2.as_ref().unwrap());
                let arr_name = inst.result.as_ref().unwrap().to_string();
                let i = match idx {
                    RuntimeValue::Int(n) => n,
                    _ => return Err(CompileError::RuntimeError {
                        message: "Array index must be integer".to_string(),
                    }),
                };
                let key = format!("{}[{}]", arr_name, i);
                self.set_value(&Value::Var(key), val);
                self.pc += 1;
            }
            IrOp::Add | IrOp::Sub | IrOp::Mul | IrOp::Div | IrOp::Mod => {
                let a = self.get_value(inst.arg1.as_ref().unwrap());
                let b = self.get_value(inst.arg2.as_ref().unwrap());
                let result = self.binop(&inst.op, a, b)?;
                self.set_value(inst.result.as_ref().unwrap(), result);
                self.pc += 1;
            }
            IrOp::Neg => {
                let val = self.get_value(inst.arg1.as_ref().unwrap());
                let result = match val {
                    RuntimeValue::Int(n) => RuntimeValue::Int(-n),
                    RuntimeValue::Float(n) => RuntimeValue::Float(-n),
                    _ => {
                        return Err(CompileError::RuntimeError {
                            message: "Cannot negate non-numeric value".to_string(),
                        });
                    }
                };
                self.set_value(inst.result.as_ref().unwrap(), result);
                self.pc += 1;
            }
            IrOp::Eq | IrOp::Ne | IrOp::Lt | IrOp::Gt | IrOp::Le | IrOp::Ge => {
                let a = self.get_value(inst.arg1.as_ref().unwrap());
                let b = self.get_value(inst.arg2.as_ref().unwrap());
                let result = self.compare(&inst.op, a, b)?;
                self.set_value(inst.result.as_ref().unwrap(), result);
                self.pc += 1;
            }
            IrOp::And => {
                let a = self.get_value(inst.arg1.as_ref().unwrap());
                let b = self.get_value(inst.arg2.as_ref().unwrap());
                let result = match (&a, &b) {
                    (RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                        RuntimeValue::Int(if *x != 0 && *y != 0 { 1 } else { 0 })
                    }
                    _ => RuntimeValue::Int(0),
                };
                self.set_value(inst.result.as_ref().unwrap(), result);
                self.pc += 1;
            }
            IrOp::Or => {
                let a = self.get_value(inst.arg1.as_ref().unwrap());
                let b = self.get_value(inst.arg2.as_ref().unwrap());
                let result = match (&a, &b) {
                    (RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                        RuntimeValue::Int(if *x != 0 || *y != 0 { 1 } else { 0 })
                    }
                    _ => RuntimeValue::Int(0),
                };
                self.set_value(inst.result.as_ref().unwrap(), result);
                self.pc += 1;
            }
            IrOp::Not => {
                let val = self.get_value(inst.arg1.as_ref().unwrap());
                let result = match val {
                    RuntimeValue::Int(n) => RuntimeValue::Int(if n == 0 { 1 } else { 0 }),
                    _ => RuntimeValue::Int(0),
                };
                self.set_value(inst.result.as_ref().unwrap(), result);
                self.pc += 1;
            }
            IrOp::Print => {
                let val = self.get_value(inst.arg1.as_ref().unwrap());
                let output = format!("{}", val);
                // Handle newlines: split on \n and build lines
                for (i, part) in output.split('\n').enumerate() {
                    if i > 0 {
                        self.output.push(self.current_line.clone());
                        self.current_line.clear();
                    }
                    self.current_line.push_str(part);
                }
                // Flush current line with newline after each print
                self.output.push(self.current_line.clone());
                self.current_line.clear();
                self.trace.push(TraceStep {
                    pc: self.pc,
                    instruction: inst_str,
                    variables: self.variables.clone(),
                    output: Some(output),
                });
                self.pc += 1;
            }
            IrOp::Return => {
                let ret_val = if let Some(val_ref) = &inst.arg1 {
                    self.get_value(val_ref)
                } else {
                    RuntimeValue::Void
                };

                self.trace.push(TraceStep {
                    pc: self.pc,
                    instruction: inst_str,
                    variables: self.variables.clone(),
                    output: None,
                });

                if let Some(frame) = self.call_stack.pop() {
                    // Return to caller
                    self.variables = frame.variables;
                    self.temps = frame.temps;
                    self.pc = frame.return_pc;
                    self.in_function = frame.was_in_function;
                    if let Some(target) = frame.return_target {
                        self.set_value(&target, ret_val);
                    }
                } else {
                    // Top-level return - end execution
                    self.halted = true;
                    self.pc = self.program.instructions.len();
                }
            }
            IrOp::Param => {
                // Param is always a no-op during execution.
                // Arguments are collected by scanning backwards in the Call handler.
                self.pc += 1;
            }
            IrOp::Call => {
                let func_name = inst.arg1.as_ref().unwrap().to_string();
                let result_target = inst.result.as_ref().cloned();
                let call_pc = self.pc;

                // Scan backwards to collect arguments from preceding Param instructions
                let mut args: Vec<RuntimeValue> = Vec::new();
                let mut scan = call_pc as i64 - 1;
                while scan >= 0 {
                    let si = &self.program.instructions[scan as usize];
                    if si.op == IrOp::Param {
                        let val = self.get_value(si.arg1.as_ref().unwrap());
                        args.push(val);
                        scan -= 1;
                    } else {
                        break;
                    }
                }
                args.reverse(); // Params are in order before the Call

                if func_name == "print" || func_name == "write" {
                    if let Some(val) = args.first() {
                        let output = format!("{}", val);
                        for (i, part) in output.split('\n').enumerate() {
                            if i > 0 {
                                self.output.push(self.current_line.clone());
                                self.current_line.clear();
                            }
                            self.current_line.push_str(part);
                        }
                    }
                    if let Some(target) = result_target {
                        self.set_value(&target, RuntimeValue::Void);
                    }
                    self.pc += 1;
                } else if func_name == "input" || func_name == "read" {
                    let mut input = String::new();
                    if std::io::stdin().read_line(&mut input).is_ok() {
                        let val = input.trim().parse::<i64>().unwrap_or(0);
                        if let Some(target) = result_target {
                            self.set_value(&target, RuntimeValue::Int(val));
                        }
                    }
                    self.pc += 1;
                } else if let Some(&func_pc) = self.func_table.get(&func_name) {
                    // Save current frame
                    let frame = Frame {
                        return_pc: self.pc + 1,
                        variables: self.variables.clone(),
                        temps: self.temps.clone(),
                        return_target: result_target,
                        was_in_function: self.in_function,
                    };
                    self.call_stack.push(frame);

                    // Set up new scope
                    self.variables.clear();
                    self.temps.clear();
                    self.in_function = true;

                    // Bind arguments to function's Param names
                    let mut arg_idx = 0;
                    let mut bind_pc = func_pc;
                    while bind_pc < self.program.instructions.len() {
                        let bi_op = self.program.instructions[bind_pc].op.clone();
                        let bi_arg = self.program.instructions[bind_pc].arg1.clone();
                        if bi_op == IrOp::Param {
                            if let Some(param_name) = bi_arg {
                                if arg_idx < args.len() {
                                    self.set_value(&param_name, args[arg_idx].clone());
                                }
                                arg_idx += 1;
                            }
                            bind_pc += 1;
                        } else {
                            break;
                        }
                    }

                    self.pc = func_pc;
                } else {
                    return Err(CompileError::RuntimeError {
                        message: format!("Undefined function: {}", func_name),
                    });
                }
            }
            _ => {
                self.pc += 1;
            }
        }

        Ok(())
    }

    fn binop(&self, op: &IrOp, a: RuntimeValue, b: RuntimeValue) -> Result<RuntimeValue> {
        match (op, a, b) {
            (IrOp::Add, RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                Ok(RuntimeValue::Int(x + y))
            }
            (IrOp::Add, RuntimeValue::Float(x), RuntimeValue::Float(y)) => {
                Ok(RuntimeValue::Float(x + y))
            }
            (IrOp::Add, RuntimeValue::Int(x), RuntimeValue::Float(y)) => {
                Ok(RuntimeValue::Float(x as f64 + y))
            }
            (IrOp::Add, RuntimeValue::Float(x), RuntimeValue::Int(y)) => {
                Ok(RuntimeValue::Float(x + y as f64))
            }
            (IrOp::Sub, RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                Ok(RuntimeValue::Int(x - y))
            }
            (IrOp::Sub, RuntimeValue::Float(x), RuntimeValue::Float(y)) => {
                Ok(RuntimeValue::Float(x - y))
            }
            (IrOp::Mul, RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                Ok(RuntimeValue::Int(x * y))
            }
            (IrOp::Mul, RuntimeValue::Float(x), RuntimeValue::Float(y)) => {
                Ok(RuntimeValue::Float(x * y))
            }
            (IrOp::Div, RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                if y == 0 {
                    Err(CompileError::RuntimeError {
                        message: "Division by zero".to_string(),
                    })
                } else {
                    Ok(RuntimeValue::Int(x / y))
                }
            }
            (IrOp::Div, RuntimeValue::Float(x), RuntimeValue::Float(y)) => {
                if y == 0.0 {
                    Err(CompileError::RuntimeError {
                        message: "Division by zero".to_string(),
                    })
                } else {
                    Ok(RuntimeValue::Float(x / y))
                }
            }
            (IrOp::Mod, RuntimeValue::Int(x), RuntimeValue::Int(y)) => {
                if y == 0 {
                    Err(CompileError::RuntimeError {
                        message: "Modulo by zero".to_string(),
                    })
                } else {
                    Ok(RuntimeValue::Int(x % y))
                }
            }
            _ => Err(CompileError::RuntimeError {
                message: format!("Type mismatch in binary operation"),
            }),
        }
    }

    fn compare(&self, op: &IrOp, a: RuntimeValue, b: RuntimeValue) -> Result<RuntimeValue> {
        let result = match (op, a, b) {
            (IrOp::Eq, RuntimeValue::Int(x), RuntimeValue::Int(y)) => x == y,
            (IrOp::Ne, RuntimeValue::Int(x), RuntimeValue::Int(y)) => x != y,
            (IrOp::Lt, RuntimeValue::Int(x), RuntimeValue::Int(y)) => x < y,
            (IrOp::Gt, RuntimeValue::Int(x), RuntimeValue::Int(y)) => x > y,
            (IrOp::Le, RuntimeValue::Int(x), RuntimeValue::Int(y)) => x <= y,
            (IrOp::Ge, RuntimeValue::Int(x), RuntimeValue::Int(y)) => x >= y,
            (IrOp::Eq, RuntimeValue::Float(x), RuntimeValue::Float(y)) => x == y,
            (IrOp::Ne, RuntimeValue::Float(x), RuntimeValue::Float(y)) => x != y,
            (IrOp::Lt, RuntimeValue::Float(x), RuntimeValue::Float(y)) => x < y,
            (IrOp::Gt, RuntimeValue::Float(x), RuntimeValue::Float(y)) => x > y,
            (IrOp::Le, RuntimeValue::Float(x), RuntimeValue::Float(y)) => x <= y,
            (IrOp::Ge, RuntimeValue::Float(x), RuntimeValue::Float(y)) => x >= y,
            _ => {
                return Err(CompileError::RuntimeError {
                    message: format!("Type mismatch in comparison"),
                });
            }
        };
        Ok(RuntimeValue::Int(if result { 1 } else { 0 }))
    }

    pub fn get_trace(&self) -> &[TraceStep] {
        &self.trace
    }

    pub fn get_output(&self) -> &[String] {
        &self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Instruction;

    #[test]
    fn test_simple_interpreter() {
        let program = IrProgram {
            instructions: vec![
                Instruction::new(IrOp::FuncBegin, Some(Value::Var("main".to_string())), None, None),
                Instruction::new(
                    IrOp::Assign,
                    Some(Value::IntConst(10)),
                    None,
                    Some(Value::Var("x".to_string())),
                ),
                Instruction::new(
                    IrOp::Assign,
                    Some(Value::IntConst(20)),
                    None,
                    Some(Value::Var("y".to_string())),
                ),
                Instruction::new(
                    IrOp::Add,
                    Some(Value::Var("x".to_string())),
                    Some(Value::Var("y".to_string())),
                    Some(Value::Temp(0)),
                ),
                Instruction::new(
                    IrOp::Assign,
                    Some(Value::Temp(0)),
                    None,
                    Some(Value::Var("z".to_string())),
                ),
                Instruction::new(IrOp::Print, Some(Value::Var("z".to_string())), None, None),
                Instruction::new(IrOp::Return, None, None, None),
                Instruction::new(IrOp::FuncEnd, Some(Value::Var("main".to_string())), None, None),
            ],
            globals: vec![],
        };

        let mut interp = Interpreter::new(program);
        let output = interp.run().unwrap();
        assert_eq!(output, vec!["30"]);
    }
}
