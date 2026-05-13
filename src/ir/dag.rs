use crate::ir::{Instruction, IrOp, Value, IrProgram};
use crate::ir::optimize::{BasicBlock, Cfg};
use std::collections::{HashMap, HashSet};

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
        if let Some(&id) = self.value_map.get(&data) {
            id
        } else if let Some(&id) = self.var_map.get(&name) {
            id
        } else {
            let id = self.nodes.len();
            self.nodes.push(DagNode { id, data: data.clone(), labels: vec![name.clone()] });
            self.value_map.insert(data, id);
            self.var_map.insert(name, id);
            id
        }
    }

    pub fn build(block: &BasicBlock) -> Self {
        let mut dag = Dag::new();
        for inst in &block.instructions {
            match &inst.op {
                IrOp::Assign => {
                    if let (Some(arg1), Some(res)) = (&inst.arg1, &inst.result) {
                        let src_id = dag.get_leaf(arg1);
                        let res_name = res.to_string();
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

    pub fn to_dot(&self, block_name: &str) -> String {
        let mut dot = String::new();
        dot.push_str(&format!("subgraph \"cluster_{}\" {{\n", block_name));
        dot.push_str(&format!("  label=\"DAG for {}\";\n", block_name));
        for node in &self.nodes {
            let label_str = if node.labels.is_empty() {
                "".to_string()
            } else {
                format!("({})", node.labels.join(", "))
            };
            match &node.data {
                DagNodeData::Leaf(val) => {
                    dot.push_str(&format!("  \"{}_{}\" [label=\"{} {}\"];\n", block_name, node.id, val, label_str));
                }
                DagNodeData::Op(op, left, right) => {
                    dot.push_str(&format!("  \"{}_{}\" [label=\"{} {}\", shape=ellipse];\n", block_name, node.id, op, label_str));
                    dot.push_str(&format!("  \"{}_{}\" -> \"{}_{}\";\n", block_name, node.id, block_name, left));
                    dot.push_str(&format!("  \"{}_{}\" -> \"{}_{}\";\n", block_name, node.id, block_name, right));
                }
            }
        }
        dot.push_str("}\n");
        dot
    }
}

pub fn generate_dags_dot(cfg: &Cfg) -> String {
    let mut dot = String::from("digraph DAGs {\n  node [shape=box];\n");
    for (name, block) in &cfg.blocks {
        let dag = Dag::build(block);
        dot.push_str(&dag.to_dot(name));
    }
    dot.push_str("}\n");
    dot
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
