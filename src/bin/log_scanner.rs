//! Log File Keyword Scanner based on Automata (NFA/DFA)
//!
//! This binary implements a log file scanner that identifies keywords (DATE, TIME,
//! LEVEL, IP, STATUS, USER, ACTION) using finite automata theory:
//!
//! 1. **Regex -> NFA** via Thompson's Construction
//!    - Each regex is parsed into an Abstract Syntax Tree (AST)
//!    - The AST is then converted into an NFA using Thompson's construction algorithm,
//!      where each basic regex pattern corresponds to a simple NFA fragment, and
//!      concatenation, alternation (|), and Kleene star (*) are composed structurally.
//!
//! 2. **NFA -> DFA** via Subset Construction (Powerset Construction)
//!    - Since NFAs can be in multiple states simultaneously, we compute the set of
//!      all NFA states reachable via epsilon-closures. Each such set becomes a single
//!      DFA state. The resulting DFA is deterministic: exactly one next state per input.
//!
//! 3. **DFA Minimization** via Hopcroft's Algorithm (simplified partition refinement)
//!    - Equivalent (indistinguishable) states are merged to produce the smallest
//!      possible DFA that recognizes the same language.
//!
//! 4. **Scanning** - The minimal DFA is used to scan each line of a log file,
//!    identifying all keyword matches with their positions.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::env;
use std::fs;
use std::io::{self, Read};

// =============================================================================
// Part 1: Regex Parsing
// =============================================================================
//
// We support a small but practical subset of regex syntax:
//   - Literal characters: 'a', '0', '-', '.', ':', '=', '[', ']', etc.
//   - Character classes: [abc], [a-z], [0-9], [a-zA-Z]
//   - Shorthand classes: \d (digits), \w (word chars)
//   - Alternation: a|b
//   - Concatenation: ab
//   - Quantifiers: a* (zero or more), a+ (one or more), a? (zero or one)
//   - Repetition: a{n} (exactly n), a{n,m} (n to m times)
//   - Grouping: (expr)
//   - Anchors are not used (we scan within lines)

/// A node in the regex Abstract Syntax Tree (AST).
///
/// Thompson's construction operates on this tree recursively, building an NFA
/// fragment for each node and composing fragments for compound nodes.
#[derive(Debug, Clone)]
enum RegexNode {
    /// Match a single literal character (e.g., 'a', '-', ':').
    Char(char),
    /// Match any character from a set (e.g., [a-z], digits).
    CharSet(Vec<(char, char)>), // inclusive ranges
    /// Negated character set (e.g., [^a-z]).
    NegCharSet(Vec<(char, char)>),
    /// Concatenation: match `left` then `right`.
    Concat(Box<RegexNode>, Box<RegexNode>),
    /// Alternation: match `left` OR `right` (the '|' operator).
    Alt(Box<RegexNode>, Box<RegexNode>),
    /// Kleene star: match zero or more occurrences of `child`.
    Star(Box<RegexNode>),
    /// One or more: match one or more occurrences of `child` (equivalent to child child*).
    Plus(Box<RegexNode>),
    /// Zero or one: match zero or one occurrence of `child`.
    Optional(Box<RegexNode>),
    /// Exactly `n` repetitions of `child`.
    Repeat(Box<RegexNode>, usize),
    /// `min` to `max` repetitions of `child`.
    RepeatRange(Box<RegexNode>, usize, usize),
}

/// Token produced by the regex lexer.
#[derive(Debug, Clone)]
enum Token {
    Literal(char),
    Dot,                  // '.' - match any char (we restrict to printable)
    LParen,               // '('
    RParen,               // ')'
    Pipe,                 // '|'
    Star,                 // '*'
    Plus,                 // '+'
    Question,             // '?'
    LBrace,               // '{'
    RBrace,               // '}'
    LBracket,             // '['
    CharClass(Vec<(char, char)>), // from [...] - inclusive ranges
    NegCharClass(Vec<(char, char)>), // from [^...]
    Number(usize),        // quantifier numbers
}

/// Lexer for regex patterns. Converts a regex string into a stream of tokens.
fn tokenize_regex(pattern: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '(' => { tokens.push(Token::LParen); i += 1; }
            ')' => { tokens.push(Token::RParen); i += 1; }
            '|' => { tokens.push(Token::Pipe); i += 1; }
            '*' => { tokens.push(Token::Star); i += 1; }
            '+' => { tokens.push(Token::Plus); i += 1; }
            '?' => { tokens.push(Token::Question); i += 1; }
            '{' => { tokens.push(Token::LBrace); i += 1; }
            '}' => { tokens.push(Token::RBrace); i += 1; }
            '.' => {
                // '.' matches any printable character except newline.
                // We model it as a character set of all printable ASCII.
                tokens.push(Token::Dot);
                i += 1;
            }
            '\\' => {
                // Escape sequence
                i += 1;
                if i >= chars.len() {
                    return Err("Trailing backslash in regex".to_string());
                }
                match chars[i] {
                    'd' => {
                        // \d = [0-9]
                        tokens.push(Token::CharClass(vec![('0', '9')]));
                    }
                    'w' => {
                        // \w = [a-zA-Z0-9_]
                        tokens.push(Token::CharClass(vec![
                            ('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_'),
                        ]));
                    }
                    's' => {
                        // \s = whitespace
                        tokens.push(Token::CharClass(vec![
                            (' ', ' '), ('\t', '\t'),
                        ]));
                    }
                    c => {
                        // Escaped literal, e.g., \. \* \+ etc.
                        tokens.push(Token::Literal(c));
                    }
                }
                i += 1;
            }
            '[' => {
                // Parse character class [...]
                i += 1;
                let negated = if i < chars.len() && chars[i] == '^' {
                    i += 1;
                    true
                } else {
                    false
                };
                let mut ranges = Vec::new();
                while i < chars.len() && chars[i] != ']' {
                    let lo = chars[i];
                    i += 1;
                    if i + 1 < chars.len() && chars[i] == '-' && chars[i + 1] != ']' {
                        // Range: a-z
                        i += 1; // skip '-'
                        let hi = chars[i];
                        i += 1;
                        ranges.push((lo, hi));
                    } else {
                        ranges.push((lo, lo));
                    }
                }
                if i < chars.len() {
                    i += 1; // skip ']'
                }
                if negated {
                    tokens.push(Token::NegCharClass(ranges));
                } else {
                    tokens.push(Token::CharClass(ranges));
                }
            }
            c if c.is_ascii_digit() => {
                // Parse a number (for quantifiers {n} or {n,m})
                let mut num = 0usize;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    num = num * 10 + (chars[i] as usize - '0' as usize);
                    i += 1;
                }
                tokens.push(Token::Number(num));
            }
            c => {
                tokens.push(Token::Literal(c));
                i += 1;
            }
        }
    }
    Ok(tokens)
}

