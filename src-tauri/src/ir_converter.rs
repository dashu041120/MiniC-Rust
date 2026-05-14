// IR Converter — Quadruple to LLVM IR conversion (Task 4.2)
use serde::{Deserialize, Serialize};
use regex::Regex;
use std::fs;
use std::process::Command;
use std::path::PathBuf;

const PRINTF_DECLS: &str = r#"@.str = private unnamed_addr constant [4 x i8] c"%d\0A\00", align 1

declare i32 @printf(i8*, ...)"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quadruple {
    pub index: usize,
    pub op: String,
    pub arg1: String,
    pub arg2: String,
    pub result: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionStep {
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionResult {
    pub ir: String,
    pub steps: Vec<ConversionStep>,
    pub quads: Vec<Quadruple>,
    pub execution_output: Option<String>,
    pub execution_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrExample {
    pub name: String,
    pub content: String,
}

fn is_placeholder(s: &str) -> bool { s == "_" }
fn is_temp(s: &str) -> bool { s.len() >= 2 && s.starts_with('t') && s[1..].chars().all(|c| c.is_ascii_digit()) }
fn is_number(s: &str) -> bool {
    if s.is_empty() { return false; }
    let s2 = s.trim_start_matches('-');
    !s2.is_empty() && s2.chars().all(|c| c.is_ascii_digit())
}

fn parse_quad(line: &str) -> Option<Quadruple> {
    let line = line.trim();
    if line.is_empty() { return None; }
    // Support both formats: "0: (OP, ...)" and "(0) (OP, ...)"
    let re = Regex::new(r"(?:\((\d+)\)|(\d+))\s*[):]\s*\(([^,]+),\s*([^,]+),\s*([^,]+),\s*([^)]+)\)").ok()?;
    let caps = re.captures(line)?;
    let index_str = if let Some(m) = caps.get(1) { m.as_str() } else { caps.get(2)?.as_str() };
    Some(Quadruple {
        index: index_str.parse().ok()?,
        op: caps[3].trim().to_string(),
        arg1: caps[4].trim().to_string(),
        arg2: caps[5].trim().to_string(),
        result: caps[6].trim().to_string(),
    })
}

fn convert(quads: &[Quadruple]) -> (String, Vec<ConversionStep>) {
    let mut steps = Vec::new();
    let mut output = Vec::new();

    // Check if we need printf
    let has_print = quads.iter().any(|q| q.op == "PRINT");

    // Collect regular variables
    let mut regular_vars: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for q in quads {
        for val in [&q.arg1, &q.arg2, &q.result] {
            if !is_placeholder(val) && !is_temp(val) && !is_number(val) {
                regular_vars.insert(val.clone());
            }
        }
    }

    let temps: Vec<String> = quads.iter()
        .filter(|q| is_temp(&q.result))
        .map(|q| q.result.clone())
        .collect();

    steps.push(ConversionStep {
        title: "Identify Variables".into(),
        detail: format!("Regular (alloca): {:?}\nTemporary (SSA): {:?}",
            regular_vars.iter().collect::<Vec<_>>(), temps),
    });

    // Basic block boundaries
    let mut jump_targets: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    let mut jump_indices: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();

    for q in quads {
        if q.op.starts_with('J') {
            jump_indices.insert(q.index);
            if let Ok(target) = q.result.parse::<usize>() {
                jump_targets.insert(target);
            }
        }
    }

    let mut block_starts: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    block_starts.insert(0);
    block_starts.extend(&jump_targets);
    for j in &jump_indices {
        block_starts.insert(j + 1);
    }

    steps.push(ConversionStep {
        title: "Basic Block Boundaries".into(),
        detail: format!("Jump instructions: {:?}\nJump targets: {:?}\nBlock starts: {:?}",
            jump_indices, jump_targets, block_starts),
    });

    // Generate IR
    if has_print {
        output.push(PRINTF_DECLS.to_string());
        output.push(String::new());
    }
    output.push("define i32 @main() {".into());
    output.push("entry:".into());
    for var in &regular_vars {
        output.push(format!("  %{} = alloca i32", var));
    }
    
    steps.push(ConversionStep {
        title: "alloca Instructions".into(),
        detail: regular_vars.iter().map(|v| format!("  %{} = alloca i32", v)).collect::<Vec<_>>().join("\n"),
    });
    
    let mut load_counter: usize = 1;
    let mut cmp_counter: usize = 1;
    
    let emit_load = |arg: &str, output: &mut Vec<String>, load_counter: &mut usize| -> String {
        if is_number(arg) {
            arg.to_string()
        } else if is_temp(arg) {
            format!("%{}", arg)
        } else {
            let reg = format!("%v{}", *load_counter);
            *load_counter += 1;
            output.push(format!("  {} = load i32, ptr %{}", reg, arg));
            reg
        }
    };
    
    for q in quads {
        if q.index != 0 && block_starts.contains(&q.index) {
            output.push(format!("L{}:", q.index));
        }
        
        if q.op == "=" {
            let src = &q.arg1;
            let dst = &q.result;
            
            if is_number(src) {
                if is_temp(dst) {
                    output.push(format!("  %{} = add i32 {}, 0", dst, src));
                } else {
                    output.push(format!("  store i32 {}, ptr %{}", src, dst));
                }
            } else if is_temp(src) {
                if is_temp(dst) {
                    output.push(format!("  %{} = add i32 %{}, 0", dst, src));
                } else {
                    output.push(format!("  store i32 %{}, ptr %{}", src, dst));
                }
            } else {
                let reg = format!("%v{}", load_counter);
                load_counter += 1;
                output.push(format!("  {} = load i32, ptr %{}", reg, src));
                if is_temp(dst) {
                    output.push(format!("  %{} = add i32 {}, 0", dst, reg));
                } else {
                    output.push(format!("  store i32 {}, ptr %{}", reg, dst));
                }
            }
            
            steps.push(ConversionStep {
                title: format!("Quad {}: (=, {}, _, {})", q.index, q.arg1, q.result),
                detail: format!("Assignment: {}", if !is_temp(dst) { "store" } else { "add X, 0 (move)" }),
            });
            
        } else if ["+", "-", "*", "/"].contains(&q.op.as_str()) {
            let llvm_op = match q.op.as_str() {
                "+" => "add", "-" => "sub", "*" => "mul", "/" => "sdiv", _ => "add",
            };
            let left = emit_load(&q.arg1, &mut output, &mut load_counter);
            let right = emit_load(&q.arg2, &mut output, &mut load_counter);
            
            if is_temp(&q.result) {
                output.push(format!("  %{} = {} i32 {}, {}", q.result, llvm_op, left, right));
            } else {
                let reg = format!("%v{}", load_counter);
                load_counter += 1;
                output.push(format!("  {} = {} i32 {}, {}", reg, llvm_op, left, right));
                output.push(format!("  store i32 {}, ptr %{}", reg, q.result));
            }
            
            steps.push(ConversionStep {
                title: format!("Quad {}: ({}, {}, {}, {})", q.index, q.op, q.arg1, q.arg2, q.result),
                detail: format!("Arithmetic: {}\n  Left: {}\n  Right: {}", llvm_op, left, right),
            });
            
        } else if q.op.starts_with('J') && q.op != "J" {
            let pred = match q.op.as_str() {
                "J>" => "sgt", "J<" => "slt", "J>=" => "sge", "J<=" => "sle",
                "J==" => "eq", "J!=" => "ne", _ => "eq",
            };
            let left = emit_load(&q.arg1, &mut output, &mut load_counter);
            let right = emit_load(&q.arg2, &mut output, &mut load_counter);
            let cmp_reg = format!("%cmp{}", cmp_counter);
            cmp_counter += 1;
            output.push(format!("  {} = icmp {} i32 {}, {}", cmp_reg, pred, left, right));
            let target: usize = q.result.parse().unwrap_or(0);
            let fallthrough = q.index + 1;
            output.push(format!("  br i1 {}, label %L{}, label %L{}", cmp_reg, target, fallthrough));
            
            steps.push(ConversionStep {
                title: format!("Quad {}: ({}, {}, {}, {})", q.index, q.op, q.arg1, q.arg2, q.result),
                detail: format!("Conditional: icmp {}\n  True: L{}\n  False: L{}", pred, target, fallthrough),
            });
            
        } else if q.op == "J" {
            let target: usize = q.result.parse().unwrap_or(0);
            output.push(format!("  br label %L{}", target));
            
            steps.push(ConversionStep {
                title: format!("Quad {}: (J, _, _, {})", q.index, q.result),
                detail: format!("Unconditional jump: br label %L{}", target),
            });
            
        } else if q.op == "return" {
            let val = emit_load(&q.arg1, &mut output, &mut load_counter);
            output.push(format!("  ret i32 {}", val));

            steps.push(ConversionStep {
                title: format!("Quad {}: (return, {}, _, _)", q.index, q.arg1),
                detail: format!("Return: ret i32 {}", val),
            });

        } else if q.op == "PRINT" {
            let val = emit_load(&q.arg1, &mut output, &mut load_counter);
            output.push(format!("  call i32 (i8*, ...) @printf(i8* @.str, i32 {})", val));

            steps.push(ConversionStep {
                title: format!("Quad {}: (PRINT, {}, _, _)", q.index, q.arg1),
                detail: format!("Print: call printf(i8* @.str, i32 {})", val),
            });

        } else {
            output.push(format!("  ; unsupported: {}", q.op));
        }
        
        // Add fallthrough branch to next block if needed
        let is_terminator = q.op.starts_with('J') || q.op == "return";
        if !is_terminator {
            let next_idx = q.index + 1;
            if block_starts.contains(&next_idx) && quads.iter().any(|q2| q2.index == next_idx) {
                output.push(format!("  br label %L{}", next_idx));
            }
        }
    }
    
    output.push("}".into());
    (output.join("\n"), steps)
}

fn execute_llvm_ir(ir: &str) -> Result<String, String> {
    let ll_path = "/tmp/minic_converter.ll";
    let out_path = "/tmp/minic_converter";

    fs::write(ll_path, ir).map_err(|e| format!("Failed to write LLVM IR: {}", e))?;

    let compile_output = Command::new("clang")
        .args([ll_path, "-o", out_path, "-Wno-override-module"])
        .output()
        .map_err(|e| format!("Failed to run clang: {}", e))?;

    if !compile_output.status.success() {
        let stderr = String::from_utf8_lossy(&compile_output.stderr).to_string();
        return Err(format!("clang compilation failed:\n{}", stderr));
    }

    let run_output = Command::new(out_path)
        .output()
        .map_err(|e| format!("Failed to run compiled program: {}", e))?;

    let stdout = String::from_utf8_lossy(&run_output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&run_output.stderr).to_string();

    let mut result = String::new();
    if !stdout.is_empty() {
        result.push_str(&stdout);
    }
    if !stderr.is_empty() {
        if !result.is_empty() {
            result.push('\n');
        }
        result.push_str(&stderr);
    }

    Ok(result)
}

#[tauri::command]
pub fn convert_quads_to_ir(text: String) -> Result<ConversionResult, String> {
    let quads: Vec<Quadruple> = text.lines()
        .filter_map(|line| parse_quad(line))
        .collect();

    if quads.is_empty() {
        return Err("Cannot parse quadruples. Format: N: (OP, arg1, arg2, result)".into());
    }

    let (ir, steps) = convert(&quads);

    let (execution_output, execution_error) = match execute_llvm_ir(&ir) {
        Ok(output) => (Some(output), None),
        Err(e) => (None, Some(e)),
    };

    Ok(ConversionResult {
        ir,
        steps,
        quads,
        execution_output,
        execution_error,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeConversionResult {
    pub quads_text: String,
    pub quads: Vec<Quadruple>,
    pub ir: String,
    pub execution_output: Option<String>,
    pub execution_error: Option<String>,
}

fn find_compiler() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("../target/release/minic"),
        PathBuf::from("../target/debug/minic"),
        PathBuf::from("target/release/minic"),
        PathBuf::from("target/debug/minic"),
    ];
    for c in &candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }
    None
}

fn run_compiler_command(command: &str, source: &str) -> Result<String, String> {
    let compiler = find_compiler().ok_or("minic binary not found. Run: cargo build --release")?;

    let tmp_path = "/tmp/minic_converter_input.mini";
    fs::write(tmp_path, source).map_err(|e| format!("Failed to write temp file: {}", e))?;

    let output = Command::new(&compiler)
        .arg(command)
        .arg(tmp_path)
        .output()
        .map_err(|e| format!("Failed to run compiler: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() && !stderr.is_empty() {
        return Err(stderr);
    }

    Ok(stdout)
}

#[tauri::command]
pub fn compile_code_to_llvm(code: String) -> Result<CodeConversionResult, String> {
    // Step 1: Compile code to quadruples
    let quads_text = run_compiler_command("quads", &code)?;

    // Step 2: Parse quadruples
    let quads: Vec<Quadruple> = quads_text.lines()
        .filter_map(|line| parse_quad(line))
        .collect();

    if quads.is_empty() {
        return Err("Failed to generate quadruples from code".into());
    }

    // Step 3: Convert quadruples to LLVM IR
    let (ir, _steps) = convert(&quads);

    // Step 4: Execute LLVM IR
    let (execution_output, execution_error) = match execute_llvm_ir(&ir) {
        Ok(output) => (Some(output), None),
        Err(e) => (None, Some(e)),
    };

    Ok(CodeConversionResult {
        quads_text,
        quads,
        ir,
        execution_output,
        execution_error,
    })
}

#[tauri::command]
pub fn list_ir_examples() -> Vec<IrExample> {
    vec![
        IrExample {
            name: "Basic Arithmetic".into(),
            content: "int main() {\n    int a = 10;\n    int b = 20;\n    int c = a + b;\n    print(c);\n    return 0;\n}".into(),
        },
        IrExample {
            name: "Conditional (max)".into(),
            content: "int main() {\n    int a = 10;\n    int b = 20;\n    int max;\n    if (a > b) {\n        max = a;\n    } else {\n        max = b;\n    }\n    print(max);\n    return 0;\n}".into(),
        },
        IrExample {
            name: "Loop Sum (1..5)".into(),
            content: "int main() {\n    int i = 1;\n    int sum = 0;\n    while (i <= 5) {\n        sum = sum + i;\n        i = i + 1;\n    }\n    print(sum);\n    return 0;\n}".into(),
        },
        IrExample {
            name: "Fibonacci (10 terms)".into(),
            content: "int main() {\n    int a = 0;\n    int b = 1;\n    int i = 0;\n    while (i < 10) {\n        print(a);\n        int temp = a + b;\n        a = b;\n        b = temp;\n        i = i + 1;\n    }\n    return 0;\n}".into(),
        },
        IrExample {
            name: "Factorial".into(),
            content: "int main() {\n    int n = 5;\n    int result = 1;\n    int i = 1;\n    while (i <= n) {\n        result = result * i;\n        i = i + 1;\n    }\n    print(result);\n    return 0;\n}".into(),
        },
    ]
}
