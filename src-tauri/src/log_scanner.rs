// Log Scanner — NFA/DFA-based keyword scanner (Task 4.1)
// Implements: Regex → NFA (Thompson's) → DFA (Subset Construction) → Minimized DFA → Scanning

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

// ── Data structures ──

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternDef {
    pub keyword: String,
    pub regex: String,
    pub example: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NfaTransition {
    pub from: usize,
    pub input: String,
    pub to: usize,
    pub state_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DfaRow {
    pub state: usize,
    pub transitions: BTreeMap<String, usize>,
    pub accept: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanMatch {
    pub line: usize,
    pub keyword: String,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomataResult {
    pub patterns: Vec<PatternDef>,
    pub nfa_transitions: Vec<NfaTransition>,
    pub nfa_state_count: usize,
    pub dfa_table: Vec<DfaRow>,
    pub dfa_state_count: usize,
    pub min_dfa_table: Vec<DfaRow>,
    pub min_dfa_state_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub matches: Vec<ScanMatch>,
    pub total: usize,
}

// ── Regex AST ──

#[derive(Debug, Clone)]
enum RegexNode {
    Char(char),
    CharSet(Vec<char>, bool), // chars, negated
    Concat(Vec<RegexNode>),
    Alt(Vec<RegexNode>),
    Star(Box<RegexNode>),
    Plus(Box<RegexNode>),
    Optional(Box<RegexNode>),
    Repeat(Box<RegexNode>, usize, Option<usize>), // min, max (None = unbounded)
}

// ── Regex Parser ──

struct RegexParser {
    chars: Vec<char>,
    pos: usize,
}

impl RegexParser {
    fn new(pattern: &str) -> Self {
        Self { chars: pattern.chars().collect(), pos: 0 }
    }
    
    fn parse(&mut self) -> RegexNode {
        self.parse_alt()
    }
    
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    
    fn advance(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied();
        if c.is_some() { self.pos += 1; }
        c
    }
    
    fn parse_alt(&mut self) -> RegexNode {
        let mut children = vec![self.parse_concat()];
        while self.peek() == Some('|') {
            self.advance();
            children.push(self.parse_concat());
        }
        if children.len() == 1 { children.pop().unwrap() }
        else { RegexNode::Alt(children) }
    }
    
    fn parse_concat(&mut self) -> RegexNode {
        let mut children = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' { break; }
            children.push(self.parse_quantifier());
        }
        match children.len() {
            0 => RegexNode::Char('\0'),
            1 => children.pop().unwrap(),
            _ => RegexNode::Concat(children),
        }
    }
    
    fn parse_quantifier(&mut self) -> RegexNode {
        let node = self.parse_atom();
        match self.peek() {
            Some('*') => { self.advance(); RegexNode::Star(Box::new(node)) }
            Some('+') => { self.advance(); RegexNode::Plus(Box::new(node)) }
            Some('?') => { self.advance(); RegexNode::Optional(Box::new(node)) }
            Some('{') => { self.advance(); self.parse_repeat(node) }
            _ => node,
        }
    }
    
    fn parse_repeat(&mut self, node: RegexNode) -> RegexNode {
        let mut num = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() { num.push(c); self.advance(); }
            else { break; }
        }
        let min = num.parse::<usize>().unwrap_or(0);
        
        let max = if self.peek() == Some(',') {
            self.advance();
            let mut num2 = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() { num2.push(c); self.advance(); }
                else { break; }
            }
            if num2.is_empty() { None } else { Some(num2.parse::<usize>().unwrap_or(min)) }
        } else {
            Some(min)
        };
        
        if self.peek() == Some('}') { self.advance(); }
        RegexNode::Repeat(Box::new(node), min, max)
    }
    
    fn parse_atom(&mut self) -> RegexNode {
        match self.peek() {
            None => RegexNode::Char('\0'),
            Some('(') => {
                self.advance();
                let node = self.parse_alt();
                if self.peek() == Some(')') { self.advance(); }
                node
            }
            Some('[') => self.parse_char_class(),
            Some('\\') => {
                self.advance();
                match self.advance() {
                    Some('d') => RegexNode::CharSet("0123456789".chars().collect(), false),
                    Some('w') => {
                        let mut chars: Vec<char> = ('a'..='z').collect();
                        chars.extend('A'..='Z');
                        chars.extend('0'..='9');
                        chars.push('_');
                        RegexNode::CharSet(chars, false)
                    }
                    Some('s') => RegexNode::CharSet(vec![' ', '\t', '\n', '\r'], false),
                    Some(c) => RegexNode::Char(c),
                    None => RegexNode::Char('\\'),
                }
            }
            Some('.') => {
                self.advance();
                RegexNode::CharSet(Vec::new(), true) // any char
            }
            Some(c) => {
                self.advance();
                RegexNode::Char(c)
            }
        }
    }
    
    fn parse_char_class(&mut self) -> RegexNode {
        self.advance(); // skip [
        let negated = if self.peek() == Some('^') { self.advance(); true } else { false };
        let mut chars = Vec::new();
        
        while let Some(c) = self.peek() {
            if c == ']' { self.advance(); break; }
            if c == '\\' {
                self.advance();
                match self.advance() {
                    Some('d') => chars.extend("0123456789".chars()),
                    Some('w') => {
                        chars.extend('a'..='z');
                        chars.extend('A'..='Z');
                        chars.extend('0'..='9');
                        chars.push('_');
                    }
                    Some(esc) => chars.push(esc),
                    None => {}
                }
            } else if self.pos + 2 < self.chars.len() && self.chars[self.pos + 1] == '-' {
                let start = c;
                self.advance(); // skip start
                self.advance(); // skip -
                if let Some(end) = self.advance() {
                    for ch in start..=end {
                        chars.push(ch);
                    }
                }
            } else {
                chars.push(c);
                self.advance();
            }
        }
        RegexNode::CharSet(chars, negated)
    }
}

// ── NFA Builder (Thompson's Construction) ──

struct NfaBuilder {
    state_id: usize,
    transitions: HashMap<usize, HashMap<String, HashSet<usize>>>,
}

impl NfaBuilder {
    fn new() -> Self {
        Self { state_id: 0, transitions: HashMap::new() }
    }
    
    fn new_state(&mut self) -> usize {
        let s = self.state_id;
        self.state_id += 1;
        s
    }
    
    fn add_transition(&mut self, from: usize, input: &str, to: usize) {
        self.transitions
            .entry(from)
            .or_default()
            .entry(input.to_string())
            .or_default()
            .insert(to);
    }
    
    fn build(&mut self, node: &RegexNode) -> (usize, usize) {
        match node {
            RegexNode::Char(c) => {
                let s = self.new_state();
                let a = self.new_state();
                if *c != '\0' {
                    self.add_transition(s, &c.to_string(), a);
                } else {
                    self.add_transition(s, "ε", a);
                }
                (s, a)
            }
            RegexNode::CharSet(chars, negated) => {
                let s = self.new_state();
                let a = self.new_state();
                if *negated {
                    // "any" marker — for simplicity, add all printable ASCII
                    for c in 32u8..=126 {
                        if !chars.contains(&(c as char)) {
                            self.add_transition(s, &(c as char).to_string(), a);
                        }
                    }
                } else {
                    for c in chars {
                        self.add_transition(s, &c.to_string(), a);
                    }
                }
                (s, a)
            }
            RegexNode::Concat(children) => {
                if children.is_empty() {
                    let s = self.new_state();
                    return (s, s);
                }
                let (s, mut a) = self.build(&children[0]);
                for child in &children[1..] {
                    let (s2, a2) = self.build(child);
                    self.add_transition(a, "ε", s2);
                    a = a2;
                }
                (s, a)
            }
            RegexNode::Alt(children) => {
                let s = self.new_state();
                let a = self.new_state();
                for child in children {
                    let (cs, ca) = self.build(child);
                    self.add_transition(s, "ε", cs);
                    self.add_transition(ca, "ε", a);
                }
                (s, a)
            }
            RegexNode::Star(child) => {
                let s = self.new_state();
                let a = self.new_state();
                let (cs, ca) = self.build(child);
                self.add_transition(s, "ε", cs);
                self.add_transition(s, "ε", a);
                self.add_transition(ca, "ε", cs);
                self.add_transition(ca, "ε", a);
                (s, a)
            }
            RegexNode::Plus(child) => {
                let s = self.new_state();
                let a = self.new_state();
                let (cs, ca) = self.build(child);
                self.add_transition(s, "ε", cs);
                self.add_transition(ca, "ε", cs);
                self.add_transition(ca, "ε", a);
                (s, a)
            }
            RegexNode::Optional(child) => {
                let s = self.new_state();
                let a = self.new_state();
                let (cs, ca) = self.build(child);
                self.add_transition(s, "ε", cs);
                self.add_transition(s, "ε", a);
                self.add_transition(ca, "ε", a);
                (s, a)
            }
            RegexNode::Repeat(child, min, max) => {
                let s = self.new_state();
                let mut a = s;
                // Build min required copies
                for _ in 0..*min {
                    let (cs, ca) = self.build(child);
                    self.add_transition(a, "ε", cs);
                    a = ca;
                }
                match max {
                    None => {
                        // unbounded
                        let (cs, ca) = self.build(child);
                        self.add_transition(a, "ε", cs);
                        self.add_transition(ca, "ε", cs);
                        let end = self.new_state();
                        self.add_transition(a, "ε", end);
                        self.add_transition(ca, "ε", end);
                        a = end;
                    }
                    Some(max_val) => {
                        for _ in 0..(max_val - min) {
                            let (cs, ca) = self.build(child);
                            let opt_end = self.new_state();
                            self.add_transition(a, "ε", cs);
                            self.add_transition(a, "ε", opt_end);
                            self.add_transition(ca, "ε", opt_end);
                            a = opt_end;
                        }
                    }
                }
                if a == s {
                    let end = self.new_state();
                    self.add_transition(s, "ε", end);
                    a = end;
                }
                (s, a)
            }
        }
    }
}

// ── Epsilon closure ──
fn epsilon_closure(states: &HashSet<usize>, trans: &HashMap<usize, HashMap<String, HashSet<usize>>>) -> HashSet<usize> {
    let mut closure = states.clone();
    let mut queue: VecDeque<usize> = states.iter().copied().collect();
    while let Some(s) = queue.pop_front() {
        if let Some(map) = trans.get(&s) {
            if let Some(targets) = map.get("ε") {
                for &t in targets {
                    if closure.insert(t) {
                        queue.push_back(t);
                    }
                }
            }
        }
    }
    closure
}

// ── Subset Construction (NFA → DFA) ──
fn subset_construction(
    start: usize,
    accept_states: &HashSet<usize>,
    trans: &HashMap<usize, HashMap<String, HashSet<usize>>>,
    accept_to_kw: &HashMap<usize, String>,
) -> (HashMap<usize, HashMap<String, usize>>, HashMap<usize, String>, usize) {
    let start_closure = epsilon_closure(&HashSet::from([start]), trans);
    let mut dfa_states: Vec<BTreeSet<usize>> = vec![start_closure.iter().copied().collect()];
    let mut state_map: HashMap<BTreeSet<usize>, usize> = HashMap::new();
    state_map.insert(start_closure.iter().copied().collect(), 0);
    
    let mut dfa_trans: HashMap<usize, HashMap<String, usize>> = HashMap::new();
    let mut dfa_accept: HashMap<usize, String> = HashMap::new();
    let mut queue: VecDeque<BTreeSet<usize>> = VecDeque::new();
    queue.push_back(start_closure.iter().copied().collect());
    
    while let Some(current) = queue.pop_front() {
        let current_id = state_map[&current];
        
        // Find all input symbols
        let mut symbols: BTreeSet<String> = BTreeSet::new();
        for &nfa_state in &current {
            if let Some(map) = trans.get(&nfa_state) {
                for sym in map.keys() {
                    if sym != "ε" {
                        symbols.insert(sym.clone());
                    }
                }
            }
        }
        
        let mut trans_map: HashMap<String, usize> = HashMap::new();
        for sym in &symbols {
            let mut next_states = HashSet::new();
            for &nfa_state in &current {
                if let Some(map) = trans.get(&nfa_state) {
                    if let Some(targets) = map.get(sym) {
                        next_states.extend(targets);
                    }
                }
            }
            let next_closure = epsilon_closure(&next_states, trans);
            if next_closure.is_empty() { continue; }
            
            let frozen: BTreeSet<usize> = next_closure.iter().copied().collect();
            let next_id = if let Some(&id) = state_map.get(&frozen) {
                id
            } else {
                let id = dfa_states.len();
                state_map.insert(frozen.clone(), id);
                dfa_states.push(frozen.clone());
                queue.push_back(frozen);
                id
            };
            trans_map.insert(sym.clone(), next_id);
        }
        dfa_trans.insert(current_id, trans_map);
        
        // Check if accepting
        for &nfa_state in &current {
            if accept_states.contains(&nfa_state) {
                if let Some(kw) = accept_to_kw.get(&nfa_state) {
                    dfa_accept.insert(current_id, kw.clone());
                    break;
                }
            }
        }
    }
    
    let count = dfa_states.len();
    (dfa_trans, dfa_accept, count)
}

// ── DFA Minimization ──
fn minimize_dfa(
    dfa_trans: &HashMap<usize, HashMap<String, usize>>,
    dfa_accept: &HashMap<usize, String>,
    num_states: usize,
) -> (HashMap<usize, HashMap<String, usize>>, HashMap<usize, String>, usize) {
    let accepting: HashSet<usize> = (0..num_states).filter(|s| dfa_accept.contains_key(s)).collect();
    let non_accepting: HashSet<usize> = (0..num_states).filter(|s| !dfa_accept.contains_key(s)).collect();
    
    let mut partitions: Vec<HashSet<usize>> = Vec::new();
    
    // Sub-partition accepting states by keyword
    let mut by_kw: HashMap<String, HashSet<usize>> = HashMap::new();
    for &s in &accepting {
        if let Some(kw) = dfa_accept.get(&s) {
            by_kw.entry(kw.clone()).or_default().insert(s);
        }
    }
    partitions.extend(by_kw.into_values());
    if !non_accepting.is_empty() {
        partitions.push(non_accepting);
    }
    
    // Get alphabet
    let mut alphabet: BTreeSet<String> = BTreeSet::new();
    for t in dfa_trans.values() {
        alphabet.extend(t.keys().cloned());
    }
    
    let mut changed = true;
    while changed {
        changed = false;
        let mut new_partitions = Vec::new();
        for group in &partitions {
            let mut subgroups: HashMap<Vec<i32>, HashSet<usize>> = HashMap::new();
            for &state in group {
                let sig: Vec<i32> = alphabet.iter().map(|sym| {
                    let target = dfa_trans.get(&state).and_then(|m| m.get(sym)).copied().unwrap_or(usize::MAX);
                    if target == usize::MAX { -1 }
                    else {
                        partitions.iter().position(|p| p.contains(&target)).map(|i| i as i32).unwrap_or(-1)
                    }
                }).collect();
                subgroups.entry(sig).or_default().insert(state);
            }
            if subgroups.len() > 1 { changed = true; }
            new_partitions.extend(subgroups.into_values());
        }
        partitions = new_partitions;
    }
    
    // Build mapping
    let mut state_to_group: HashMap<usize, usize> = HashMap::new();
    for (i, group) in partitions.iter().enumerate() {
        for &s in group {
            state_to_group.insert(s, i);
        }
    }
    
    let mut min_trans: HashMap<usize, HashMap<String, usize>> = HashMap::new();
    let mut min_accept: HashMap<usize, String> = HashMap::new();
    
    for (i, group) in partitions.iter().enumerate() {
        let rep = *group.iter().next().unwrap();
        let mut trans_map = HashMap::new();
        if let Some(t) = dfa_trans.get(&rep) {
            for (sym, &target) in t {
                if let Some(&g) = state_to_group.get(&target) {
                    trans_map.insert(sym.clone(), g);
                }
            }
        }
        min_trans.insert(i, trans_map);
        if let Some(kw) = dfa_accept.get(&rep) {
            min_accept.insert(i, kw.clone());
        }
    }
    
    (min_trans, min_accept, partitions.len())
}

// ── Scanner ──
fn scan_with_dfa(
    dfa_trans: &HashMap<usize, HashMap<String, usize>>,
    dfa_accept: &HashMap<usize, String>,
    text: &str,
) -> Vec<ScanMatch> {
    let mut matches = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut pos = 0;
        while pos < chars.len() {
            let mut best_match: Option<(usize, String)> = None;
            let mut state: usize = 0;
            let mut cur = pos;
            
            while cur < chars.len() {
                let ch = chars[cur].to_string();
                if let Some(next) = dfa_trans.get(&state).and_then(|m| m.get(&ch)) {
                    state = *next;
                    cur += 1;
                    if let Some(kw) = dfa_accept.get(&state) {
                        best_match = Some((cur, kw.clone()));
                    }
                } else {
                    break;
                }
            }
            
            if let Some((end, kw)) = best_match {
                let text: String = chars[pos..end].iter().collect();
                matches.push(ScanMatch {
                    line: line_no + 1,
                    keyword: kw,
                    text,
                    start: pos,
                    end,
                });
                pos = end;
            } else {
                pos += 1;
            }
        }
    }
    matches
}