/// Recursive descent parser for regex tokens into an AST.
///
/// Grammar (in order of precedence, lowest first):
///   expr     -> alt
///   alt      -> concat ('|' concat)*
///   concat   -> quantified+
///   quantified -> atom ('*' | '+' | '?' | '{' ... '}')?
///   atom     -> literal | charclass | '(' expr ')' | '.'
fn parse_regex(pattern: &str) -> Result<RegexNode, String> {
    let tokens = tokenize_regex(pattern)?;
    let mut pos = 0;
    let node = parse_alt(&tokens, &mut pos)?;
    if pos < tokens.len() {
        return Err(format!(
            "Unexpected token at position {}: {:?}",
            pos, tokens[pos]
        ));
    }
    Ok(node)
}

/// Parse alternation: concat ('|' concat)*
fn parse_alt(tokens: &[Token], pos: &mut usize) -> Result<RegexNode, String> {
    let mut left = parse_concat(tokens, pos)?;
    while *pos < tokens.len() {
        if let Token::Pipe = &tokens[*pos] {
            *pos += 1;
            let right = parse_concat(tokens, pos)?;
            left = RegexNode::Alt(Box::new(left), Box::new(right));
        } else {
            break;
        }
    }
    Ok(left)
}

/// Parse concatenation: a sequence of quantified expressions.
fn parse_concat(tokens: &[Token], pos: &mut usize) -> Result<RegexNode, String> {
    let mut nodes = Vec::new();
    while *pos < tokens.len() {
        // Check if this token starts a new atom
        if matches!(
            &tokens[*pos],
            Token::Literal(_)
                | Token::Dot
                | Token::LParen
                | Token::CharClass(_)
                | Token::NegCharClass(_)
        ) {
            nodes.push(parse_quantified(tokens, pos)?);
        } else {
            break;
        }
    }
    if nodes.is_empty() {
        return Err("Empty concatenation".to_string());
    }
    // Left-associative concatenation
    let mut result = nodes.remove(0);
    for node in nodes {
        result = RegexNode::Concat(Box::new(result), Box::new(node));
    }
    Ok(result)
}

/// Parse a quantified atom: atom followed by optional quantifier.
fn parse_quantified(tokens: &[Token], pos: &mut usize) -> Result<RegexNode, String> {
    let atom = parse_atom(tokens, pos)?;
    if *pos < tokens.len() {
        match &tokens[*pos] {
            Token::Star => {
                *pos += 1;
                Ok(RegexNode::Star(Box::new(atom)))
            }
            Token::Plus => {
                *pos += 1;
                Ok(RegexNode::Plus(Box::new(atom)))
            }
            Token::Question => {
                *pos += 1;
                Ok(RegexNode::Optional(Box::new(atom)))
            }
            Token::LBrace => {
                // Parse {n} or {n,m}
                *pos += 1; // skip '{'
                let min = match tokens.get(*pos) {
                    Some(Token::Number(n)) => { *pos += 1; *n }
                    _ => return Err("Expected number in repetition".to_string()),
                };
                let (min, max) = if *pos < tokens.len() {
                    match &tokens[*pos] {
                        Token::Literal(',') => {
                            *pos += 1;
                            let max = match tokens.get(*pos) {
                                Some(Token::Number(n)) => { *pos += 1; Some(*n) }
                                _ => None,
                            };
                            (min, max)
                        }
                        Token::RBrace => (min, Some(min)),
                        _ => return Err("Expected ',' or '}' in repetition".to_string()),
                    }
                } else {
                    (min, Some(min))
                };
                if *pos < tokens.len() {
                    match &tokens[*pos] {
                        Token::RBrace => { *pos += 1; }
                        _ => return Err("Expected '}'".to_string()),
                    }
                }
                match max {
                    Some(m) if m == min => Ok(RegexNode::Repeat(Box::new(atom), min)),
                    Some(m) => Ok(RegexNode::RepeatRange(Box::new(atom), min, m)),
                    None => {
                        // {n,} = n or more => repeat n, then star
                        let repeated = RegexNode::Repeat(Box::new(atom.clone()), min);
                        Ok(RegexNode::Concat(
                            Box::new(repeated),
                            Box::new(RegexNode::Star(Box::new(atom))),
                        ))
                    }
                }
            }
            _ => Ok(atom),
        }
    } else {
        Ok(atom)
    }
}

/// Parse an atomic expression: literal, dot, character class, or grouped expression.
fn parse_atom(tokens: &[Token], pos: &mut usize) -> Result<RegexNode, String> {
    if *pos >= tokens.len() {
        return Err("Unexpected end of regex".to_string());
    }
    match &tokens[*pos] {
        Token::Literal(c) => {
            let c = *c;
            *pos += 1;
            Ok(RegexNode::Char(c))
        }
        Token::Dot => {
            *pos += 1;
            // Match any printable ASCII char (space through ~)
            Ok(RegexNode::CharSet(vec![(' ', '~')]))
        }
        Token::CharClass(ranges) => {
            let ranges = ranges.clone();
            *pos += 1;
            Ok(RegexNode::CharSet(ranges))
        }
        Token::NegCharClass(ranges) => {
            let ranges = ranges.clone();
            *pos += 1;
            Ok(RegexNode::NegCharSet(ranges))
        }
        Token::LParen => {
            *pos += 1; // skip '('
            let inner = parse_alt(tokens, pos)?;
            if *pos < tokens.len() {
                if let Token::RParen = &tokens[*pos] {
                    *pos += 1;
                    Ok(inner)
                } else {
                    Err("Expected ')'".to_string())
                }
            } else {
                Err("Unclosed parenthesis".to_string())
            }
        }
        t => Err(format!("Unexpected token: {:?}", t)),
    }
}

// =============================================================================
// Part 2: NFA Construction (Thompson's Construction)
// =============================================================================
//
// Thompson's Construction builds an NFA from a regex AST. Each NFA has:
//   - A set of states (identified by usize IDs)
//   - A start state
//   - A set of accept (final) states
//   - Transitions: state -> char_option -> set of next states
//     where char_option is Some(c) for a character transition or None for epsilon
//
// Key insight: Thompson's construction is compositional - each regex node maps
// to a small NFA fragment with exactly one start and one accept state. Fragments
// are connected by epsilon transitions for concatenation and alternation.

/// A state in the NFA.
type StateId = usize;

/// Represents an NFA fragment with a defined entry (start) and exit (accept) state.
#[derive(Debug)]
struct NfaFragment {
    start: StateId,
    accept: StateId,
}

/// The complete NFA structure.
#[derive(Debug, Serialize, Deserialize)]
struct Nfa {
    /// Total number of states
    num_states: usize,
    /// Start state
    start: StateId,
    /// Accept states
    accept: BTreeSet<StateId>,
    /// Transitions: (state, Option<char>) -> set of destination states
    /// None key represents epsilon transitions
    transitions: BTreeMap<(StateId, Option<char>), BTreeSet<StateId>>,
}

/// Counter for generating unique state IDs during NFA construction.
struct NfaBuilder {
    next_state: StateId,
}

impl NfaBuilder {
    fn new() -> Self {
        NfaBuilder { next_state: 0 }
    }

    /// Allocate a new unique state ID.
    fn new_state(&mut self) -> StateId {
        let s = self.next_state;
        self.next_state += 1;
        s
    }

