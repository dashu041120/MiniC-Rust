// Four-tuple (quadruple) to LLVM IR converter
// Part 4.2 of the compiler course design project.
//
// Reads quadruples from stdin or a file argument and outputs LLVM IR to stdout.
//
// Supported operations:
//   =       -> store (for regular variables)
//   +, -, *, / -> add, sub, mul, sdiv
//   return  -> ret
//   J>, J<, J>=, J<=, J==, J!= -> icmp + br (conditional branch)
//   J       -> br (unconditional branch)
//
// Variable handling:
//   - Regular variables (a, b, c, max, ...) get alloca in the entry block
//   - Temporary variables (t1, t2, ...) are SSA values, no alloca needed
//   - Before reading a regular variable, a load instruction is emitted
//   - For assignment to a regular variable, a store instruction is emitted
//
// Basic block handling:
//   - Index 0 always starts in the "entry" block
//   - Jump targets start new basic blocks (L{target_index})
//   - The instruction after a jump also starts a new basic block
//   - Non-terminator instructions before a block boundary get implicit fall-through branches

use std::collections::{BTreeSet, HashSet};
use std::env;
use std::fs;
use std::io::{self, Read};

// ---------------------------------------------------------------------------
// Data structures
// ---------------------------------------------------------------------------

/// A single quadruple: (op, arg1, arg2, result)
#[derive(Debug, Clone)]
struct Quadruple {
    /// The sequential index of this quadruple (e.g. 0, 1, 2, ...)
    index: usize,
    /// The operation (e.g. "=", "+", "J>", "return", ...)
    op: String,
    /// First operand (or "_" if unused)
    arg1: String,
    /// Second operand (or "_" if unused)
    arg2: String,
    /// Result / target (variable name, temp name, or jump target index)
    result: String,
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// Parse a single line of quadruple input.
///
/// Expected format: `N: (op, arg1, arg2, result)`
/// Example: `0: (=, 10, _, a)`
fn parse_line(line: &str) -> Option<Quadruple> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }

    // Split on the first ':' to separate index from the rest
    let colon_pos = line.find(':')?;
    let index: usize = line[..colon_pos].trim().parse().ok()?;
    let rest = line[colon_pos + 1..].trim();

    // Strip the surrounding parentheses
    let rest = rest.strip_prefix('(')?.strip_suffix(')')?;

    // Split the four comma-separated fields
    let fields: Vec<&str> = rest.split(',').map(|s| s.trim()).collect();
    if fields.len() != 4 {
        eprintln!("Warning: expected 4 fields, got {} in line: {}", fields.len(), line);
        return None;
    }

    Some(Quadruple {
        index,
        op: fields[0].to_string(),
        arg1: fields[1].to_string(),
        arg2: fields[2].to_string(),
        result: fields[3].to_string(),
    })
}

/// Parse all quadruples from the input text.
fn parse_quadruples(input: &str) -> Vec<Quadruple> {
    input
        .lines()
        .filter_map(parse_line)
        .collect()
}

// ---------------------------------------------------------------------------
// Helpers for value classification
// ---------------------------------------------------------------------------

/// Returns true if the string is the placeholder "_".
fn is_placeholder(s: &str) -> bool {
    s == "_"
}

/// Returns true if the string looks like a temporary variable name (t1, t2, t123, ...).
fn is_temp(s: &str) -> bool {
    if s.len() < 2 {
        return false;
    }
    s.starts_with('t') && s[1..].chars().all(|c| c.is_ascii_digit())
}

