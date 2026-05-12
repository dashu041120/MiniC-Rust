/// Mini-C Compiler
/// A small C-like language compiler with interpreter backend
///
/// Author: Student
/// Created: 2026-05-12

pub mod ast;
pub mod error;
pub mod interpreter;
pub mod ir;
pub mod lexer;
pub mod parser;
pub mod semantic;
pub mod token;

/// Compile and run a source program
pub fn compile_and_run(source: &str) -> error::Result<Vec<String>> {
    // Lexical analysis
    let mut lexer = lexer::Lexer::new(source);
    let tokens = lexer.tokenize()?;

    // Parsing
    let mut parser = parser::Parser::new(tokens);
    let program = parser.parse_program()?;

    // Semantic analysis
    let mut analyzer = semantic::Analyzer::new();
    analyzer.analyze(&program)?;

    // IR generation
    let mut gen = ir::gen::IrGenerator::new();
    let mut ir_program = gen.generate(&program)?;

    // Optimization
    ir::optimize::constant_fold(&mut ir_program);
    ir::optimize::algebraic_simplify(&mut ir_program);

    // Interpretation
    let mut interp = interpreter::Interpreter::new(ir_program);
    interp.run()
}

/// Compile to IR without running
pub fn compile_to_ir(source: &str) -> error::Result<ir::IrProgram> {
    let mut lexer = lexer::Lexer::new(source);
    let tokens = lexer.tokenize()?;

    let mut parser = parser::Parser::new(tokens);
    let program = parser.parse_program()?;

    let mut analyzer = semantic::Analyzer::new();
    analyzer.analyze(&program)?;

    let mut gen = ir::gen::IrGenerator::new();
    let ir_program = gen.generate(&program)?;

    Ok(ir_program)
}
