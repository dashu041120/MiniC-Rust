use crate::ir::{Instruction, IrOp, Value};
use crate::ir::optimize::{BasicBlock, Cfg};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum DagNodeData {
    Leaf(String),
    Op(String, usize, usize),
}

#[derive(Debug, Clone)]
pub struct DagNode {
    pub id: usize,
    pub data: DagNodeData,
    pub labels: Vec<String>,
}

pub struct Dag {
    pub nodes: Vec<DagNode>,
    value_map: HashMap<DagNodeData, usize>,
    var_map: HashMap<String, usize>,
}

impl Dag {
    pub fn new() -> Self {
        Self { nodes: Vec::new(), value_map: HashMap::new(), var_map: HashMap::new() }
    }

    fn get_leaf(&mut self, val: &Value) -> usize {
        let name = val.to_string();
        let data = DagNodeData::Leaf(name.clone());
        // Check if this exact leaf value already exists
        if let Some(&id) = self.value_map.get(&data) {
            return id;
        }
        // Check if a variable with this name is already mapped
        if let Some(&id) = self.var_map.get(&name) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(DagNode { id, data: data.clone(), labels: vec![name.clone()] });
        self.value_map.insert(data, id);
        self.var_map.insert(name, id);
        id
    }

    pub fn build(block: &BasicBlock) -> Self {
        let mut dag = Dag::new();
        for inst in &block.instructions {
            match &inst.op {
                IrOp::Assign => {
                    if let (Some(arg1), Some(res)) = (&inst.arg1, &inst.result) {
                        let src_id = dag.get_leaf(arg1);
                        let res_name = res.to_string();
                        // Remove label from old node
                        if let Some(&old_id) = dag.var_map.get(&res_name) {
                            dag.nodes[old_id].labels.retain(|l| l != &res_name);
                        }
                        dag.nodes[src_id].labels.push(res_name.clone());
                        dag.var_map.insert(res_name, src_id);
                    }
                }
                IrOp::Add | IrOp::Sub | IrOp::Mul | IrOp::Div | IrOp::Mod |
                IrOp::Eq | IrOp::Ne | IrOp::Lt | IrOp::Gt | IrOp::Le | IrOp::Ge => {
                    if let (Some(arg1), Some(arg2), Some(res)) = (&inst.arg1, &inst.arg2, &inst.result) {
                        let id1 = dag.get_leaf(arg1);
                        let id2 = dag.get_leaf(arg2);
                        let op_str = inst.op.to_string();
                        let res_name = res.to_string();

                        let data = DagNodeData::Op(op_str, id1, id2);
                        let id = if let Some(&existing_id) = dag.value_map.get(&data) {
                            existing_id // CSE: Common Subexpression Elimination
                        } else {
                            let new_id = dag.nodes.len();
                            dag.nodes.push(DagNode { id: new_id, data: data.clone(), labels: vec![] });
                            dag.value_map.insert(data, new_id);
                            new_id
                        };

                        // Remove label from old node
                        if let Some(&old_id) = dag.var_map.get(&res_name) {
                            dag.nodes[old_id].labels.retain(|l| l != &res_name);
                        }
                        dag.nodes[id].labels.push(res_name.clone());
                        dag.var_map.insert(res_name, id);
                    }
                }
                _ => {}
            }
        }
        dag
    }