    /// Build an NFA from a regex AST node using Thompson's construction.
    ///
    /// Each regex construct maps to an NFA fragment pattern:
    ///
    /// **Char(c):**       (s) --c--> (a)
    ///
    /// **Concat(r1,r2):** (s1)--r1-->(a1) --epsilon--> (s2)--r2-->(a2)
    ///   where s1 is the new start and a2 is the new accept
    ///
    /// **Alt(r1|r2):**    new_start --epsilon--> (s1)--r1-->(a1) --epsilon--> new_accept
    ///                     new_start --epsilon--> (s2)--r2-->(a2) --epsilon--> new_accept
    ///
    /// **Star(r*):**       new_start --epsilon--> (s)--r-->(a) --epsilon--> new_accept
    ///                     new_start --epsilon--> new_accept
    ///                     (a) --epsilon--> (s)   [loop back]
    fn build(&mut self, node: &RegexNode) -> (NfaFragment, BTreeMap<(StateId, Option<char>), BTreeSet<StateId>>) {
        let mut transitions: BTreeMap<(StateId, Option<char>), BTreeSet<StateId>> = BTreeMap::new();
        let frag = self.build_node(node, &mut transitions);
        (frag, transitions)
    }

    fn build_node(
        &mut self,
        node: &RegexNode,
        trans: &mut BTreeMap<(StateId, Option<char>), BTreeSet<StateId>>,
    ) -> NfaFragment {
        match node {
            RegexNode::Char(c) => {
                // Simple two-state NFA: start --c--> accept
                let s = self.new_state();
                let a = self.new_state();
                trans.entry((s, Some(*c))).or_default().insert(a);
                NfaFragment { start: s, accept: a }
            }
            RegexNode::CharSet(ranges) => {
                // For character sets, we use a single transition annotated with the ranges.
                // But since our NFA transitions are per-character, we'll create a fragment
                // and mark it. For the subset construction, we'll check if a char matches.
                // To keep the NFA clean, we use a "char class" state that checks membership.
                // Practical approach: use the start state with a special marker stored
                // externally, or emit many transitions.
                //
                // We'll emit one transition per character in the ranges. For compactness
                // in the DFA construction, we'll handle char sets via a special mechanism.
                let s = self.new_state();
                let a = self.new_state();
                // Store transitions for every character in the ranges.
                for &(lo, hi) in ranges {
                    for c in lo as u32..=hi as u32 {
                        if let Some(ch) = char::from_u32(c) {
                            trans.entry((s, Some(ch))).or_default().insert(a);
                        }
                    }
                }
                NfaFragment { start: s, accept: a }
            }
            RegexNode::NegCharSet(ranges) => {
                let s = self.new_state();
                let a = self.new_state();
                // Build the set of excluded characters
                let mut excluded = HashSet::new();
                for &(lo, hi) in ranges {
                    for c in lo as u32..=hi as u32 {
                        if let Some(ch) = char::from_u32(c) {
                            excluded.insert(ch);
                        }
                    }
                }
                // Transition on any printable ASCII character not in the excluded set
                for c in ' ' as u32..='~' as u32 {
                    if let Some(ch) = char::from_u32(c) {
                        if !excluded.contains(&ch) {
                            trans.entry((s, Some(ch))).or_default().insert(a);
                        }
                    }
                }
                NfaFragment { start: s, accept: a }
            }
            RegexNode::Concat(left, right) => {
                // Thompson's concatenation: link left.accept to right.start via epsilon
                let lf = self.build_node(left, trans);
                let rf = self.build_node(right, trans);
                trans.entry((lf.accept, None)).or_default().insert(rf.start);
                NfaFragment {
                    start: lf.start,
                    accept: rf.accept,
                }
            }
            RegexNode::Alt(left, right) => {
                // Thompson's alternation:
                //   new_start --eps--> left.start
                //   new_start --eps--> right.start
                //   left.accept --eps--> new_accept
                //   right.accept --eps--> new_accept
                let s = self.new_state();
                let a = self.new_state();
                let lf = self.build_node(left, trans);
                let rf = self.build_node(right, trans);
                trans.entry((s, None)).or_default().insert(lf.start);
                trans.entry((s, None)).or_default().insert(rf.start);
                trans.entry((lf.accept, None)).or_default().insert(a);
                trans.entry((rf.accept, None)).or_default().insert(a);
                NfaFragment { start: s, accept: a }
            }
            RegexNode::Star(inner) => {
                // Thompson's Kleene star:
                //   new_start --eps--> inner.start   (enter the loop)
                //   new_start --eps--> new_accept    (skip: zero occurrences)
                //   inner.accept --eps--> inner.start (loop back)
                //   inner.accept --eps--> new_accept  (exit the loop)
                let s = self.new_state();
                let a = self.new_state();
                let f = self.build_node(inner, trans);
                trans.entry((s, None)).or_default().insert(f.start);
                trans.entry((s, None)).or_default().insert(a);
                trans.entry((f.accept, None)).or_default().insert(f.start);
                trans.entry((f.accept, None)).or_default().insert(a);
                NfaFragment { start: s, accept: a }
            }
            RegexNode::Plus(inner) => {
                // r+ = r r* : concatenate the inner NFA with its Kleene star
                let f = self.build_node(inner, trans);
                let s = self.new_state();
                let a = self.new_state();
                // Connect to the inner
                trans.entry((s, None)).or_default().insert(f.start);
                // Inner's accept can loop back or exit
                trans.entry((f.accept, None)).or_default().insert(f.start);
                trans.entry((f.accept, None)).or_default().insert(a);
                NfaFragment { start: s, accept: a }
            }
            RegexNode::Optional(inner) => {
                // r? = r | epsilon
                let s = self.new_state();
                let a = self.new_state();
                let f = self.build_node(inner, trans);
                trans.entry((s, None)).or_default().insert(f.start);
                trans.entry((s, None)).or_default().insert(a);
                trans.entry((f.accept, None)).or_default().insert(a);
                NfaFragment { start: s, accept: a }
            }
            RegexNode::Repeat(inner, n) => {
                // r{n} = r repeated n times (concatenated)
                if *n == 0 {
                    let s = self.new_state();
                    let a = self.new_state();
                    trans.entry((s, None)).or_default().insert(a);
                    return NfaFragment { start: s, accept: a };
                }
                let first = self.build_node(inner, trans);
                let mut current_accept = first.accept;
                for _ in 1..*n {
                    let next = self.build_node(inner, trans);
                    trans.entry((current_accept, None)).or_default().insert(next.start);
                    current_accept = next.accept;
                }
                NfaFragment {
                    start: first.start,
                    accept: current_accept,
                }
            }
            RegexNode::RepeatRange(inner, min, max) => {
                // r{n,m} = r{n} followed by r? repeated (m-n) times
                let mut fragments = Vec::new();
                // Build min mandatory copies
                for _ in 0..*min {
                    fragments.push(self.build_node(inner, trans));
                }
                // Build (max - min) optional copies
                for _ in 0..(*max - *min) {
                    let opt_frag = self.build_node(inner, trans);
                    let s = self.new_state();
                    let a = self.new_state();
                    trans.entry((s, None)).or_default().insert(opt_frag.start);
                    trans.entry((s, None)).or_default().insert(a);
                    trans.entry((opt_frag.accept, None)).or_default().insert(a);
                    fragments.push(NfaFragment { start: s, accept: a });
                }
                // Chain all fragments
                let start = fragments[0].start;
                let mut accept = fragments[0].accept;
                for frag in &fragments[1..] {
                    trans.entry((accept, None)).or_default().insert(frag.start);
                    accept = frag.accept;
                }
                NfaFragment { start, accept }
            }
        }
    }
}