// ── Default Patterns ──
fn default_patterns() -> Vec<PatternDef> {
    vec![
        PatternDef { keyword: "DATE".into(), regex: r"\d{4}-\d{2}-\d{2}".into(), example: "2026-05-06".into() },
        PatternDef { keyword: "TIME".into(), regex: r"\d{2}:\d{2}:\d{2}".into(), example: "10:12:33".into() },
        PatternDef { keyword: "LEVEL".into(), regex: "(INFO|WARN|ERROR|DEBUG)".into(), example: "INFO".into() },
        PatternDef { keyword: "IP".into(), regex: r"\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}".into(), example: "192.168.1.20".into() },
        PatternDef { keyword: "STATUS".into(), regex: r"status=\d+".into(), example: "status=403".into() },
        PatternDef { keyword: "USER".into(), regex: r"user=\w+".into(), example: "user=admin".into() },
    ]
}

fn to_dfa_rows(trans: &HashMap<usize, HashMap<String, usize>>, accept: &HashMap<usize, String>) -> Vec<DfaRow> {
    let mut rows: Vec<DfaRow> = trans.iter().map(|(&state, t)| {
        DfaRow {
            state,
            transitions: t.iter().map(|(k, &v)| (k.clone(), v)).collect(),
            accept: accept.get(&state).cloned(),
        }
    }).collect();
    rows.sort_by_key(|r| r.state);
    rows
}