    /// Extract optimized instructions from the DAG in topological order
    pub fn to_instructions(&self) -> Vec<Instruction> {
        let mut instructions = Vec::new();
        let mut emitted = HashSet::new();

        // Compute in-degree for topological sort
        let mut in_degree = vec![0usize; self.nodes.len()];
        for node in &self.nodes {
            if let DagNodeData::Op(_, left, right) = &node.data {
                in_degree[*left] += 1;
                in_degree[*right] += 1;
            }
        }

        // BFS topological order
        let mut queue: VecDeque<usize> = VecDeque::new();
        for (i, deg) in in_degree.iter().enumerate() {
            if *deg == 0 {
                queue.push_back(i);
            }
        }

        let mut topo_order = Vec::new();
        while let Some(nid) = queue.pop_front() {
            topo_order.push(nid);
            if let DagNodeData::Op(_, left, right) = &self.nodes[nid].data {
                in_degree[*left] -= 1;
                in_degree[*right] -= 1;
                if in_degree[*left] == 0 { queue.push_back(*left); }
                if in_degree[*right] == 0 { queue.push_back(*right); }
            }
        }

        // Helper: get the canonical display name for a node
        let get_node_name = |node: &DagNode| -> String {
            if let Some(label) = node.labels.first() {
                label.clone()
            } else {
                match &node.data {
                    DagNodeData::Leaf(v) => v.clone(),
                    DagNodeData::Op(op, _, _) => format!("_tmp_{}", op),
                }
            }
        };

        // Emit instructions in topological order
        for &nid in &topo_order {
            let node = &self.nodes[nid];
            match &node.data {
                DagNodeData::Leaf(_) => {
                    // Leaf nodes don't generate instructions themselves,
                    // but if a leaf has multiple labels, we may need copy assignments
                    if node.labels.len() > 1 {
                        let src = &node.labels[0];
                        for i in 1..node.labels.len() {
                            let dst = &node.labels[i];
                            if dst != src {
                                instructions.push(Instruction::new(
                                    IrOp::Assign,
                                    Some(Value::Var(src.clone())),
                                    None,
                                    Some(Value::Var(dst.clone())),
                                ));
                            }
                        }
                    }
                }
                DagNodeData::Op(op_str, left_id, right_id) => {
                    let left_node = &self.nodes[*left_id];
                    let right_node = &self.nodes[*right_id];
                    let left_name = get_node_name(left_node);
                    let right_name = get_node_name(right_node);

                    let op = match op_str.as_str() {
                        "ADD" => IrOp::Add,
                        "SUB" => IrOp::Sub,
                        "MUL" => IrOp::Mul,
                        "DIV" => IrOp::Div,
                        "MOD" => IrOp::Mod,
                        "EQ" => IrOp::Eq,
                        "NE" => IrOp::Ne,
                        "LT" => IrOp::Lt,
                        "GT" => IrOp::Gt,
                        "LE" => IrOp::Le,
                        "GE" => IrOp::Ge,
                        _ => IrOp::Add,
                    };

                    // Parse arg values
                    let arg1 = if let Ok(n) = left_name.parse::<i64>() {
                        Value::IntConst(n)
                    } else {
                        Value::Var(left_name.clone())
                    };
                    let arg2 = if let Ok(n) = right_name.parse::<i64>() {
                        Value::IntConst(n)
                    } else {
                        Value::Var(right_name.clone())
                    };

                    if node.labels.is_empty() {
                        // No variable assigned to this result - still emit with a temp
                        let result_name = get_node_name(node);
                        instructions.push(Instruction::new(
                            op,
                            Some(arg1),
                            Some(arg2),
                            Some(Value::Var(result_name)),
                        ));
                    } else {
                        // First label is the primary result
                        let primary = &node.labels[0];
                        instructions.push(Instruction::new(
                            op,
                            Some(arg1.clone()),
                            Some(arg2.clone()),
                            Some(Value::Var(primary.clone())),
                        ));
                        // Additional labels need copy assignments
                        for i in 1..node.labels.len() {
                            let dst = &node.labels[i];
                            if dst != primary {
                                instructions.push(Instruction::new(
                                    IrOp::Assign,
                                    Some(Value::Var(primary.clone())),
                                    None,
                                    Some(Value::Var(dst.clone())),
                                ));
                            }
                        }
                    }
                }
            }
            emitted.insert(nid);
        }

        instructions
    }