/// Build a complete NFA from a regex pattern, with a wrapper start and accept state.
fn build_nfa_from_regex(pattern: &str, _keyword_name: &str) -> Result<Nfa, String> {
    let ast = parse_regex(pattern)?;
    let mut builder = NfaBuilder::new();
    let (frag, mut transitions) = builder.build(&ast);

    // We add an overall "accept" state that the keyword's inner accept transitions to.
    // This lets us mark the accept state with the keyword name.
    let overall_accept = builder.new_state();
    transitions
        .entry((frag.accept, None))
        .or_default()
        .insert(overall_accept);

    let mut accept = BTreeSet::new();
    accept.insert(overall_accept);

    Ok(Nfa {
        num_states: builder.next_state,
        start: frag.start,
        accept,
        transitions,
    })
}

/// Build a combined NFA that recognizes any of the keywords.
/// We create a new start state with epsilon transitions to each keyword's NFA start.
fn build_combined_nfa(patterns: &[(&str, &str)]) -> Result<(Nfa, HashMap<StateId, String>), String> {
    let mut builder = NfaBuilder::new();
    let mut all_transitions: BTreeMap<(StateId, Option<char>), BTreeSet<StateId>> = BTreeMap::new();
    let mut accept_map: HashMap<StateId, String> = HashMap::new();
    let combined_start = builder.new_state();

    for &(pattern, keyword_name) in patterns {
        let ast = parse_regex(pattern)?;
        let (frag, transitions) = builder.build(&ast);

        // Merge transitions
        for (key, dests) in transitions {
            all_transitions.entry(key).or_default().extend(dests);
        }

        // Epsilon from combined start to this keyword's start
        all_transitions
            .entry((combined_start, None))
            .or_default()
            .insert(frag.start);

        // Mark accept states with the keyword name
        accept_map.insert(frag.accept, keyword_name.to_string());
    }

    let mut accept = BTreeSet::new();
    accept.extend(accept_map.keys());

    Ok((
        Nfa {
            num_states: builder.next_state,
            start: combined_start,
            accept,
            transitions: all_transitions,
        },
        accept_map,
    ))
}

// =============================================================================
// Part 3: NFA to DFA Conversion (Subset Construction)
// =============================================================================
//
// The subset construction algorithm converts an NFA into an equivalent DFA.
//
// The key idea: since an NFA can be in multiple states at once, each DFA state
// represents a *set* of NFA states. The epsilon-closure of a state is the set
// of all states reachable via epsilon transitions (including itself).
//
// Algorithm:
// 1. Start with the epsilon-closure of the NFA's start state as the initial DFA state.
// 2. For each DFA state (set of NFA states) and each input symbol:
//    a. Compute the set of NFA states reachable via that symbol.
//    b. Take the epsilon-closure of that set.
//    c. This becomes a new DFA state (or an existing one if already seen).
// 3. A DFA state is accepting if it contains any NFA accept state.
// 4. Repeat until no new DFA states are discovered.

/// A DFA state is represented as a sorted set of NFA state IDs.
type DfaStateSet = BTreeSet<StateId>;

/// The resulting DFA after subset construction.
#[derive(Debug, Serialize, Deserialize)]
struct Dfa {
    /// Number of states
    num_states: usize,
    /// Start state index
    start: usize,
    /// Accept state indices
    accept: BTreeSet<usize>,
    /// For each DFA state, the set of NFA states it represents
    state_mapping: Vec<DfaStateSet>,
    /// Transitions: (dfa_state, char) -> dfa_state
    transitions: BTreeMap<(usize, char), usize>,
    /// For each accepting DFA state, the keyword(s) it matches
    accept_keywords: BTreeMap<usize, BTreeSet<String>>,
}

/// Compute the epsilon-closure of a set of NFA states.
///
/// The epsilon-closure of a set S is the set of all NFA states reachable from
/// any state in S by following zero or more epsilon transitions.
///
/// This is computed via BFS: start with all states in S, then repeatedly
/// add states reachable via epsilon until no new states are found.
fn epsilon_closure(
    states: &BTreeSet<StateId>,
    nfa: &Nfa,
) -> BTreeSet<StateId> {
    let mut closure = states.clone();
    let mut queue: VecDeque<StateId> = states.iter().copied().collect();

    while let Some(state) = queue.pop_front() {
        // Look up epsilon transitions from this state
        if let Some(next_states) = nfa.transitions.get(&(state, None)) {
            for &next in next_states {
                if closure.insert(next) {
                    // Newly discovered state - add to queue for further exploration
                    queue.push_back(next);
                }
            }
        }
    }
    closure
}

/// Compute the set of NFA states reachable from `states` via character `c`.
///
/// This is the "move" function in subset construction:
///   move(S, c) = { t | s in S and s --c--> t in NFA }
fn nfa_move(
    states: &BTreeSet<StateId>,
    c: char,
    nfa: &Nfa,
) -> BTreeSet<StateId> {
    let mut result = BTreeSet::new();
    for &state in states {
        if let Some(next_states) = nfa.transitions.get(&(state, Some(c))) {
            result.extend(next_states);
        }
    }
    result
}

/// Perform subset construction to convert an NFA to a DFA.
///
/// Returns the DFA and a mapping from DFA state index to its NFA state set.
fn subset_construction(nfa: &Nfa, accept_map: &HashMap<StateId, String>) -> Dfa {
    // Step 1: Initial DFA state = epsilon-closure({nfa.start})
    let start_set = epsilon_closure(&BTreeSet::from([nfa.start]), nfa);

    // Map from NFA state sets to DFA state indices
    let mut state_to_index: HashMap<BTreeSet<StateId>, usize> = HashMap::new();
    let mut state_mapping: Vec<DfaStateSet> = Vec::new();
    let mut transitions: BTreeMap<(usize, char), usize> = BTreeMap::new();
    let mut accept: BTreeSet<usize> = BTreeSet::new();
    let mut accept_keywords: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();

    // Assign index 0 to the start state
    state_to_index.insert(start_set.clone(), 0);
    state_mapping.push(start_set.clone());

    // Check if start state is accepting
    if !start_set.is_disjoint(&nfa.accept) {
        accept.insert(0);
        for &s in &start_set {
            if let Some(kw) = accept_map.get(&s) {
                accept_keywords.entry(0).or_default().insert(kw.clone());
            }
        }
    }

    // Collect all input characters used in the NFA (alphabet)
    let mut alphabet: BTreeSet<char> = BTreeSet::new();
    for &(_, opt_c) in nfa.transitions.keys() {
        if let Some(c) = opt_c {
            alphabet.insert(c);
        }
    }

    // BFS over DFA states
    let mut queue: VecDeque<usize> = VecDeque::new();
    queue.push_back(0);

    while let Some(dfa_idx) = queue.pop_front() {
        let current_set = state_mapping[dfa_idx].clone();

        for &c in &alphabet {
            // move(current_set, c) then epsilon-closure
            let moved = nfa_move(&current_set, c, nfa);
            if moved.is_empty() {
                continue;
            }
            let next_set = epsilon_closure(&moved, nfa);

            // Check if this DFA state already exists
            let next_idx = if let Some(&idx) = state_to_index.get(&next_set) {
                idx
            } else {
                // Create a new DFA state
                let idx = state_mapping.len();
                state_to_index.insert(next_set.clone(), idx);
                state_mapping.push(next_set.clone());

                // Check if it's accepting
                if !next_set.is_disjoint(&nfa.accept) {
                    accept.insert(idx);
                    for &s in &next_set {
                        if let Some(kw) = accept_map.get(&s) {
                            accept_keywords.entry(idx).or_default().insert(kw.clone());
                        }
                    }
                }

                queue.push_back(idx);
                idx
            };

            transitions.insert((dfa_idx, c), next_idx);
        }
    }

    Dfa {
        num_states: state_mapping.len(),
        start: 0,
        accept,
        state_mapping,
        transitions,
        accept_keywords,
    }
}

