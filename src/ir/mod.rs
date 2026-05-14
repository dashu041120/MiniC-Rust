pub mod gen;
pub mod optimize;
pub mod dag;
pub mod llvm;

use serde::{Deserialize, Serialize};
use std::fmt;

/// IR Value - can be a variable, temporary, or constant
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Var(String),
    Temp(usize),
    IntConst(i64),
    FloatConst(f64),
    StringConst(String),
    Label(String),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Var(name) => write!(f, "{}", name),
            Value::Temp(id) => write!(f, "t{}", id),
            Value::IntConst(n) => write!(f, "{}", n),
            Value::FloatConst(n) => write!(f, "{}", n),
            Value::StringConst(s) => write!(f, "\"{}\"", s),
            Value::Label(name) => write!(f, "{}", name),
        }
    }
}

/// IR Operators
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrOp {
    // Arithmetic
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,

    // Comparison
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,

    // Logical
    And,
    Or,
    Not,

    // Control flow
    Label,
    Jump,
    CJump, // conditional jump

    // Memory
    Assign,
    Load,
    Store,

    // Function
    Call,
    Return,
    Param,
    FuncBegin,
    FuncEnd,

    // I/O
    Print,
    Input,
}

impl fmt::Display for IrOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IrOp::Add => write!(f, "ADD"),
            IrOp::Sub => write!(f, "SUB"),
            IrOp::Mul => write!(f, "MUL"),
            IrOp::Div => write!(f, "DIV"),
            IrOp::Mod => write!(f, "MOD"),
            IrOp::Neg => write!(f, "NEG"),
            IrOp::Eq => write!(f, "EQ"),
            IrOp::Ne => write!(f, "NE"),
            IrOp::Lt => write!(f, "LT"),
            IrOp::Gt => write!(f, "GT"),
            IrOp::Le => write!(f, "LE"),
            IrOp::Ge => write!(f, "GE"),
            IrOp::And => write!(f, "AND"),
            IrOp::Or => write!(f, "OR"),
            IrOp::Not => write!(f, "NOT"),
            IrOp::Label => write!(f, "LABEL"),
            IrOp::Jump => write!(f, "JUMP"),
            IrOp::CJump => write!(f, "CJUMP"),
            IrOp::Assign => write!(f, "ASSIGN"),
            IrOp::Load => write!(f, "LOAD"),
            IrOp::Store => write!(f, "STORE"),
            IrOp::Call => write!(f, "CALL"),
            IrOp::Return => write!(f, "RETURN"),
            IrOp::Param => write!(f, "PARAM"),
            IrOp::FuncBegin => write!(f, "FUNC_BEGIN"),
            IrOp::FuncEnd => write!(f, "FUNC_END"),
            IrOp::Print => write!(f, "PRINT"),
            IrOp::Input => write!(f, "INPUT"),
        }
    }
}

/// A single IR instruction (three-address code)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instruction {
    pub op: IrOp,
    pub arg1: Option<Value>,
    pub arg2: Option<Value>,
    pub result: Option<Value>,
}

impl Instruction {
    pub fn new(op: IrOp, arg1: Option<Value>, arg2: Option<Value>, result: Option<Value>) -> Self {
        Self { op, arg1, arg2, result }
    }

    /// Format as quadruple: (op, arg1, arg2, result)
    pub fn to_quadruple(&self) -> String {
        let a1 = self.arg1.as_ref().map(|v| v.to_string()).unwrap_or("_".to_string());
        let a2 = self.arg2.as_ref().map(|v| v.to_string()).unwrap_or("_".to_string());
        let res = self.result.as_ref().map(|v| v.to_string()).unwrap_or("_".to_string());
        format!("({}, {}, {}, {})", self.op, a1, a2, res)
    }
}

impl fmt::Display for Instruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.op {
            IrOp::Label => {
                write!(f, "{}:", self.arg1.as_ref().unwrap())
            }
            IrOp::Jump => {
                write!(f, "  goto {}", self.arg1.as_ref().unwrap())
            }
            IrOp::CJump => {
                write!(
                    f,
                    "  if {} goto {} else goto {}",
                    self.arg1.as_ref().unwrap(),
                    self.arg2.as_ref().unwrap(),
                    self.result.as_ref().unwrap()
                )
            }
            IrOp::FuncBegin => {
                write!(f, "function {}:", self.arg1.as_ref().unwrap())
            }
            IrOp::FuncEnd => {
                write!(f, "end function {}", self.arg1.as_ref().unwrap())
            }
            IrOp::Return => {
                if let Some(val) = &self.arg1 {
                    write!(f, "  return {}", val)
                } else {
                    write!(f, "  return")
                }
            }
            IrOp::Param => {
                write!(f, "  param {}", self.arg1.as_ref().unwrap())
            }
            IrOp::Call => {
                let n_args = self.arg2.as_ref().unwrap();
                let result = self.result.as_ref().unwrap();
                write!(f, "  {} = call {}, {}", result, self.arg1.as_ref().unwrap(), n_args)
            }
            IrOp::Print => {
                write!(f, "  print {}", self.arg1.as_ref().unwrap())
            }
            IrOp::Assign => {
                write!(
                    f,
                    "  {} = {}",
                    self.result.as_ref().unwrap(),
                    self.arg1.as_ref().unwrap()
                )
            }
            _ => {
                // General form: result = arg1 op arg2
                if let Some(result) = &self.result {
                    if let Some(arg2) = &self.arg2 {
                        write!(
                            f,
                            "  {} = {} {} {}",
                            result,
                            self.arg1.as_ref().unwrap(),
                            self.op,
                            arg2
                        )
                    } else if let Some(arg1) = &self.arg1 {
                        write!(f, "  {} = {} {}", result, self.op, arg1)
                    } else {
                        write!(f, "  {} = {}", result, self.op)
                    }
                } else {
                    write!(f, "  {}", self.op)
                }
            }
        }
    }
}

/// A complete IR program
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrProgram {
    pub instructions: Vec<Instruction>,
    pub globals: Vec<String>,
}

impl IrProgram {
    pub fn new() -> Self {
        Self {
            instructions: Vec::new(),
            globals: Vec::new(),
        }
    }

    /// Format as human-readable three-address code
    pub fn display_tac(&self) -> String {
        let mut out = String::new();
        for (i, inst) in self.instructions.iter().enumerate() {
            match &inst.op {
                IrOp::Label | IrOp::FuncBegin | IrOp::FuncEnd => {
                    out.push_str(&format!("{}\n", inst));
                }
                _ => {
                    out.push_str(&format!("{:4}: {}\n", i, inst));
                }
            }
        }
        out
    }

    /// Format as quadruples in standard textbook format: (0) (OP, arg1, arg2, result)
    pub fn display_quadruples(&self) -> String {
        let mut out = String::new();
        for (i, inst) in self.instructions.iter().enumerate() {
            out.push_str(&format!("({}) {}\n", i, inst.to_quadruple()));
        }
        out
    }
}

impl fmt::Display for IrProgram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_tac())
    }
}
