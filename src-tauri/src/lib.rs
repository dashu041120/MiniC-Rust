// Mini-C Compiler Suite — Tauri Lib entry
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod log_scanner;
mod ir_converter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::compile_run,
            commands::compile_tokens,
            commands::compile_ir,
            commands::compile_quads,
            commands::compile_cfg,
            commands::compile_trace,
            commands::compile_json,
            commands::analyze_all,
            commands::list_examples,
            commands::load_example,
            commands::open_file,
            commands::save_file,
            log_scanner::build_automata,
            log_scanner::scan_log,
            ir_converter::convert_quads_to_ir,
            ir_converter::list_ir_examples,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