    /// Generate DOT format for this DAG
    pub fn to_dot(&self, block_name: &str) -> String {
        let mut dot = String::new();
        dot.push_str(&format!("subgraph \"cluster_{}\" {{\n", block_name));
        dot.push_str(&format!("  label=\"{} 的 DAG\";\n", block_name));
        dot.push_str("  style=filled;\n");
        dot.push_str("  color=\"#2d3748\";\n");
        dot.push_str("  fillcolor=\"#1a202c\";\n");
        dot.push_str("  fontcolor=\"#e2e8f0\";\n");

        for node in &self.nodes {
            let label_str = if node.labels.is_empty() {
                "".to_string()
            } else {
                format!("\\n[{}]", node.labels.join(", "))
            };
            let node_id = format!("{}_{}", block_name, node.id);
            match &node.data {
                DagNodeData::Leaf(val) => {
                    dot.push_str(&format!(
                        "  \"{}\" [label=\"{}{}\", shape=box, style=filled, fillcolor=\"#2d3748\", fontcolor=\"#e2e8f0\"];\n",
                        node_id, val, label_str
                    ));
                }
                DagNodeData::Op(op, left, right) => {
                    // Use a shorter op symbol for display
                    let display_op = match op.as_str() {
                        "ADD" => "+",
                        "SUB" => "-",
                        "MUL" => "*",
                        "DIV" => "/",
                        "MOD" => "%",
                        "EQ" => "==",
                        "NE" => "!=",
                        "LT" => "<",
                        "GT" => ">",
                        "LE" => "<=",
                        "GE" => ">=",
                        other => other,
                    };
                    dot.push_str(&format!(
                        "  \"{}\" [label=\"{}{}\", shape=ellipse, style=filled, fillcolor=\"#4a5568\", fontcolor=\"#e2e8f0\", penwidth=2];\n",
                        node_id, display_op, label_str
                    ));
                    dot.push_str(&format!("  \"{}\" -> \"{}_{}\";\n", node_id, block_name, left));
                    dot.push_str(&format!("  \"{}\" -> \"{}_{}\";\n", node_id, block_name, right));
                }
            }
        }
        dot.push_str("}\n");
        dot
    }
}

/// Generate DOT for all DAGs (one per basic block)
pub fn generate_dags_dot(cfg: &Cfg) -> String {
    let mut dot = String::from("digraph DAGs {\n  node [shape=box];\n");
    dot.push_str("  bgcolor=\"#0f172a\";\n");
    dot.push_str("  fontcolor=\"#e2e8f0\";\n");
    // Sort blocks by name for consistent output
    let mut blocks: Vec<_> = cfg.blocks.iter().collect();
    blocks.sort_by_key(|(name, _)| name.clone());
    for (name, block) in blocks {
        let dag = Dag::build(block);
        dot.push_str(&dag.to_dot(name));
    }
    dot.push_str("}\n");
    dot
}

