use std::env;
use std::fs;
use std::process;

mod ast;
mod error;
mod interpreter;
mod ir;
mod lexer;
mod parser;
mod semantic;
mod token;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: minic <command> <file>");
        eprintln!("Commands:");
        eprintln!("  run <file>        - Compile and run a Mini-C program");
        eprintln!("  ir <file>         - Show intermediate representation");
        eprintln!("  quads <file>      - Show quadruples");
        eprintln!("  tokens <file>     - Show tokens");
        eprintln!("  blocks <file>     - Show basic blocks (pre-optimization)");
        eprintln!("  cfg <file>        - Show control flow graph pre-optimization (DOT)");
        eprintln!("  blocks-post <file> - Show basic blocks (post-optimization)");
        eprintln!("  cfg-post <file>   - Show control flow graph post-optimization (DOT)");
        eprintln!("  dag <file>        - Show DAGs for basic blocks (DOT)");
        eprintln!("  bonus <file>      - Run bonus analysis (Liveness, Loops)");
        eprintln!("  trace <file>      - Run with execution trace");
        eprintln!("  json <file>       - Export IR as JSON");
        eprintln!("  llvm <file>       - Generate LLVM IR");
        eprintln!("  llvm-run <file>   - Compile LLVM IR and run");
        process::exit(1);
    }

    let command = &args[1];
    let filename = if args.len() > 2 { &args[2] } else { "" };

    if command == "run" && filename.is_empty() {
        eprintln!("Error: filename required for 'run' command");
        process::exit(1);
    }

    match command.as_str() {
        "run" => cmd_run(filename),
        "ir" => cmd_ir(filename),
        "quads" => cmd_quads(filename),
        "tokens" => cmd_tokens(filename),
        "blocks" => cmd_blocks(filename),
        "cfg" => cmd_cfg(filename),
        "blocks-post" => cmd_blocks_post(filename),
        "cfg-post" => cmd_cfg_post(filename),
        "dag" => cmd_dag(filename),
        "bonus" => cmd_bonus(filename),
        "trace" => cmd_trace(filename),
        "json" => cmd_json(filename),
        "llvm" => cmd_llvm(filename),
        "llvm-run" => cmd_llvm_run(filename),
        _ => {
            eprintln!("Unknown command: {}", command);
            process::exit(1);
        }
    }
}