/// Returns true if the string is a plain integer literal.
fn is_number(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    // Allow optional leading minus for completeness
    let s = s.strip_prefix('-').unwrap_or(s);
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

// ---------------------------------------------------------------------------
// IR generation helpers
// ---------------------------------------------------------------------------

/// Emit a `load` instruction for a regular variable and return the new register name.
///
/// If `arg` is already a number literal or a temp, no load is needed and the
/// appropriate formatted value is returned directly.
///
/// For a regular variable, a `load` is emitted and a fresh virtual register
/// name (e.g. `%v3`) is returned.
fn emit_load_or_value(
    arg: &str,
    load_counter: &mut usize,
    output: &mut String,
) -> String {
    if is_number(arg) {
        // Integer constant -- used directly in instructions
        arg.to_string()
    } else if is_temp(arg) {
        // Temporary (SSA value) -- referenced directly by name
        format!("%{}", arg)
    } else {
        // Regular variable stored on the stack -- emit a load
        let reg = format!("%v{}", load_counter);
        *load_counter += 1;
        output.push_str(&format!("  {} = load i32, ptr %{}\n", reg, arg));
        reg
    }
}

/// Load two operands and return their formatted register/value strings.
fn emit_load_pair(
    arg1: &str,
    arg2: &str,
    load_counter: &mut usize,
    output: &mut String,
) -> (String, String) {
    let left = emit_load_or_value(arg1, load_counter, output);
    let right = emit_load_or_value(arg2, load_counter, output);
    (left, right)
}

// ---------------------------------------------------------------------------
// Main conversion logic
// ---------------------------------------------------------------------------

/// Convert a slice of parsed quadruples into LLVM IR text.
fn convert_to_llvm_ir(quads: &[Quadruple]) -> String {
    let mut output = String::new();

    // -----------------------------------------------------------------------
    // Step 1: Collect regular (non-temp, non-constant) variables.
    //         These need `alloca` instructions in the entry block.
    // -----------------------------------------------------------------------
    let mut regular_vars = BTreeSet::new();
    for q in quads {
        for val in &[&q.arg1, &q.arg2, &q.result] {
            if !is_placeholder(val) && !is_temp(val) && !is_number(val) {
                regular_vars.insert(val.to_string());
            }
        }
    }

    // -----------------------------------------------------------------------
    // Step 2: Identify basic block boundaries.
    //
    // A new basic block starts at:
    //   - index 0 (the entry block)
    //   - any jump target
    //   - the instruction immediately after a jump (fall-through successor)
    //
    // We also collect which indices are jump instructions so we know which
    // quads act as block terminators.
    // -----------------------------------------------------------------------
    let mut jump_targets = BTreeSet::new(); // indices that are targets of jumps
    let mut jump_indices = HashSet::new();   // indices that ARE jump instructions

    for q in quads {
        if q.op.starts_with('J') {
            jump_indices.insert(q.index);
            if let Ok(target) = q.result.parse::<usize>() {
                jump_targets.insert(target);
            }
        }
    }

    // Compute the set of quadruple indices that begin a new basic block.
    let mut block_starts = BTreeSet::new();
    block_starts.insert(0); // entry block always starts at index 0
    for &t in &jump_targets {
        block_starts.insert(t);
    }
    for &j in &jump_indices {
        // The instruction right after a jump starts a new block (fall-through)
        block_starts.insert(j + 1);
    }

    // -----------------------------------------------------------------------
    // Step 3: Emit LLVM IR.
    // -----------------------------------------------------------------------

    // Function header
    output.push_str("define i32 @main() {\n");

    // Entry label (the first block is always named "entry" in LLVM)
    output.push_str("entry:\n");

    // Emit alloca instructions for every regular variable.
    // In LLVM, allocas should live in the entry block.
    for var in &regular_vars {
        output.push_str(&format!("  %{} = alloca i32\n", var));
    }

    // Virtual register counters for generating unique names.
    // load_counter: for %v1, %v2, ... (results of load instructions)
    // cmp_counter:  for %cmp1, %cmp2, ... (results of icmp instructions)
    let mut load_counter: usize = 1;
    let mut cmp_counter: usize = 1;

    // Iterate over each quadruple and emit the corresponding IR.
    for q in quads {
        // -- Emit basic block label if this quad starts a new block.
        //    Index 0 uses the "entry" label already emitted above.
        if q.index != 0 && block_starts.contains(&q.index) {
            output.push_str(&format!("L{}:\n", q.index));
        }

        // -- Emit IR for this quadruple based on its operation. --
        match q.op.as_str() {
            // ===========================================================
            // Assignment: (=, value, _, target)
            //   value can be a number, a temp, or a regular variable.
            //   target can be a regular variable or (rarely) a temp.
            // ===========================================================
            "=" => {
                let value_repr = if is_number(&q.arg1) {
                    // Constant value: format as "i32 42"
                    format!("i32 {}", q.arg1)
                } else if is_temp(&q.arg1) {
                    // SSA temporary: use directly
                    format!("i32 %{}", q.arg1)
                } else {
                    // Regular variable: load it first
                    let reg = format!("%v{}", load_counter);
                    load_counter += 1;
                    output.push_str(&format!("  {} = load i32, ptr %{}\n", reg, q.arg1));
                    format!("i32 {}", reg)
                };

                if is_temp(&q.result) {
                    // Rare case: assigning to a temp via "=".
                    // Since temps are SSA values, we create one using the
                    // "add X, 0" idiom (effectively a move / materialize).
                    if is_number(&q.arg1) {
                        output.push_str(&format!(
                            "  %{} = add i32 {}, 0\n",
                            q.result, q.arg1
                        ));
                    } else if is_temp(&q.arg1) {
                        output.push_str(&format!(
                            "  %{} = add i32 %{}, 0\n",
                            q.result, q.arg1
                        ));
                    } else {
                        // arg1 is a regular variable -- already loaded above
                        let loaded = format!("%v{}", load_counter - 1); // the register we just created
                        output.push_str(&format!(
                            "  %{} = add i32 {}, 0\n",
                            q.result, loaded
                        ));
                    }
                } else {
                    // Normal case: store into a regular variable's alloca
                    output.push_str(&format!("  store {}, ptr %{}\n", value_repr, q.result));
                }
            }

            // ===========================================================
            // Arithmetic: (+, a, b, t1)  etc.
            //   Load operands if they are regular variables, then compute.
            //   The result is stored in an SSA register.
            // ===========================================================
            "+" | "-" | "*" | "/" => {
                let llvm_op = match q.op.as_str() {
                    "+" => "add",
                    "-" => "sub",
                    "*" => "mul",
                    "/" => "sdiv",
                    _ => unreachable!(),
                };

                let (left, right) =
                    emit_load_pair(&q.arg1, &q.arg2, &mut load_counter, &mut output);

                if is_temp(&q.result) {
                    // Result is a temp (SSA value) -- direct assignment
                    output.push_str(&format!(
                        "  %{} = {} i32 {}, {}\n",
                        q.result, llvm_op, left, right
                    ));
                } else {
                    // Result is a regular variable -- compute into a fresh
                    // register, then store.
                    let reg = format!("%v{}", load_counter);
                    load_counter += 1;
                    output.push_str(&format!(
                        "  {} = {} i32 {}, {}\n",
                        reg, llvm_op, left, right
                    ));
                    output.push_str(&format!("  store i32 {}, ptr %{}\n", reg, q.result));
                }
            }

            // ===========================================================
            // Conditional jump: (J>, a, b, target) etc.
            //   Load both operands, emit an icmp, then a conditional br.
            //   The true branch goes to L{target}, the false branch
            //   (fall-through) goes to L{index+1}.
            // ===========================================================
            "J>" | "J<" | "J>=" | "J<=" | "J==" | "J!=" => {
                let icmp_pred = match q.op.as_str() {
                    "J>"  => "sgt",
                    "J<"  => "slt",
                    "J>=" => "sge",
                    "J<=" => "sle",
                    "J==" => "eq",
                    "J!=" => "ne",
                    _ => unreachable!(),
                };

                let (left, right) =
                    emit_load_pair(&q.arg1, &q.arg2, &mut load_counter, &mut output);

                let cmp_reg = format!("%cmp{}", cmp_counter);
                cmp_counter += 1;
                output.push_str(&format!(
                    "  {} = icmp {} i32 {}, {}\n",
                    cmp_reg, icmp_pred, left, right
                ));

                // Parse the jump target index
                let target: usize = q.result.parse().unwrap_or(0);
                let fallthrough = q.index + 1;

                output.push_str(&format!(
                    "  br i1 {}, label %L{}, label %L{}\n",
                    cmp_reg, target, fallthrough
                ));
            }

            // ===========================================================
            // Unconditional jump: (J, _, _, target)
            // ===========================================================
            "J" => {
                let target: usize = q.result.parse().unwrap_or(0);
                output.push_str(&format!("  br label %L{}\n", target));
            }

            // ===========================================================
            // Return: (return, value, _, _)
            //   Load the value if needed, then emit ret.
            // ===========================================================
            "return" => {
                if is_number(&q.arg1) {
                    output.push_str(&format!("  ret i32 {}\n", q.arg1));
                } else if is_temp(&q.arg1) {
                    output.push_str(&format!("  ret i32 %{}\n", q.arg1));
                } else {
                    let reg = format!("%v{}", load_counter);
                    load_counter += 1;
                    output.push_str(&format!("  {} = load i32, ptr %{}\n", reg, q.arg1));
                    output.push_str(&format!("  ret i32 {}\n", reg));
                }
            }

            // ===========================================================
            // Unknown / unsupported op
            // ===========================================================
            _ => {
                output.push_str(&format!("  ; unsupported operation: {}\n", q.op));
            }
        }

        // -- Handle fall-through for non-terminator instructions. --
        // If the current quad is NOT a block terminator (not a jump, not a
        // return) and the NEXT quad begins a new basic block, we need to
        // emit an explicit fall-through branch.
        let is_terminator = q.op.starts_with('J') || q.op == "return";
        if !is_terminator {
            let next_index = q.index + 1;
            // Only emit fall-through if the next index is a known block start
            // and the next quadruple actually exists.
            if block_starts.contains(&next_index) && quads.iter().any(|q2| q2.index == next_index)
            {
                output.push_str(&format!("  br label %L{}\n", next_index));
            }
        }
    }

    // Close the function
    output.push_str("}\n");

    output
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    // Read input from a file argument or from stdin.
    let input = if let Some(filename) = env::args().nth(1) {
        fs::read_to_string(&filename).unwrap_or_else(|e| {
            eprintln!("Error reading file '{}': {}", filename, e);
            std::process::exit(1);
        })
    } else {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf).unwrap_or_else(|e| {
            eprintln!("Error reading stdin: {}", e);
            std::process::exit(1);
        });
        buf
    };

    // Parse quadruples
    let quads = parse_quadruples(&input);
    if quads.is_empty() {
        eprintln!("No valid quadruples found in input.");
        std::process::exit(1);
    }

    // Convert to LLVM IR and print to stdout
    let ir = convert_to_llvm_ir(&quads);
    print!("{}", ir);
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: parse input, convert, and compare (ignoring leading/trailing whitespace).
    fn assert_ir(input: &str, expected: &str) {
        let quads = parse_quadruples(input);
        let ir = convert_to_llvm_ir(&quads);
        // Normalize: trim each line and rejoin, to ignore indentation differences
        let normalize = |s: &str| -> String {
            s.lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(normalize(&ir), normalize(expected));
    }

    #[test]
    fn test_simple_arithmetic() {
        let input = "\
0: (=, 10, _, a)
1: (=, 20, _, b)
2: (+, a, b, t1)
3: (=, t1, _, c)
4: (return, c, _, _)
";
        let expected = "\
define i32 @main() {
entry:
  %a = alloca i32
  %b = alloca i32
  %c = alloca i32
  store i32 10, ptr %a
  store i32 20, ptr %b
  %v1 = load i32, ptr %a
  %v2 = load i32, ptr %b
  %t1 = add i32 %v1, %v2
  store i32 %t1, ptr %c
  %v3 = load i32, ptr %c
  ret i32 %v3
}
";
        assert_ir(input, expected);
    }

    #[test]
    fn test_conditional_jump() {
        let input = "\
0: (=, 10, _, a)
1: (=, 20, _, b)
2: (J>, a, b, 4)
3: (J, _, _, 6)
4: (=, a, _, max)
5: (J, _, _, 7)
6: (=, b, _, max)
7: (return, max, _, _)
";
        let expected = "\
define i32 @main() {
entry:
  %a = alloca i32
  %b = alloca i32
  %max = alloca i32
  store i32 10, ptr %a
  store i32 20, ptr %b
  %v1 = load i32, ptr %a
  %v2 = load i32, ptr %b
  %cmp1 = icmp sgt i32 %v1, %v2
  br i1 %cmp1, label %L4, label %L3
L3:
  br label %L6
L4:
  %v3 = load i32, ptr %a
  store i32 %v3, ptr %max
  br label %L7
L6:
  %v4 = load i32, ptr %b
  store i32 %v4, ptr %max
  br label %L7
L7:
  %v5 = load i32, ptr %max
  ret i32 %v5
}
";
        assert_ir(input, expected);
    }

    #[test]
    fn test_all_arithmetic_ops() {
        let input = "\
0: (=, 10, _, x)
1: (=, 3, _, y)
2: (+, x, y, t1)
3: (-, x, y, t2)
4: (*, x, y, t3)
5: (/, x, y, t4)
6: (return, t1, _, _)
";
        let quads = parse_quadruples(input);
        let ir = convert_to_llvm_ir(&quads);
        assert!(ir.contains("%t1 = add i32"));
        assert!(ir.contains("%t2 = sub i32"));
        assert!(ir.contains("%t3 = mul i32"));
        assert!(ir.contains("%t4 = sdiv i32"));
        assert!(ir.contains("ret i32 %t1"));
    }

    #[test]
    fn test_return_constant() {
        let input = "0: (return, 42, _, _)\n";
        let quads = parse_quadruples(input);
        let ir = convert_to_llvm_ir(&quads);
        assert!(ir.contains("ret i32 42"));
    }

    #[test]
    fn test_parse_quadruple_line() {
        let q = parse_line("5: (+, a, b, t1)").unwrap();
        assert_eq!(q.index, 5);
        assert_eq!(q.op, "+");
        assert_eq!(q.arg1, "a");
        assert_eq!(q.arg2, "b");
        assert_eq!(q.result, "t1");
    }

    #[test]
    fn test_helper_functions() {
        assert!(is_placeholder("_"));
        assert!(!is_placeholder("a"));
        assert!(is_temp("t1"));
        assert!(is_temp("t123"));
        assert!(!is_temp("a"));
        assert!(!is_temp("temp"));
        assert!(is_number("42"));
        assert!(is_number("0"));
        assert!(!is_number("a"));
        assert!(!is_number("t1"));
    }
}
