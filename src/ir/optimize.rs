use crate::ir::{Instruction, IrOp, IrProgram, Value};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A basic block in the IR
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BasicBlock {
    pub label: String,
    pub instructions: Vec<Instruction>,
    pub predecessors: Vec<String>,
    pub successors: Vec<String>,
}

impl BasicBlock {
    pub fn new(label: String) -> Self {
        Self {
            label,
            instructions: Vec::new(),
            predecessors: Vec::new(),
            successors: Vec::new(),
        }
    }
}

/// Control Flow Graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cfg {
    pub blocks: HashMap<String, BasicBlock>,
    pub entry: String,
}

impl Cfg {
    pub fn new() -> Self {
        Self {
            blocks: HashMap::new(),
            entry: String::new(),
        }
    }

    /// Convert IR program to CFG with basic blocks
    pub fn from_ir(program: &IrProgram) -> Self {
        let mut cfg = Cfg::new();
        let mut current_label = "entry".to_string();
        let mut current_block = BasicBlock::new(current_label.clone());

        for inst in &program.instructions {
            match &inst.op {
                IrOp::FuncBegin => {
                    let func_name = inst.arg1.as_ref().unwrap().to_string();
                    current_label = format!("{}_entry", func_name);
                    current_block = BasicBlock::new(current_label.clone());
                    cfg.entry = current_label.clone();
                }
                IrOp::FuncEnd => {
                    if !current_block.instructions.is_empty() {
                        cfg.blocks.insert(current_label.clone(), current_block.clone());
                        current_block = BasicBlock::new(String::new());
                    }
                }
                IrOp::Label => {
                    let label = inst.arg1.as_ref().unwrap().to_string();
                    if !current_block.instructions.is_empty() {
                        current_block.successors.push(label.clone());
                        cfg.blocks.insert(current_label.clone(), current_block.clone());
                    }
                    current_label = label;
                    current_block = BasicBlock::new(current_label.clone());
                    current_block.predecessors.push(cfg.blocks.len().to_string());
                }
                IrOp::Jump => {
                    let target = inst.arg1.as_ref().unwrap().to_string();
                    current_block.instructions.push(inst.clone());
                    current_block.successors.push(target.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    current_label = format!("after_jump_{}", cfg.blocks.len());
                    current_block = BasicBlock::new(current_label.clone());
                }
                IrOp::CJump => {
                    let false_target = inst.result.as_ref().unwrap().to_string();
                    current_block.instructions.push(inst.clone());
                    current_block.successors.push(false_target.clone());
                    let fall_label = format!("fall_{}", cfg.blocks.len());
                    current_block.successors.push(fall_label.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    current_label = fall_label;
                    current_block = BasicBlock::new(current_label.clone());
                    current_block.predecessors.push(cfg.blocks.len().to_string());
                }
                IrOp::Return => {
                    current_block.instructions.push(inst.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    current_label = format!("after_ret_{}", cfg.blocks.len());
                    current_block = BasicBlock::new(current_label.clone());
                }
                _ => {
                    current_block.instructions.push(inst.clone());
                }
            }
        }

        if !current_block.instructions.is_empty() {
            cfg.blocks.insert(current_label, current_block);
        }

        // Fix predecessor edges
        let edges: Vec<(String, String)> = cfg
            .blocks
            .iter()
            .flat_map(|(name, block)| {
                block
                    .successors
                    .iter()
                    .map(move |succ| (name.clone(), succ.clone()))
            })
            .collect();

        for (from, to) in edges {
            if let Some(target_block) = cfg.blocks.get_mut(&to) {
                if !target_block.predecessors.contains(&from) {
                    target_block.predecessors.push(from);
                }
            }
        }

        cfg
    }

    /// Display CFG in DOT format for Graphviz
    pub fn to_dot(&self) -> String {
        let mut dot = String::from("digraph CFG {\n");
        dot.push_str("  node [shape=box];\n");

        for (name, block) in &self.blocks {
            let label = block
                .instructions
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join("\\l");
            dot.push_str(&format!("  \"{}\" [label=\"{}:\\l{}\"];\n", name, name, label));
        }

        for (name, block) in &self.blocks {
            for succ in &block.successors {
                dot.push_str(&format!("  \"{}\" -> \"{}\";\n", name, succ));
            }
        }

        dot.push_str("}\n");
        dot
    }
}

/// Simple constant folding optimization
pub fn constant_fold(program: &mut IrProgram) {
    let mut changed = true;
    while changed {
        changed = false;
        for inst in &mut program.instructions {
            if let (Some(Value::IntConst(a)), Some(Value::IntConst(b))) = (&inst.arg1, &inst.arg2) {
                let result = match &inst.op {
                    IrOp::Add => Some(a + b),
                    IrOp::Sub => Some(a - b),
                    IrOp::Mul => Some(a * b),
                    IrOp::Div => {
                        if *b != 0 {
                            Some(a / b)
                        } else {
                            None
                        }
                    }
                    IrOp::Mod => {
                        if *b != 0 {
                            Some(a % b)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(val) = result {
                    inst.arg1 = Some(Value::IntConst(val));
                    inst.arg2 = None;
                    inst.op = IrOp::Assign;
                    changed = true;
                }
            }
        }
    }
}

/// Algebraic simplification
pub fn algebraic_simplify(program: &mut IrProgram) {
    for inst in &mut program.instructions {
        match &inst.op {
            // x + 0 = x
            IrOp::Add => {
                if inst.arg2 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                } else if inst.arg1 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg1 = inst.arg2.take();
                }
            }
            // x * 1 = x
            IrOp::Mul => {
                if inst.arg2 == Some(Value::IntConst(1)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                } else if inst.arg1 == Some(Value::IntConst(1)) {
                    inst.op = IrOp::Assign;
                    inst.arg1 = inst.arg2.take();
                }
                // x * 0 = 0
                if inst.arg2 == Some(Value::IntConst(0)) || inst.arg1 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg1 = Some(Value::IntConst(0));
                    inst.arg2 = None;
                }
            }
            // x - 0 = x
            IrOp::Sub => {
                if inst.arg2 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                }
            }
            // x / 1 = x
            IrOp::Div => {
                if inst.arg2 == Some(Value::IntConst(1)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                }
            }
            _ => {}
        }
    }
}
