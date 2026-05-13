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
        eprintln!("  cfg <file>        - Show control flow graph (DOT format)");
        eprintln!("  cfg-post <file>   - Show optimized control flow graph (DOT format)");
        eprintln!("  dag <file>        - Show DAGs for basic blocks (DOT format)");
        eprintln!("  bonus <file>      - Run bonus analysis (Liveness, Loops)");
        eprintln!("  trace <file>      - Run with execution trace");
        eprintln!("  json <file>       - Export IR as JSON");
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
        "cfg" => cmd_cfg(filename),
        "cfg-post" => cmd_cfg_post(filename),
        "dag" => cmd_dag(filename),
        "bonus" => cmd_bonus(filename),
        "trace" => cmd_trace(filename),
        "json" => cmd_json(filename),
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

fn cmd_cfg(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file: {}", e);
        process::exit(1);
    });

    match compile_to_ir(&source) {
        Ok(ir) => {
            let cfg = ir::optimize::Cfg::from_ir(&ir);
            println!("{}", cfg.to_dot());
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
        Ok(mut ir) => {
            ir::optimize::constant_fold(&mut ir);
            ir::optimize::algebraic_simplify(&mut ir);
            let cfg = ir::optimize::Cfg::from_ir(&ir);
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
        Ok(mut ir) => {
            ir::optimize::constant_fold(&mut ir);
            ir::optimize::algebraic_simplify(&mut ir);
            let cfg = ir::optimize::Cfg::from_ir(&ir);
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
        Ok(mut ir) => {
            ir::optimize::constant_fold(&mut ir);
            ir::optimize::algebraic_simplify(&mut ir);
            let cfg = ir::optimize::Cfg::from_ir(&ir);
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