// =============================================================================
// Part 4: DFA Minimization (Hopcroft's Algorithm - Simplified)
// =============================================================================
//
// DFA minimization produces the smallest DFA that recognizes the same language.
// The algorithm works by partitioning states into equivalence classes:
//
// 1. Initial partition: {accepting states, non-accepting states}
// 2. Refine: Two states are in the same class iff for every input symbol,
//    they transition to states in the same class.
// 3. Repeat refinement until the partition stabilizes.
// 4. Each equivalence class becomes one state in the minimal DFA.
//
// This is a simplified version of Hopcroft's algorithm that directly
// computes the partition by iteratively splitting.

/// The minimized DFA.
#[derive(Debug, Serialize, Deserialize)]
struct MinDfa {
    num_states: usize,
    start: usize,
    accept: BTreeSet<usize>,
    transitions: BTreeMap<(usize, char), usize>,
    accept_keywords: BTreeMap<usize, BTreeSet<String>>,
    /// Mapping from minimal DFA state to the original DFA state(s) it represents
    state_origins: Vec<BTreeSet<usize>>,
}

/// Minimize a DFA using partition refinement.
///
/// Algorithm:
/// 1. Partition states into accepting and non-accepting sets.
/// 2. For each partition, check if all states in it have the same behavior
///    (transition to the same partition for every input symbol).
/// 3. If not, split the partition into sub-groups with identical behavior.
/// 4. Repeat until no more splits occur.
fn minimize_dfa(dfa: &Dfa) -> MinDfa {
    // Collect the alphabet
    let mut alphabet: BTreeSet<char> = BTreeSet::new();
    for &(_, c) in dfa.transitions.keys() {
        alphabet.insert(c);
    }

    // Initial partition: accepting vs non-accepting
    let mut non_accepting = BTreeSet::<usize>::new();

    // Also distinguish accepting states by their keyword sets
    let mut keyword_partitions: HashMap<BTreeSet<String>, BTreeSet<usize>> = HashMap::new();

    for i in 0..dfa.num_states {
        if dfa.accept.contains(&i) {
            let kws = dfa
                .accept_keywords
                .get(&i)
                .cloned()
                .unwrap_or_default();
            keyword_partitions.entry(kws).or_default().insert(i);
        } else {
            non_accepting.insert(i);
        }
    }

    // Build initial partitions: one per keyword-set among accept states, plus non-accepting
    let mut partitions: Vec<BTreeSet<usize>> = Vec::new();
    for (_kws, states) in keyword_partitions {
        partitions.push(states);
    }
    if !non_accepting.is_empty() {
        partitions.push(non_accepting);
    }

    // Iteratively refine partitions
    loop {
        let mut new_partitions = Vec::new();
        let mut changed = false;

        for partition in &partitions {
            // Try to split this partition based on transition behavior
            let mut groups: HashMap<Vec<Option<usize>>, BTreeSet<usize>> = HashMap::new();

            for &state in partition {
                // Compute the "signature" of this state: for each alphabet symbol,
                // which partition does it transition to? (None if no transition)
                let mut signature = Vec::new();
                for &c in &alphabet {
                    let target_partition = if let Some(&target) = dfa.transitions.get(&(state, c))
                    {
                        // Find which partition the target state belongs to
                        partitions.iter().position(|p| p.contains(&target))
                    } else {
                        None
                    };
                    signature.push(target_partition);
                }
                groups.entry(signature).or_default().insert(state);
            }

            if groups.len() > 1 {
                changed = true;
                for (_, group) in groups {
                    new_partitions.push(group);
                }
            } else {
                new_partitions.push(partition.clone());
            }
        }

        partitions = new_partitions;
        if !changed {
            break;
        }
    }

    // Build the minimal DFA
    // Map original state -> partition index
    let mut state_to_partition: HashMap<usize, usize> = HashMap::new();
    for (idx, partition) in partitions.iter().enumerate() {
        for &state in partition {
            state_to_partition.insert(state, idx);
        }
    }

    let num_states = partitions.len();
    let start = *state_to_partition.get(&dfa.start).unwrap_or(&0);

    let mut accept = BTreeSet::new();
    let mut accept_keywords: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    let mut min_transitions: BTreeMap<(usize, char), usize> = BTreeMap::new();

    for (idx, partition) in partitions.iter().enumerate() {
        // Use a representative state from the partition
        let representative = *partition.iter().next().unwrap();

        if dfa.accept.contains(&representative) {
            accept.insert(idx);
            if let Some(kws) = dfa.accept_keywords.get(&representative) {
                accept_keywords.insert(idx, kws.clone());
            }
        }

        // Build transitions for the representative
        for &c in &alphabet {
            if let Some(&target) = dfa.transitions.get(&(representative, c)) {
                let target_partition = state_to_partition[&target];
                min_transitions.insert((idx, c), target_partition);
            }
        }
    }

    MinDfa {
        num_states,
        start,
        accept,
        transitions: min_transitions,
        accept_keywords,
        state_origins: partitions,
    }
}

// =============================================================================
// Part 5: Log Scanning
// =============================================================================
//
// To scan a log line, we run the minimal DFA over the input string:
// - Start at the DFA start state.
// - For each character, follow the transition (if any).
// - If we reach an accepting state, record the match.
// - If we get stuck (no transition), reset to the start state.
// - We also try starting from every position to find all matches.

/// A keyword match found in the log line.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Match {
    /// The matched text
    text: String,
    /// The keyword type (DATE, TIME, etc.)
    keyword: String,
    /// Start position (byte offset) in the line
    start: usize,
    /// End position (byte offset, exclusive) in the line
    end: usize,
}

