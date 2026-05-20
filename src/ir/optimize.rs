use crate::ir::{Instruction, IrOp, IrProgram, Value};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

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
                        // The new block's predecessor is the previous block
                        current_label = label;
                        current_block = BasicBlock::new(current_label.clone());
                        let prev_label = cfg.blocks.keys().last().cloned().unwrap_or_default();
                        if !prev_label.is_empty() {
                            current_block.predecessors.push(prev_label);
                        }
                    } else {
                        current_label = label;
                        current_block = BasicBlock::new(current_label.clone());
                    }
                }
                IrOp::Jump => {
                    let target = inst.arg1.as_ref().unwrap().to_string();
                    current_block.instructions.push(inst.clone());
                    current_block.successors.push(target.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    let fall_label = format!("after_jump_{}", cfg.blocks.len());
                    current_label = fall_label;
                    current_block = BasicBlock::new(current_label.clone());
                }
                IrOp::CJump => {
                    let true_target = inst.arg2.as_ref().unwrap().to_string();
                    let false_target = inst.result.as_ref().unwrap().to_string();
                    current_block.instructions.push(inst.clone());
                    current_block.successors.push(true_target.clone());
                    current_block.successors.push(false_target.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    let fall_label = format!("fall_{}", cfg.blocks.len());
                    current_label = fall_label;
                    current_block = BasicBlock::new(current_label.clone());
                }
                IrOp::Return => {
                    current_block.instructions.push(inst.clone());
                    cfg.blocks.insert(current_label.clone(), current_block.clone());
                    let after_label = format!("after_ret_{}", cfg.blocks.len());
                    current_label = after_label;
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

    /// Rename all blocks to b1, b2, b3... format
    pub fn rename_blocks(&mut self) {
        // Collect all block names in a deterministic order
        let mut old_names: Vec<String> = self.blocks.keys().cloned().collect();
        old_names.sort();

        // Create mapping: old_name -> new_name (b1, b2, ...)
        let mut name_map: HashMap<String, String> = HashMap::new();
        for (i, old_name) in old_names.iter().enumerate() {
            name_map.insert(old_name.clone(), format!("b{}", i + 1));
        }

        // Create new blocks with renamed labels
        let mut new_blocks: HashMap<String, BasicBlock> = HashMap::new();
        for (old_name, block) in &self.blocks {
            let new_name = name_map.get(old_name).unwrap_or(old_name).clone();
            let mut new_block = BasicBlock::new(new_name.clone());
            new_block.instructions = block.instructions.clone();
            // Update label references in instructions
            for inst in &mut new_block.instructions {
                if inst.op == IrOp::Label {
                    if let Some(Value::Label(ref label)) = inst.arg1 {
                        if let Some(new_label) = name_map.get(label) {
                            inst.arg1 = Some(Value::Label(new_label.clone()));
                        }
                    }
                }
                if inst.op == IrOp::Jump {
                    if let Some(Value::Label(ref label)) = inst.arg1 {
                        if let Some(new_label) = name_map.get(label) {
                            inst.arg1 = Some(Value::Label(new_label.clone()));
                        }
                    }
                }
                if inst.op == IrOp::CJump {
                    if let Some(Value::Label(ref label)) = inst.arg2 {
                        if let Some(new_label) = name_map.get(label) {
                            inst.arg2 = Some(Value::Label(new_label.clone()));
                        }
                    }
                    if let Some(Value::Label(ref label)) = inst.result {
                        if let Some(new_label) = name_map.get(label) {
                            inst.result = Some(Value::Label(new_label.clone()));
                        }
                    }
                }
            }
            // Update predecessors and successors
            new_block.predecessors = block.predecessors.iter()
                .map(|p| name_map.get(p).unwrap_or(p).clone())
                .collect();
            new_block.successors = block.successors.iter()
                .map(|s| name_map.get(s).unwrap_or(s).clone())
                .collect();
            new_blocks.insert(new_name, new_block);
        }

        self.blocks = new_blocks;
        if let Some(new_entry) = name_map.get(&self.entry) {
            self.entry = new_entry.clone();
        }
    }

    /// Display CFG in DOT format for Graphviz
    pub fn to_dot(&self) -> String {
        let mut dot = String::from("digraph CFG {\n");
        dot.push_str("  bgcolor=\"#0f172a\";\n");
        dot.push_str("  fontcolor=\"#e2e8f0\";\n");
        dot.push_str("  node [shape=box, style=filled, fillcolor=\"#1e293b\", color=\"#475569\", fontcolor=\"#e2e8f0\", fontname=\"JetBrains Mono\"];\n");
        dot.push_str("  edge [color=\"#64748b\", fontcolor=\"#94a3b8\", fontname=\"JetBrains Mono\"];\n");

        // Sort blocks for consistent output
        let mut blocks: Vec<_> = self.blocks.iter().collect();
        blocks.sort_by(|(name_a, _), (name_b, _)| {
            let num_a = name_a.trim_start_matches('b').parse::<usize>().unwrap_or(0);
            let num_b = name_b.trim_start_matches('b').parse::<usize>().unwrap_or(0);
            if num_a > 0 && num_b > 0 {
                num_a.cmp(&num_b)
            } else {
                name_a.cmp(name_b)
            }
        });

        let mut global_idx = 0;
        for (name, block) in &blocks {
            let mut label_parts = Vec::new();
            for inst in &block.instructions {
                label_parts.push(format!("{}: {}", global_idx, inst.to_quadruple()));
                global_idx += 1;
            }
            let label = label_parts.join("\\l");
            dot.push_str(&format!("  \"{}\" [label=\"{}:\\l{}\"];\n", name, name, label));
        }

        for (name, block) in &blocks {
            for (i, succ) in block.successors.iter().enumerate() {
                // Check if this is a CJump edge (first successor = true, second = false)
                let has_cjump = block.instructions.iter().any(|inst| inst.op == IrOp::CJump);
                let edge_label = if has_cjump {
                    if i == 0 { " [label=\"T\"]" } else { " [label=\"F\"]" }
                } else {
                    ""
                };
                dot.push_str(&format!("  \"{}\" -> \"{}\"{};\n", name, succ, edge_label));
            }
        }

        dot.push_str("}\n");
        dot
    }

    /// Display basic blocks as text
    pub fn display_blocks(&self) -> String {
        let mut out = String::new();
        let mut blocks: Vec<_> = self.blocks.iter().collect();
        blocks.sort_by(|(name_a, _), (name_b, _)| {
            let num_a = name_a.trim_start_matches('b').parse::<usize>().unwrap_or(0);
            let num_b = name_b.trim_start_matches('b').parse::<usize>().unwrap_or(0);
            if num_a > 0 && num_b > 0 {
                num_a.cmp(&num_b)
            } else {
                name_a.cmp(name_b)
            }
        });

        let mut global_idx = 0;
        for (name, block) in &blocks {
            out.push_str(&format!("{}:\n", name));
            for inst in &block.instructions {
                out.push_str(&format!("  {}:{}\n", global_idx, inst.to_quadruple()));
                global_idx += 1;
            }
            if !block.predecessors.is_empty() {
                out.push_str(&format!("  predecessors: {}\n", block.predecessors.join(", ")));
            }
            if !block.successors.is_empty() {
                out.push_str(&format!("  successors: {}\n", block.successors.join(", ")));
            }
            out.push('\n');
        }
        out
    }

    /// Find all blocks reachable from any function entry via BFS
    pub fn reachable_blocks(&self) -> HashSet<String> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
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

        let mut visited = HashSet::new();
        let mut order = Vec::new();
        let mut queue = VecDeque::new();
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
                        if *b != 0 { Some(a / b) } else { None }
                    }
                    IrOp::Mod => {
                        if *b != 0 { Some(a % b) } else { None }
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
            IrOp::Add => {
                if inst.arg2 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                } else if inst.arg1 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg1 = inst.arg2.take();
                }
            }
            IrOp::Mul => {
                if inst.arg2 == Some(Value::IntConst(1)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                } else if inst.arg1 == Some(Value::IntConst(1)) {
                    inst.op = IrOp::Assign;
                    inst.arg1 = inst.arg2.take();
                }
                if inst.arg2 == Some(Value::IntConst(0)) || inst.arg1 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg1 = Some(Value::IntConst(0));
                    inst.arg2 = None;
                }
            }
            IrOp::Sub => {
                if inst.arg2 == Some(Value::IntConst(0)) {
                    inst.op = IrOp::Assign;
                    inst.arg2 = None;
                }
            }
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
    let mut const_map: HashMap<String, i64> = HashMap::new();
    let mut assign_count: HashMap<String, usize> = HashMap::new();

    for inst in &program.instructions {
        if inst.op == IrOp::Assign {
            if let Some(dst) = &inst.result {
                *assign_count.entry(dst.to_string()).or_insert(0) += 1;
            }
        }
    }

    let param_names: HashSet<String> = program.instructions.iter()
        .filter(|i| i.op == IrOp::Param)
        .filter_map(|i| i.arg1.as_ref().map(|v| v.to_string()))
        .collect();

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

    fn substitute(val: &Value, map: &HashMap<String, i64>) -> Option<Value> {
        match val {
            Value::Var(_) | Value::Temp(_) => {
                map.get(&val.to_string()).map(|&n| Value::IntConst(n))
            }
            _ => None,
        }
    }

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
                    inst.op = IrOp::Jump;
                    inst.arg1 = Some(true_label);
                    inst.arg2 = None;
                    inst.result = None;
                } else {
                    inst.op = IrOp::Jump;
                    inst.arg1 = Some(false_label);
                    inst.arg2 = None;
                    inst.result = None;
                }
            }
        }
    }
}