fn cmd_run(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_and_run(&source) {
        Ok(output) => {
            for line in output {
                println!("{}", line);
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_ir(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            println!("=== Three-Address Code ===");
            print!("{}", ir.display_tac());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_quads(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            println!("=== Quadruples ===");
            print!("{}", ir.display_quadruples());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_tokens(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    let mut lexer = lexer::Lexer::new(&source);
    match lexer.tokenize() {
        Ok(tokens) => {
            println!("=== Tokens ===");
            for tok in &tokens {
                println!("{}", tok);
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_blocks(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            let mut cfg = ir::optimize::Cfg::from_ir(&ir);
            cfg.rename_blocks();
            print!("{}", cfg.display_blocks());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_cfg(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            let mut cfg = ir::optimize::Cfg::from_ir(&ir);
            cfg.rename_blocks();
            println!("{}", cfg.to_dot());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_blocks_post(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            // 1. Apply traditional optimizations on IR
            let mut optimized_ir = ir.clone();
            ir::optimize::constant_fold(&mut optimized_ir);
            ir::optimize::algebraic_simplify(&mut optimized_ir);
            ir::optimize::constant_fold_cmp(&mut optimized_ir);
            ir::optimize::propagate_constants(&mut optimized_ir);
            ir::optimize::branch_fold(&mut optimized_ir);

            // 3. Rebuild CFG from optimized IR
            let mut cfg = ir::optimize::Cfg::from_ir(&optimized_ir);

            // 4. Apply DAG-based optimization (CSE within each block)
            ir::dag::optimize_cfg_with_dag(&mut cfg);

            // 5. Eliminate dead blocks
            cfg.eliminate_dead_blocks();

            // 6. Rename blocks to b1, b2, ...
            cfg.rename_blocks();

            print!("{}", cfg.display_blocks());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_cfg_post(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            // 1. Apply traditional optimizations on IR
            let mut optimized_ir = ir.clone();
            ir::optimize::constant_fold(&mut optimized_ir);
            ir::optimize::algebraic_simplify(&mut optimized_ir);
            ir::optimize::constant_fold_cmp(&mut optimized_ir);
            ir::optimize::propagate_constants(&mut optimized_ir);
            ir::optimize::branch_fold(&mut optimized_ir);

            // 2. Build CFG from optimized IR
            let mut cfg = ir::optimize::Cfg::from_ir(&optimized_ir);

            // 3. Apply DAG-based optimization (CSE within each block)
            ir::dag::optimize_cfg_with_dag(&mut cfg);

            // 4. Eliminate dead blocks
            cfg.eliminate_dead_blocks();

            // 5. Rename blocks to b1, b2, ...
            cfg.rename_blocks();

            println!("{}", cfg.to_dot());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_dag(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            // Build CFG from original IR (pre-optimization) and generate DAGs
            let mut cfg = ir::optimize::Cfg::from_ir(&ir);
            cfg.rename_blocks();
            println!("{}", ir::dag::generate_dags_dot(&cfg));
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_bonus(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            let mut cfg = ir::optimize::Cfg::from_ir(&ir);
            cfg.rename_blocks();
            println!("{}", ir::dag::generate_bonus_report(&cfg));
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_trace(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir_program) => {
            let mut interp = interpreter::Interpreter::new(ir_program);
            match interp.run_with_trace() {
                Ok(trace) => {
                    println!("=== Execution Trace ===");
                    for step in &trace {
                        println!("PC: {} | {}", step.pc, step.instruction);
                        if let Some(output) = &step.output {
                            println!("  Output: {}", output);
                        }
                        if !step.variables.is_empty() {
                            println!("  Vars: {:?}", step.variables);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_json(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            match serde_json::to_string_pretty(&ir) {
                Ok(json) => println!("{}", json),
                Err(e) => {
                    eprintln!("Error serializing: {}", e);
                    process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_llvm(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir_program) => {
            let mut gen = ir::llvm::LlvmGenerator::new();
            let llvm_ir = gen.generate(&ir_program);
            println!("{}", llvm_ir);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_llvm_run(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir_program) => {
            let mut gen = ir::llvm::LlvmGenerator::new();
            let llvm_ir = gen.generate(&ir_program);

            let ll_path = "/tmp/minic_out.ll";
            let out_path = "/tmp/minic_out";
            fs::write(ll_path, &llvm_ir).unwrap_or_else(|e| {
                eprintln!("Error writing LLVM IR: {}", e);
                process::exit(1);
            });

            let compile_result = process::Command::new("clang")
                .args([ll_path, "-o", out_path, "-Wno-override-module"])
                .output();
            match compile_result {
                Ok(output) => {
                    if !output.status.success() {
                        eprintln!("clang compilation failed:");
                        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
                        eprintln!("\nGenerated LLVM IR:\n{}", llvm_ir);
                        process::exit(1);
                    }
                }
                Err(e) => {
                    eprintln!("Error running clang: {}", e);
                    process::exit(1);
                }
            }

            let run_result = process::Command::new(out_path)
                .stdin(process::Stdio::inherit())
                .stdout(process::Stdio::piped())
                .stderr(process::Stdio::piped())
                .output();
            match run_result {
                Ok(output) => {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    if !stdout.is_empty() {
                        print!("{}", stdout);
                    }
                    if !stderr.is_empty() {
                        eprint!("{}", stderr);
                    }
                }
                Err(e) => {
                    eprintln!("Error running compiled program: {}", e);
                    process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn compile_and_run(source: &str) -> error::Result<Vec<String>> {
    let mut lexer_inst = lexer::Lexer::new(source);
    let tokens = lexer_inst.tokenize()?;
    let mut parser_inst = parser::Parser::new(tokens);
    let program = parser_inst.parse_program()?;
    let mut analyzer = semantic::Analyzer::new();
    analyzer.analyze(&program)?;
    let mut gen = ir::gen::IrGenerator::new();
    let mut ir_program = gen.generate(&program)?;
    ir::optimize::constant_fold(&mut ir_program);
    ir::optimize::algebraic_simplify(&mut ir_program);
    ir::optimize::constant_fold_cmp(&mut ir_program);
    ir::optimize::propagate_constants(&mut ir_program);
    ir::optimize::branch_fold(&mut ir_program);
    let mut interp = interpreter::Interpreter::new(ir_program);
    interp.run()
}

fn compile_to_ir(source: &str) -> error::Result<ir::IrProgram> {
    let mut lexer_inst = lexer::Lexer::new(source);
    let tokens = lexer_inst.tokenize()?;
    let mut parser_inst = parser::Parser::new(tokens);
    let program = parser_inst.parse_program()?;
    let mut analyzer = semantic::Analyzer::new();
    analyzer.analyze(&program)?;
    let mut gen = ir::gen::IrGenerator::new();
    gen.generate(&program)
}