/// Scan a single line using the minimal DFA, finding all keyword matches.
///
/// Strategy: for each starting position in the input, run the DFA and check
/// if we reach an accepting state. This is the standard "search" mode for
/// finite automata (as opposed to "recognition" mode which consumes the
/// entire input).
///
/// We optimize by only trying to start from positions that could potentially
/// match (i.e., word boundaries or the beginning of numbers).
fn scan_line(dfa: &MinDfa, line: &str) -> Vec<Match> {
    let chars: Vec<char> = line.chars().collect();
    let mut matches = Vec::new();

    // Try starting from each position
    for start_pos in 0..chars.len() {
        let mut state = dfa.start;
        let mut last_accept: Option<(usize, &BTreeSet<String>)> = None;

        // Run the DFA from this position
        for pos in start_pos..chars.len() {
            let c = chars[pos];
            if let Some(&next_state) = dfa.transitions.get(&(state, c)) {
                state = next_state;
                // Check if this is an accepting state
                if dfa.accept.contains(&state) {
                    if let Some(kws) = dfa.accept_keywords.get(&state) {
                        last_accept = Some((pos + 1, kws));
                    }
                }
            } else {
                // No transition - DFA gets stuck, stop trying from this start
                break;
            }
        }

        // If we found an accept state, record the longest match from this start
        if let Some((end_pos, keywords)) = last_accept {
            // Collect the matched characters into a String
            let matched_text: String = chars[start_pos..end_pos].iter().collect();

            for keyword in keywords {
                matches.push(Match {
                    text: matched_text.clone(),
                    keyword: keyword.clone(),
                    start: start_pos,
                    end: end_pos,
                });
            }
        }
    }

    // Sort matches by position, then by keyword
    matches.sort_by(|a, b| a.start.cmp(&b.start).then(a.keyword.cmp(&b.keyword)));

    // Deduplicate: keep only the longest match at each position for each keyword
    deduplicate_matches(matches)
}

/// Remove overlapping matches, keeping the longest match per keyword at each position.
///
/// When multiple matches of the same keyword type overlap (e.g., an IP address
/// "172.16.8.31" also contains matches for "72.16.8.31" and "2.16.8.31"),
/// we keep only the longest match. This is the standard approach for
/// finite automata scanning, since the DFA finds ALL possible matches
/// including those starting at interior positions of a longer match.
fn deduplicate_matches(matches: Vec<Match>) -> Vec<Match> {
    if matches.is_empty() {
        return matches;
    }

    let mut result = Vec::new();
    let mut seen: HashSet<(usize, usize, String)> = HashSet::new();

    for m in &matches {
        let key = (m.start, m.end, m.keyword.clone());
        if seen.insert(key) {
            // Check if there's a longer match for the same keyword that
            // completely covers this one (i.e., starts at the same position or earlier
            // and ends at the same position or later)
            let dominated = matches.iter().any(|other| {
                other.keyword == m.keyword
                    && other.start <= m.start
                    && other.end >= m.end
                    && other.end - other.start > m.end - m.start
            });
            if !dominated {
                result.push(m.clone());
            }
        }
    }

    result
}

// =============================================================================
// Part 6: JSON Output for Visualization
// =============================================================================

/// Complete automata information for JSON export.
#[derive(Serialize, Deserialize)]
struct AutomataReport {
    /// The keyword patterns used
    patterns: Vec<PatternInfo>,
    /// NFA structure
    nfa: NfaReport,
    /// DFA structure (before minimization)
    dfa: DfaReport,
    /// Minimized DFA structure
    min_dfa: MinDfaReport,
    /// Scanning results
    results: Vec<LineResult>,
}

#[derive(Serialize, Deserialize)]
struct PatternInfo {
    name: String,
    regex: String,
}

#[derive(Serialize, Deserialize)]
struct NfaReport {
    num_states: usize,
    start_state: usize,
    accept_states: Vec<usize>,
    transitions: Vec<TransitionReport>,
}

#[derive(Serialize, Deserialize)]
struct TransitionReport {
    from: usize,
    to: Vec<usize>,
    label: String,
}

#[derive(Serialize, Deserialize)]
struct DfaReport {
    num_states: usize,
    start_state: usize,
    accept_states: Vec<usize>,
    transitions: Vec<DfaTransitionReport>,
    state_nfa_mapping: Vec<StateMappingReport>,
}

#[derive(Serialize, Deserialize)]
struct DfaTransitionReport {
    from: usize,
    to: usize,
    label: String,
}