/// Apply DAG-based optimization to a CFG: rebuild each block's instructions from its DAG.
/// Replaces pure computation instructions with DAG-optimized versions at their original positions,
/// while preserving side-effect instructions (PRINT, CALL, RETURN, PARAM, etc.) in place.
pub fn optimize_cfg_with_dag(cfg: &mut Cfg) {
    let block_names: Vec<String> = cfg.blocks.keys().cloned().collect();
    for name in block_names {
        if let Some(block) = cfg.blocks.get(&name) {
            let original_instrs = block.instructions.clone();
            let dag = Dag::build(block);
            let optimized = dag.to_instructions();

            if let Some(block) = cfg.blocks.get_mut(&name) {
                // Build a map: result_name -> list of optimized instructions that write to it
                // We use this to replace original instructions at their positions
                let mut opt_by_result: HashMap<String, VecDeque<Instruction>> = HashMap::new();
                for inst in &optimized {
                    if let Some(ref result) = inst.result {
                        opt_by_result.entry(result.to_string()).or_default().push_back(inst.clone());
                    }
                }

                // For each original pure instruction, find its replacement from the optimized list
                let is_dag_op = |op: &IrOp| matches!(op,
                    IrOp::Assign | IrOp::Add | IrOp::Sub | IrOp::Mul |
                    IrOp::Div | IrOp::Mod | IrOp::Eq | IrOp::Ne |
                    IrOp::Lt | IrOp::Gt | IrOp::Le | IrOp::Ge);

                let mut used_results: HashMap<String, usize> = HashMap::new();
                let mut merged = Vec::new();

                for inst in &original_instrs {
                    if is_dag_op(&inst.op) {
                        if let Some(ref result) = inst.result {
                            let result_name = result.to_string();
                            let idx = used_results.entry(result_name.clone()).or_insert(0);
                            if let Some(deque) = opt_by_result.get_mut(&result_name) {
                                if *idx < deque.len() {
                                    merged.push(deque[*idx].clone());
                                    *idx += 1;
                                }
                                // If no more optimized versions, skip this instruction
                            }
                            // If result not in optimized map, skip (was eliminated by CSE/propagation)
                        }
                    } else {
                        // Keep side-effect instructions in their original position
                        merged.push(inst.clone());
                    }
                }

                // Append any remaining optimized instructions that weren't matched
                // (these are new instructions created by the DAG, e.g., constant propagation results)
                let mut seen_results: HashSet<String> = HashSet::new();
                for inst in &original_instrs {
                    if let Some(ref result) = inst.result {
                        seen_results.insert(result.to_string());
                    }
                }
                for inst in &optimized {
                    if let Some(ref result) = inst.result {
                        let result_name = result.to_string();
                        if !seen_results.contains(&result_name) {
                            // This is a new result from optimization, add it before side effects
                            // Find the right position: before the first side-effect instruction
                            let insert_pos = merged.iter().position(|i| !is_dag_op(&i.op));
                            match insert_pos {
                                Some(pos) => merged.insert(pos, inst.clone()),
                                None => merged.push(inst.clone()),
                            }
                            seen_results.insert(result_name);
                        }
                    }
                }

                block.instructions = merged;
            }
        }
    }
}

// Liveness Analysis (Active Variables)
pub fn liveness_analysis(cfg: &Cfg) -> HashMap<String, (HashSet<String>, HashSet<String>)> {
    let mut in_sets: HashMap<String, HashSet<String>> = HashMap::new();
    let mut out_sets: HashMap<String, HashSet<String>> = HashMap::new();
    let mut def_sets: HashMap<String, HashSet<String>> = HashMap::new();
    let mut use_sets: HashMap<String, HashSet<String>> = HashMap::new();

    for (name, block) in &cfg.blocks {
        let mut def = HashSet::new();
        let mut use_set = HashSet::new();
        for inst in &block.instructions {
            let mut read_vars = vec![];
            if let Some(Value::Var(v)) = &inst.arg1 { read_vars.push(v.clone()); }
            if let Some(Value::Var(v)) = &inst.arg2 { read_vars.push(v.clone()); }
            if let Some(Value::Temp(v)) = &inst.arg1 { read_vars.push(format!("t{}", v)); }
            if let Some(Value::Temp(v)) = &inst.arg2 { read_vars.push(format!("t{}", v)); }

            for v in read_vars {
                if !def.contains(&v) {
                    use_set.insert(v);
                }
            }

            if let Some(Value::Var(v)) = &inst.result { def.insert(v.clone()); }
            if let Some(Value::Temp(v)) = &inst.result { def.insert(format!("t{}", v)); }
        }
        def_sets.insert(name.clone(), def);
        use_sets.insert(name.clone(), use_set);
        in_sets.insert(name.clone(), HashSet::new());
        out_sets.insert(name.clone(), HashSet::new());
    }

    let mut changed = true;
    while changed {
        changed = false;
        let blocks: Vec<_> = cfg.blocks.keys().cloned().collect();
        for name in &blocks {
            let block = &cfg.blocks[name];
            let mut out = HashSet::new();
            for succ in &block.successors {
                if let Some(succ_in) = in_sets.get(succ) {
                    out.extend(succ_in.iter().cloned());
                }
            }
            let mut new_in = use_sets[name].clone();
            for v in &out {
                if !def_sets[name].contains(v) {
                    new_in.insert(v.clone());
                }
            }

            if out != out_sets[name] {
                out_sets.insert(name.clone(), out);
                changed = true;
            }
            if new_in != in_sets[name] {
                in_sets.insert(name.clone(), new_in);
                changed = true;
            }
        }
    }

    let mut result = HashMap::new();
    for name in cfg.blocks.keys() {
        result.insert(name.clone(), (in_sets[name].clone(), out_sets[name].clone()));
    }
    result
}

