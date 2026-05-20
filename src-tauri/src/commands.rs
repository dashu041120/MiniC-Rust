// Compiler commands — wraps the minic binary
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::NamedTempFile;
use std::io::Write;
use rfd::FileDialog;

fn project_root() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let mut dir = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
    for _ in 0..8 {
        if dir.join("examples").exists() && dir.join("src").join("main.rs").exists() {
            return dir;
        }
        if dir.join("src-tauri").exists() && dir.join("examples").exists() {
            return dir;
        }
        if let Some(parent) = dir.parent() {
            dir = parent.to_path_buf();
        } else { break; }
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    for candidate in [&cwd, &cwd.join(".."), &cwd.join("../..")]  {
        let c = candidate.canonicalize().unwrap_or(candidate.clone());
        if c.join("examples").exists() && c.join("src").join("main.rs").exists() {
            return c;
        }
    }
    cwd
}

fn find_compiler() -> Option<PathBuf> {
    let root = project_root();
    let exe = std::env::current_exe().unwrap_or_default();
    let exe_dir = exe.parent().unwrap_or(Path::new("."));
    
    let candidates = [
        exe_dir.join("minic"),
        exe_dir.join("minic.exe"),
        root.join("target").join("release").join("minic"),
        root.join("target").join("debug").join("minic"),
    ];
    for c in &candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }
    if let Ok(output) = Command::new("which").arg("minic").output() {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

fn run_minic(command: &str, source: &str) -> Result<(String, String), String> {
    let compiler = find_compiler().ok_or("minic binary not found. Run: cargo build --release")?;

    let mut tmp = NamedTempFile::with_suffix(".mini")
        .map_err(|e| format!("Failed to create temp file: {}", e))?;
    tmp.write_all(source.as_bytes())
        .map_err(|e| format!("Failed to write temp file: {}", e))?;
    let tmp_path = tmp.path().to_string_lossy().to_string();

    let output = Command::new(&compiler)
        .arg(command)
        .arg(&tmp_path)
        .output()
        .map_err(|e| format!("Failed to run compiler: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() && !stderr.is_empty() {
        return Err(stderr);
    }

    Ok((stdout, stderr))
}

#[derive(Serialize, Deserialize)]
pub struct CompileResult {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}

#[derive(Serialize, Deserialize)]
pub struct AnalyzeAllResult {
    pub tokens: Option<String>,
    pub ir: Option<String>,
    pub quads: Option<String>,
    pub blocks_pre: Option<String>,
    pub cfg: Option<String>,
    pub dag: Option<String>,
    pub blocks_post: Option<String>,
    pub cfg_post: Option<String>,
    pub bonus: Option<String>,
    pub trace: Option<String>,
    pub json: Option<String>,
    pub errors: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct ExampleFile {
    pub name: String,
    pub content: String,
}

#[tauri::command]
pub fn compile_run(source: String) -> CompileResult {
    match run_minic("run", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_tokens(source: String) -> CompileResult {
    match run_minic("tokens", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_ir(source: String) -> CompileResult {
    match run_minic("ir", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_quads(source: String) -> CompileResult {
    match run_minic("quads", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_blocks(source: String) -> CompileResult {
    match run_minic("blocks", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_cfg(source: String) -> CompileResult {
    match run_minic("cfg", &source) {
        Ok((stdout, stderr)) => {
            CompileResult { stdout: dot_to_svg(&stdout), stderr, success: true }
        },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_blocks_post(source: String) -> CompileResult {
    match run_minic("blocks-post", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_cfg_post(source: String) -> CompileResult {
    match run_minic("cfg-post", &source) {
        Ok((stdout, stderr)) => {
            CompileResult { stdout: dot_to_svg(&stdout), stderr, success: true }
        },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_dag(source: String) -> CompileResult {
    match run_minic("dag", &source) {
        Ok((stdout, stderr)) => {
            CompileResult { stdout: dot_to_svg(&stdout), stderr, success: true }
        },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_trace(source: String) -> CompileResult {
    match run_minic("trace", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

#[tauri::command]
pub fn compile_json(source: String) -> CompileResult {
    match run_minic("json", &source) {
        Ok((stdout, stderr)) => CompileResult { stdout, stderr, success: true },
        Err(e) => CompileResult { stdout: String::new(), stderr: e, success: false },
    }
}

fn dot_to_svg(dot_str: &str) -> String {
    use std::process::{Command, Stdio};
    use std::io::Write;

    let mut child = match Command::new("dot")
        .arg("-Tsvg")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => return format!("Graphviz 'dot' command failed to start: {}\n\nRaw DOT:\n{}", e, dot_str),
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(dot_str.as_bytes());
    }

    match child.wait_with_output() {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).to_string()
        }
        Ok(output) => {
            let dot_err = String::from_utf8_lossy(&output.stderr);
            format!("Graphviz error: {}\n\nRaw DOT:\n{}", dot_err, dot_str)
        }
        Err(e) => format!("Failed to wait for graphviz: {}\n\nRaw DOT:\n{}", e, dot_str),
    }
}

#[tauri::command]
pub fn analyze_all(source: String) -> AnalyzeAllResult {
    let mut result = AnalyzeAllResult {
        tokens: None, ir: None, quads: None,
        blocks_pre: None, cfg: None, dag: None,
        blocks_post: None, cfg_post: None,
        bonus: None, trace: None, json: None,
        errors: Vec::new(),
    };

    for (cmd, field) in [
        ("tokens", "tokens"), ("ir", "ir"), ("quads", "quads"),
        ("blocks", "blocks_pre"), ("cfg", "cfg"), ("dag", "dag"),
        ("blocks-post", "blocks_post"), ("cfg-post", "cfg_post"),
        ("bonus", "bonus"), ("trace", "trace"), ("json", "json"),
    ] {
        match run_minic(cmd, &source) {
            Ok((stdout, _)) => {
                match field {
                    "tokens" => result.tokens = Some(stdout),
                    "ir" => result.ir = Some(stdout),
                    "quads" => result.quads = Some(stdout),
                    "blocks_pre" => result.blocks_pre = Some(stdout),
                    "cfg" => result.cfg = Some(dot_to_svg(&stdout)),
                    "dag" => result.dag = Some(dot_to_svg(&stdout)),
                    "blocks_post" => result.blocks_post = Some(stdout),
                    "cfg_post" => result.cfg_post = Some(dot_to_svg(&stdout)),
                    "bonus" => result.bonus = Some(stdout),
                    "trace" => result.trace = Some(stdout),
                    "json" => result.json = Some(stdout),
                    _ => {}
                }
            }
            Err(e) => result.errors.push(format!("{}: {}", cmd, e)),
        }
    }
    result
}

#[tauri::command]
pub fn list_examples() -> Vec<ExampleFile> {
    let root = project_root();
    let examples_dir = root.join("examples");
    let mut examples = Vec::new();

    if let Ok(entries) = std::fs::read_dir(&examples_dir) {
        let mut entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("mini") {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    examples.push(ExampleFile {
                        name: path.file_stem().unwrap_or_default().to_string_lossy().to_string(),
                        content,
                    });
                }
            }
        }
    }
    examples
}

#[tauri::command]
pub fn load_example(name: String) -> Result<String, String> {
    let root = project_root();
    let path = root.join("examples").join(format!("{}.mini", name));
    std::fs::read_to_string(&path).map_err(|e| format!("Failed to load example: {}", e))
}
#[tauri::command]
pub fn open_file() -> Result<Option<(String, String)>, String> {
    let file = FileDialog::new()
        .add_filter("Mini-C", &["mini"])
        .add_filter("All Files", &["*"])
        .pick_file();

    if let Some(path) = file {
        match std::fs::read_to_string(&path) {
            Ok(content) => Ok(Some((
                path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                content,
            ))),
            Err(e) => Err(format!("Failed to read file: {}", e)),
        }
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub fn save_file(content: String) -> Result<bool, String> {
    let file = FileDialog::new()
        .add_filter("Mini-C", &["mini"])
        .add_filter("All Files", &["*"])
        .save_file();

    if let Some(path) = file {
        match std::fs::write(&path, content) {
            Ok(_) => Ok(true),
            Err(e) => Err(format!("Failed to save file: {}", e)),
        }
    } else {
        Ok(false)
    }
}