#[derive(Serialize, Deserialize)]
struct StateMappingReport {
    dfa_state: usize,
    nfa_states: Vec<usize>,
    is_accept: bool,
    keywords: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct MinDfaReport {
    num_states: usize,
    start_state: usize,
    accept_states: Vec<usize>,
    transitions: Vec<DfaTransitionReport>,
    state_origins: Vec<MinDfaStateReport>,
}

#[derive(Serialize, Deserialize)]
struct MinDfaStateReport {
    state: usize,
    original_dfa_states: Vec<usize>,
    is_accept: bool,
    keywords: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct LineResult {
    line_number: usize,
    input: String,
    matches: Vec<Match>,
}

/// Convert the NFA into a serializable report.
fn nfa_to_report(nfa: &Nfa) -> NfaReport {
    let mut transitions = Vec::new();
    let mut sorted_keys: Vec<_> = nfa.transitions.keys().collect();
    sorted_keys.sort();

    for (from, opt_c) in sorted_keys {
        if let Some(dests) = nfa.transitions.get(&(*from, *opt_c)) {
            let label = match opt_c {
                Some(c) => format!("'{}'", c),
                None => "epsilon".to_string(),
            };
            transitions.push(TransitionReport {
                from: *from,
                to: dests.iter().copied().collect(),
                label,
            });
        }
    }

    NfaReport {
        num_states: nfa.num_states,
        start_state: nfa.start,
        accept_states: nfa.accept.iter().copied().collect(),
        transitions,
    }
}

/// Convert the DFA into a serializable report.
fn dfa_to_report(dfa: &Dfa) -> DfaReport {
    let mut transitions = Vec::new();
    let mut sorted_keys: Vec<_> = dfa.transitions.keys().collect();
    sorted_keys.sort();

    for (from, c) in sorted_keys {
        if let Some(&to) = dfa.transitions.get(&(*from, *c)) {
            transitions.push(DfaTransitionReport {
                from: *from,
                to,
                label: format!("'{}'", c),
            });
        }
    }

    let state_nfa_mapping = dfa
        .state_mapping
        .iter()
        .enumerate()
        .map(|(i, nfa_states)| {
            let is_accept = dfa.accept.contains(&i);
            let keywords = dfa
                .accept_keywords
                .get(&i)
                .map(|kws| kws.iter().cloned().collect())
                .unwrap_or_default();
            StateMappingReport {
                dfa_state: i,
                nfa_states: nfa_states.iter().copied().collect(),
                is_accept,
                keywords,
            }
        })
        .collect();

    DfaReport {
        num_states: dfa.num_states,
        start_state: dfa.start,
        accept_states: dfa.accept.iter().copied().collect(),
        transitions,
        state_nfa_mapping,
    }
}

/// Convert the minimized DFA into a serializable report.
fn min_dfa_to_report(dfa: &MinDfa) -> MinDfaReport {
    let mut transitions = Vec::new();
    let mut sorted_keys: Vec<_> = dfa.transitions.keys().collect();
    sorted_keys.sort();

    for (from, c) in sorted_keys {
        if let Some(&to) = dfa.transitions.get(&(*from, *c)) {
            transitions.push(DfaTransitionReport {
                from: *from,
                to,
                label: format!("'{}'", c),
            });
        }
    }

    let state_origins = dfa
        .state_origins
        .iter()
        .enumerate()
        .map(|(i, origins)| {
            let is_accept = dfa.accept.contains(&i);
            let keywords = dfa
                .accept_keywords
                .get(&i)
                .map(|kws| kws.iter().cloned().collect())
                .unwrap_or_default();
            MinDfaStateReport {
                state: i,
                original_dfa_states: origins.iter().copied().collect(),
                is_accept,
                keywords,
            }
        })
        .collect();

    MinDfaReport {
        num_states: dfa.num_states,
        start_state: dfa.start,
        accept_states: dfa.accept.iter().copied().collect(),
        transitions,
        state_origins,
    }
}

// =============================================================================
// Part 7: Main Entry Point
// =============================================================================

/// Define the keyword patterns for log scanning.
///
/// Each pattern is a (regex, keyword_name) tuple. The regex uses our supported
/// subset of regex syntax. Patterns are matched against the entire log line.
fn get_keyword_patterns() -> Vec<(&'static str, &'static str)> {
    vec![
        // DATE: matches YYYY-MM-DD format (e.g., 2026-05-10)
        (r"\d{4}-\d{2}-\d{2}", "DATE"),
        // TIME: matches HH:MM:SS format (e.g., 08:17:42)
        (r"\d{2}:\d{2}:\d{2}", "TIME"),
        // LEVEL: matches standard log levels
        (r"(INFO|WARN|ERROR|DEBUG)", "LEVEL"),
        // IP: matches dotted-quad IP addresses (e.g., 172.16.8.31)
        (r"\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}", "IP"),
        // STATUS: matches status=N pattern (e.g., status=200)
        (r"status=\d+", "STATUS"),
        // USER: matches user=<word> pattern (e.g., user=root)
        (r"user=\w+", "USER"),
        // ACTION: matches common log action keywords
        (r"(Failed|Accepted|denied|allowed|timeout|refused|connected|disconnected)", "ACTION"),
    ]
}

fn main() {
    // Parse command line arguments
    let args: Vec<String> = env::args().collect();

    let (input_text, json_output_path) = match args.len() {
        1 => {
            // Read from stdin
            let mut buffer = String::new();
            io::stdin()
                .read_to_string(&mut buffer)
                .expect("Failed to read from stdin");
            (buffer, "automata_report.json".to_string())
        }
        2 => {
            // First arg: input file
            let content = fs::read_to_string(&args[1])
                .unwrap_or_else(|e| panic!("Failed to read file '{}': {}", args[1], e));
            (content, "automata_report.json".to_string())
        }
        3 => {
            // First arg: input file, second arg: JSON output path
            let content = fs::read_to_string(&args[1])
                .unwrap_or_else(|e| panic!("Failed to read file '{}': {}", args[1], e));
            (content, args[2].clone())
        }
        _ => {
            eprintln!("Usage: log-scanner [input_file] [json_output_file]");
            eprintln!("  If no input_file given, reads from stdin.");
            eprintln!("  Default JSON output: automata_report.json");
            std::process::exit(1);
        }
    };

    let patterns = get_keyword_patterns();

    // =========================================================================
    // Step 1: Build the NFA using Thompson's Construction
    // =========================================================================
    eprintln!("[1/4] Building NFA from regex patterns (Thompson's Construction)...");

    let (nfa, accept_map) = build_combined_nfa(&patterns)
        .unwrap_or_else(|e| panic!("Failed to build NFA: {}", e));

    eprintln!("      NFA has {} states", nfa.num_states);

    // =========================================================================
    // Step 2: Convert NFA to DFA using Subset Construction
    // =========================================================================
    eprintln!("[2/4] Converting NFA to DFA (Subset Construction)...");

    let dfa = subset_construction(&nfa, &accept_map);

    eprintln!("      DFA has {} states", dfa.num_states);

    // =========================================================================
    // Step 3: Minimize the DFA
    // =========================================================================
    eprintln!("[3/4] Minimizing DFA (Partition Refinement)...");

    let min_dfa = minimize_dfa(&dfa);

    eprintln!("      Minimized DFA has {} states", min_dfa.num_states);

    // =========================================================================
    // Step 4: Scan the log input
    // =========================================================================
    eprintln!("[4/4] Scanning log input...");

    let lines: Vec<&str> = input_text.lines().collect();
    let mut line_results = Vec::new();

    for (line_num, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let matches = scan_line(&min_dfa, line);
        line_results.push(LineResult {
            line_number: line_num + 1,
            input: line.to_string(),
            matches,
        });
    }

    // =========================================================================
    // Output: Print scanning results to stdout
    // =========================================================================
    println!("={:=<78}", "");
    println!(" Log Scanner Results - Automata-based Keyword Detection");
    println!("={:=<78}", "");
    println!();
    println!("Automata Statistics:");
    println!("  NFA states:           {}", nfa.num_states);
    println!("  DFA states:           {}", dfa.num_states);
    println!("  Minimized DFA states: {}", min_dfa.num_states);
    println!();

    let total_matches: usize = line_results.iter().map(|r| r.matches.len()).sum();
    println!("Total matches found: {}", total_matches);
    println!();
    println!("{:-<78}", "");

    for result in &line_results {
        println!();
        println!("Line {}: {}", result.line_number, result.input);
        if result.matches.is_empty() {
            println!("  (no matches)");
        } else {
            println!("  {:<8} {:<10} {:<6} {:<6} {}",
                "Keyword", "Text", "Start", "End", "Preview");
            println!("  {:<8} {:<10} {:<6} {:<6} {}",
                "-------", "----", "-----", "---", "-------");
            for m in &result.matches {
                let preview = if m.text.len() > 30 {
                    format!("{}...", &m.text[..27])
                } else {
                    m.text.clone()
                };
                println!("  {:<8} {:<10} {:<6} {:<6} {}",
                    m.keyword, m.text, m.start, m.end, preview);
            }
        }
    }

    println!();
    println!("{:-<78}", "");

    // =========================================================================
    // Output: Write automata report as JSON
    // =========================================================================
    let report = AutomataReport {
        patterns: patterns
            .iter()
            .map(|(regex, name)| PatternInfo {
                name: name.to_string(),
                regex: regex.to_string(),
            })
            .collect(),
        nfa: nfa_to_report(&nfa),
        dfa: dfa_to_report(&dfa),
        min_dfa: min_dfa_to_report(&min_dfa),
        results: line_results,
    };

    let json = serde_json::to_string_pretty(&report)
        .expect("Failed to serialize report to JSON");

    fs::write(&json_output_path, &json)
        .unwrap_or_else(|e| panic!("Failed to write JSON report to '{}': {}", json_output_path, e));

    eprintln!();
    eprintln!("Automata structure report written to: {}", json_output_path);
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_char() {
        let node = parse_regex("abc").unwrap();
        // Should be Concat(Concat(Char('a'), Char('b')), Char('c'))
        match node {
            RegexNode::Concat(left, right) => {
                match *left {
                    RegexNode::Concat(l2, r2) => {
                        assert!(matches!(*l2, RegexNode::Char('a')));
                        assert!(matches!(*r2, RegexNode::Char('b')));
                    }
                    _ => panic!("Expected Concat"),
                }
                assert!(matches!(*right, RegexNode::Char('c')));
            }
            _ => panic!("Expected Concat"),
        }
    }

    #[test]
    fn test_parse_alternation() {
        let node = parse_regex("a|b").unwrap();
        match node {
            RegexNode::Alt(left, right) => {
                assert!(matches!(*left, RegexNode::Char('a')));
                assert!(matches!(*right, RegexNode::Char('b')));
            }
            _ => panic!("Expected Alt"),
        }
    }

    #[test]
    fn test_parse_star() {
        let node = parse_regex("a*").unwrap();
        match node {
            RegexNode::Star(inner) => {
                assert!(matches!(*inner, RegexNode::Char('a')));
            }
            _ => panic!("Expected Star"),
        }
    }

    #[test]
    fn test_parse_digit_class() {
        let node = parse_regex(r"\d").unwrap();
        match node {
            RegexNode::CharSet(ranges) => {
                assert_eq!(ranges, vec![('0', '9')]);
            }
            _ => panic!("Expected CharSet"),
        }
    }

    #[test]
    fn test_parse_repetition() {
        let node = parse_regex(r"\d{4}").unwrap();
        match node {
            RegexNode::Repeat(inner, 4) => {
                assert!(matches!(*inner, RegexNode::CharSet(_)));
            }
            _ => panic!("Expected Repeat(_, 4), got {:?}", node),
        }
    }

    #[test]
    fn test_nfa_construction_char() {
        let nfa = build_nfa_from_regex("a", "TEST").unwrap();
        assert_eq!(nfa.num_states, 3); // start, char_accept, overall_accept
        assert!(nfa.accept.contains(&(nfa.num_states - 1)));
    }

    #[test]
    fn test_nfa_construction_alt() {
        let nfa = build_nfa_from_regex("a|b", "TEST").unwrap();
        // Alt: new_start, new_accept, a's 2 states, b's 2 states, overall_accept = 7
        assert!(nfa.num_states >= 5);
    }

    #[test]
    fn test_epsilon_closure() {
        // Build a simple NFA: s0 --eps--> s1 --'a'--> s2
        let mut transitions = BTreeMap::new();
        transitions
            .entry((0, None))
            .or_insert_with(BTreeSet::new)
            .insert(1);
        transitions
            .entry((1, Some('a')))
            .or_insert_with(BTreeSet::new)
            .insert(2);

        let nfa = Nfa {
            num_states: 3,
            start: 0,
            accept: BTreeSet::from([2]),
            transitions,
        };

        let closure = epsilon_closure(&BTreeSet::from([0]), &nfa);
        assert_eq!(closure, BTreeSet::from([0, 1]));
    }

    #[test]
    fn test_subset_construction_simple() {
        // Test with a simple regex: "a"
        let nfa = build_nfa_from_regex("a", "TEST").unwrap();
        let mut accept_map = HashMap::new();
        for &s in &nfa.accept {
            accept_map.insert(s, "TEST".to_string());
        }
        let dfa = subset_construction(&nfa, &accept_map);
        assert!(dfa.num_states > 0);
        assert!(!dfa.accept.is_empty());
    }

    #[test]
    fn test_scan_date() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let matches = scan_line(&min_dfa, "2026-05-10 something");
        let date_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "DATE").collect();
        assert!(!date_matches.is_empty());
        assert_eq!(date_matches[0].text, "2026-05-10");
    }