// Natural Loops Detection
pub fn detect_loops(cfg: &Cfg) -> Vec<(String, HashSet<String>)> {
    let mut doms: HashMap<String, HashSet<String>> = HashMap::new();
    let all_nodes: HashSet<String> = cfg.blocks.keys().cloned().collect();

    for name in &all_nodes {
        if name == &cfg.entry {
            doms.insert(name.clone(), vec![name.clone()].into_iter().collect());
        } else {
            doms.insert(name.clone(), all_nodes.clone());
        }
    }

    let mut changed = true;
    while changed {
        changed = false;
        for name in &all_nodes {
            if name == &cfg.entry { continue; }
            let block = &cfg.blocks[name];
            let mut new_dom = all_nodes.clone();
            for pred in &block.predecessors {
                if let Some(p_dom) = doms.get(pred) {
                    new_dom = new_dom.intersection(p_dom).cloned().collect();
                }
            }
            new_dom.insert(name.clone());
            if new_dom != doms[name] {
                doms.insert(name.clone(), new_dom);
                changed = true;
            }
        }
    }

    let mut back_edges = vec![];
    for (name, block) in &cfg.blocks {
        for succ in &block.successors {
            if doms[name].contains(succ) {
                back_edges.push((name.clone(), succ.clone()));
            }
        }
    }

    let mut loops = vec![];
    for (n, d) in back_edges {
        let mut loop_nodes = HashSet::new();
        loop_nodes.insert(d.clone());
        loop_nodes.insert(n.clone());

        let mut stack = vec![n.clone()];
        while let Some(m) = stack.pop() {
            if m == d { continue; }
            if let Some(block) = cfg.blocks.get(&m) {
                for pred in &block.predecessors {
                    if !loop_nodes.contains(pred) {
                        loop_nodes.insert(pred.clone());
                        stack.push(pred.clone());
                    }
                }
            }
        }
        loops.push((format!("{}->{}", n, d), loop_nodes));
    }
    loops
}

pub fn generate_bonus_report(cfg: &Cfg) -> String {
    let mut report = String::new();
    report.push_str("=== Active Variable Analysis (Liveness) ===\n");
    let liveness = liveness_analysis(cfg);
    for (block, (in_set, out_set)) in &liveness {
        let mut in_vec: Vec<_> = in_set.iter().collect(); in_vec.sort();
        let mut out_vec: Vec<_> = out_set.iter().collect(); out_vec.sort();
        report.push_str(&format!("Block {}:\n", block));
        report.push_str(&format!("  IN:  {:?}\n", in_vec));
        report.push_str(&format!("  OUT: {:?}\n", out_vec));
    }

    report.push_str("\n=== Natural Loops ===\n");
    let loops = detect_loops(cfg);
    if loops.is_empty() {
        report.push_str("No natural loops detected.\n");
    } else {
        for (edge, nodes) in loops {
            let mut n_vec: Vec<_> = nodes.iter().collect(); n_vec.sort();
            report.push_str(&format!("Backedge {}: Nodes {:?}\n", edge, n_vec));
        }
    }

    report
}
