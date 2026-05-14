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
                    let true_target = inst.arg2.as_ref().unwrap().to_string();
                    let false_target = inst.result.as_ref().unwrap().to_string();
                    current_block.instructions.push(inst.clone());
                    current_block.successors.push(true_target.clone());
                    current_block.successors.push(false_target.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    // Start a fall-through block for code after the CJump
                    let fall_label = format!("fall_{}", cfg.blocks.len());
                    current_label = fall_label;
                    current_block = BasicBlock::new(current_label.clone());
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

    /// Find all blocks reachable from any function entry via BFS
    pub fn reachable_blocks(&self) -> HashSet<String> {
        let mut visited = HashSet::new();
        let mut queue = std::collections::VecDeque::new();
        // Start BFS from all function entry blocks (called via Call, not Jump)
        for label in self.blocks.keys() {
            if label.ends_with("_entry") {
                visited.insert(label.clone());
                queue.push_back(label.clone());
            }
        }
        while let Some(label) = queue.pop_front() {
            if let Some(block) = self.blocks.get(&label) {
                for succ in &block.successors {
                    if !visited.contains(succ) && self.blocks.contains_key(succ) {
                        visited.insert(succ.clone());
                        queue.push_back(succ.clone());
                    }
                }
            }
        }
        visited
    }

    /// Remove unreachable blocks from the CFG
    pub fn eliminate_dead_blocks(&mut self) {
        let reachable = self.reachable_blocks();
        let dead: Vec<String> = self
            .blocks
            .keys()
            .filter(|k| !reachable.contains(*k))
            .cloned()
            .collect();
        for label in &dead {
            self.blocks.remove(label);
        }
        // Clean up references to dead blocks in surviving blocks
        for block in self.blocks.values_mut() {
            block.predecessors.retain(|p| !dead.contains(p));
            block.successors.retain(|s| !dead.contains(s));
        }
    }

    /// Reconstruct IR program from CFG
    pub fn to_ir(&self) -> IrProgram {
        let mut program = IrProgram::new();
        if self.entry.is_empty() {
            return program;
        }

        // Topological order: BFS from entry
        let mut visited = HashSet::new();
        let mut order = Vec::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(self.entry.clone());
        visited.insert(self.entry.clone());
        while let Some(label) = queue.pop_front() {
            order.push(label.clone());
            if let Some(block) = self.blocks.get(&label) {
                for succ in &block.successors {
                    if !visited.contains(succ) && self.blocks.contains_key(succ) {
                        visited.insert(succ.clone());
                        queue.push_back(succ.clone());
                    }
                }
            }
        }

        for label in &order {
            if let Some(block) = self.blocks.get(label) {
                // Emit Label for non-entry blocks
                if label != &self.entry {
                    program.instructions.push(Instruction::new(
                        IrOp::Label,
                        Some(Value::Label(label.clone())),
                        None,
                        None,
                    ));
                }
                for inst in &block.instructions {
                    program.instructions.push(inst.clone());
                }
            }
        }

        program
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

/// Constant folding for comparison operations
/// When both operands are IntConst, compute the result directly
pub fn constant_fold_cmp(program: &mut IrProgram) {
    for inst in &mut program.instructions {
        if let (Some(Value::IntConst(a)), Some(Value::IntConst(b))) = (&inst.arg1, &inst.arg2) {
            let result = match &inst.op {
                IrOp::Eq => Some(if a == b { 1 } else { 0 }),
                IrOp::Ne => Some(if a != b { 1 } else { 0 }),
                IrOp::Lt => Some(if a < b { 1 } else { 0 }),
                IrOp::Gt => Some(if a > b { 1 } else { 0 }),
                IrOp::Le => Some(if a <= b { 1 } else { 0 }),
                IrOp::Ge => Some(if a >= b { 1 } else { 0 }),
                _ => None,
            };
            if let Some(val) = result {
                inst.arg1 = Some(Value::IntConst(val));
                inst.arg2 = None;
                inst.op = IrOp::Assign;
            }
        }
    }
}

/// Propagate single-assignment constants to their uses
pub fn propagate_constants(program: &mut IrProgram) {
    // Use string key for HashMap since Value doesn't implement Hash/Eq
    let mut const_map: HashMap<String, i64> = HashMap::new();
    let mut assign_count: HashMap<String, usize> = HashMap::new();

    // Count assignments per destination (only Assign, not Param)
    for inst in &program.instructions {
        if inst.op == IrOp::Assign {
            if let Some(dst) = &inst.result {
                *assign_count.entry(dst.to_string()).or_insert(0) += 1;
            }
        }
    }

    // Collect names that are used as Param targets (function parameters)
    let param_names: HashSet<String> = program.instructions.iter()
        .filter(|i| i.op == IrOp::Param)
        .filter_map(|i| i.arg1.as_ref().map(|v| v.to_string()))
        .collect();

    // Collect constant assignments with exactly one assignment, excluding params
    for inst in &program.instructions {
        if inst.op == IrOp::Assign {
            if let (Some(Value::IntConst(n)), Some(dst)) = (&inst.arg1, &inst.result) {
                let key = dst.to_string();
                if !param_names.contains(&key)
                    && assign_count.get(&key).copied().unwrap_or(0) == 1
                {
                    const_map.insert(key, *n);
                }
            }
        }
    }

    // Helper to substitute a value
    fn substitute(val: &Value, map: &HashMap<String, i64>) -> Option<Value> {
        match val {
            Value::Var(_) | Value::Temp(_) => {
                map.get(&val.to_string()).map(|&n| Value::IntConst(n))
            }
            _ => None,
        }
    }

    // Substitute constant values in arg1 and arg2 of all instructions
    for inst in &mut program.instructions {
        if let Some(arg1) = &inst.arg1 {
            if let Some(new_val) = substitute(arg1, &const_map) {
                inst.arg1 = Some(new_val);
            }
        }
        if let Some(arg2) = &inst.arg2 {
            if let Some(new_val) = substitute(arg2, &const_map) {
                inst.arg2 = Some(new_val);
            }
        }
    }
}

/// Branch folding: convert CJump with constant condition to unconditional Jump
pub fn branch_fold(program: &mut IrProgram) {
    for inst in &mut program.instructions {
        if inst.op == IrOp::CJump {
            if let Some(Value::IntConst(cond)) = &inst.arg1 {
                let true_label = inst.arg2.clone().unwrap();
                let false_label = inst.result.clone().unwrap();
                if *cond != 0 {
                    // condition is always true -> jump to true branch
                    inst.op = IrOp::Jump;
                    inst.arg1 = Some(true_label);
                    inst.arg2 = None;
                    inst.result = None;
                } else {
                    // condition is always false -> jump to false branch
                    inst.op = IrOp::Jump;
                    inst.arg1 = Some(false_label);
                    inst.arg2 = None;
                    inst.result = None;
                }
            }
        }
    }
}