    #[test]
    fn test_scan_time() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let matches = scan_line(&min_dfa, "08:17:42 INFO");
        let time_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "TIME").collect();
        assert!(!time_matches.is_empty());
        assert_eq!(time_matches[0].text, "08:17:42");
    }

    #[test]
    fn test_scan_level() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        for level in &["INFO", "WARN", "ERROR", "DEBUG"] {
            let matches = scan_line(&min_dfa, level);
            let level_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "LEVEL").collect();
            assert!(
                !level_matches.is_empty(),
                "Failed to match level: {}",
                level
            );
        }
    }

    #[test]
    fn test_scan_ip() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let matches = scan_line(&min_dfa, "172.16.8.31");
        let ip_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "IP").collect();
        assert!(!ip_matches.is_empty());
        assert_eq!(ip_matches[0].text, "172.16.8.31");
    }

    #[test]
    fn test_scan_status() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let matches = scan_line(&min_dfa, "status=200");
        let status_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "STATUS").collect();
        assert!(!status_matches.is_empty());
        assert_eq!(status_matches[0].text, "status=200");
    }

    #[test]
    fn test_scan_user() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let matches = scan_line(&min_dfa, "user=root");
        let user_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "USER").collect();
        assert!(!user_matches.is_empty());
        assert_eq!(user_matches[0].text, "user=root");
    }

    #[test]
    fn test_scan_action() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let matches = scan_line(&min_dfa, "Failed password");
        let action_matches: Vec<_> = matches.iter().filter(|m| m.keyword == "ACTION").collect();
        assert!(!action_matches.is_empty());
        assert_eq!(action_matches[0].text, "Failed");
    }

    #[test]
    fn test_full_log_line() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let line = "2026-05-10 08:17:42 INFO ip=172.16.8.31 user=root status=200";
        let matches = scan_line(&min_dfa, line);

        let keywords: HashSet<&str> = matches.iter().map(|m| m.keyword.as_str()).collect();
        assert!(keywords.contains("DATE"), "Should find DATE");
        assert!(keywords.contains("TIME"), "Should find TIME");
        assert!(keywords.contains("LEVEL"), "Should find LEVEL");
        assert!(keywords.contains("IP"), "Should find IP");
        assert!(keywords.contains("USER"), "Should find USER");
        assert!(keywords.contains("STATUS"), "Should find STATUS");
    }

    #[test]
    fn test_dfa_minimization_reduces_states() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        // Minimized DFA should have fewer or equal states than the original DFA
        assert!(min_dfa.num_states <= dfa.num_states);
    }

    #[test]
    fn test_json_serialization() {
        let patterns = get_keyword_patterns();
        let (nfa, accept_map) = build_combined_nfa(&patterns).unwrap();
        let dfa = subset_construction(&nfa, &accept_map);
        let min_dfa = minimize_dfa(&dfa);

        let report = AutomataReport {
            patterns: patterns
                .iter()
                .map(|(regex, name)| PatternInfo {
                    name: name.to_string(),
                    regex: regex.to_string(),
                })
                .collect(),
            nfa: nfa_to_report(&nfa),
            dfa: dfa_to_report(&dfa),
            min_dfa: min_dfa_to_report(&min_dfa),
            results: vec![],
        };

        let json = serde_json::to_string_pretty(&report).unwrap();
        assert!(json.contains("\"num_states\""));
        assert!(json.contains("\"DATE\""));
    }
}