// ── Tauri Commands ──

#[tauri::command]
pub fn build_automata(patterns: Option<Vec<PatternDef>>) -> AutomataResult {
    let patterns = patterns.unwrap_or_else(default_patterns);
    
    let mut builder = NfaBuilder::new();
    let nfa_start = builder.new_state();
    let mut accept_states = HashSet::new();
    let mut accept_to_kw: HashMap<usize, String> = HashMap::new();
    
    for pat in &patterns {
        let mut parser = RegexParser::new(&pat.regex);
        let ast = parser.parse();
        let (s, a) = builder.build(&ast);
        builder.add_transition(nfa_start, "ε", s);
        accept_states.insert(a);
        accept_to_kw.insert(a, pat.keyword.clone());
    }
    
    // Collect NFA transitions for display
    let mut nfa_transitions = Vec::new();
    for (&from, map) in &builder.transitions {
        for (input, targets) in map {
            for &to in targets {
                let state_type = if from == nfa_start { "START".to_string() }
                    else if accept_states.contains(&from) {
                        format!("ACCEPT({})", accept_to_kw.get(&from).unwrap_or(&String::new()))
                    } else { String::new() };
                nfa_transitions.push(NfaTransition {
                    from, input: input.clone(), to, state_type,
                });
            }
        }
    }
    nfa_transitions.sort_by_key(|t| (t.from, t.to));
    
    // NFA → DFA
    let (dfa_trans, dfa_accept, dfa_count) = subset_construction(
        nfa_start, &accept_states, &builder.transitions, &accept_to_kw
    );
    
    // Minimize DFA
    let (min_trans, min_accept, min_count) = minimize_dfa(&dfa_trans, &dfa_accept, dfa_count);
    
    AutomataResult {
        patterns: patterns.clone(),
        nfa_transitions,
        nfa_state_count: builder.state_id,
        dfa_table: to_dfa_rows(&dfa_trans, &dfa_accept),
        dfa_state_count: dfa_count,
        min_dfa_table: to_dfa_rows(&min_trans, &min_accept),
        min_dfa_state_count: min_count,
    }
}

#[tauri::command]
pub fn scan_log(text: String, patterns: Option<Vec<PatternDef>>) -> ScanResult {
    let patterns = patterns.unwrap_or_else(default_patterns);
    
    let mut builder = NfaBuilder::new();
    let nfa_start = builder.new_state();
    let mut accept_states = HashSet::new();
    let mut accept_to_kw: HashMap<usize, String> = HashMap::new();
    
    for pat in &patterns {
        let mut parser = RegexParser::new(&pat.regex);
        let ast = parser.parse();
        let (s, a) = builder.build(&ast);
        builder.add_transition(nfa_start, "ε", s);
        accept_states.insert(a);
        accept_to_kw.insert(a, pat.keyword.clone());
    }
    
    let (dfa_trans, dfa_accept, dfa_count) = subset_construction(
        nfa_start, &accept_states, &builder.transitions, &accept_to_kw
    );
    let (min_trans, min_accept, _) = minimize_dfa(&dfa_trans, &dfa_accept, dfa_count);
    
    let matches = scan_with_dfa(&min_trans, &min_accept, &text);
    let total = matches.len();
    ScanResult { matches, total }
}
