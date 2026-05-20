// Mini-C Compiler Suite — Tauri Backend
// Wraps the existing compiler (minic) and implements log scanner + IR converter

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod ir_converter;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            // Compiler commands
            commands::compile_run,
            commands::compile_tokens,
            commands::compile_ir,
            commands::compile_quads,
            commands::compile_blocks,
            commands::compile_cfg,
            commands::compile_blocks_post,
            commands::compile_cfg_post,
            commands::compile_dag,
            commands::compile_trace,
            commands::compile_json,
            commands::analyze_all,
            commands::list_examples,
            commands::load_example,
            commands::open_file,
            commands::save_file,
            // IR converter commands
            ir_converter::convert_quads_to_ir,
            ir_converter::compile_code_to_llvm,
            ir_converter::list_ir_examples,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
