//! Mini-C Language Server Protocol (LSP) Implementation
//!
//! Provides real-time diagnostics for Mini-C source files.
//! Uses the existing lexer/parser/semantic analyzer for error checking.
//!
//! Protocol: LSP 3.16
//! Transport: JSON-RPC over stdin/stdout

use lsp_server::{Connection, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{Request as _, Shutdown};
use lsp_types::*;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use mini_compiler::error::CompileError;

/// Document state
struct DocumentState {
    text: String,
    #[allow(dead_code)]
    version: Option<i32>,
}

/// LSP Server state
struct LspState {
    documents: HashMap<Uri, DocumentState>,
    #[allow(dead_code)]
    initialized: bool,
}

impl LspState {
    fn new() -> Self {
        Self {
            documents: HashMap::new(),
            initialized: false,
        }
    }
}

/// Run diagnostics on source text using the Mini-C compiler
fn check_diagnostics(source: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    // Lexical analysis
    let mut lexer = mini_compiler::lexer::Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => {
            diagnostics.push(compile_error_to_diagnostic(&e));
            return diagnostics;
        }
    };

    // Parsing
    let mut parser = mini_compiler::parser::Parser::new(tokens);
    let program = match parser.parse_program() {
        Ok(p) => p,
        Err(e) => {
            diagnostics.push(compile_error_to_diagnostic(&e));
            return diagnostics;
        }
    };

    // Semantic analysis
    let mut analyzer = mini_compiler::semantic::Analyzer::new();
    if let Err(e) = analyzer.analyze(&program) {
        diagnostics.push(compile_error_to_diagnostic(&e));
    }

    diagnostics
}

/// Convert a CompileError to an LSP Diagnostic
fn compile_error_to_diagnostic(err: &CompileError) -> Diagnostic {
    let (span, message, severity) = match err {
        CompileError::LexError { span, message } => {
            (span, message.clone(), DiagnosticSeverity::ERROR)
        }
        CompileError::ParseError { span, message } => {
            (span, message.clone(), DiagnosticSeverity::ERROR)
        }
        CompileError::SemanticError { span, message } => {
            (span, message.clone(), DiagnosticSeverity::ERROR)
        }
        CompileError::RuntimeError { message } => {
            return Diagnostic {
                range: Range {
                    start: Position::new(0, 0),
                    end: Position::new(0, 1),
                },
                severity: Some(DiagnosticSeverity::ERROR),
                source: Some("minic".to_string()),
                message: message.clone(),
                ..Default::default()
            };
        }
    };

    // Convert 1-based span to 0-based LSP positions
    let line = span.line.saturating_sub(1) as u32;
    let col = span.col.saturating_sub(1) as u32;

    Diagnostic {
        range: Range {
            start: Position::new(line, col),
            end: Position::new(line, col + 1),
        },
        severity: Some(severity),
        source: Some("minic".to_string()),
        message,
        ..Default::default()
    }
}

fn main() {
    eprintln!("[Mini-C LSP] Starting server...");

    let (connection, io_threads) = Connection::stdio();

    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        ..Default::default()
    };

    let server_capabilities = serde_json::to_value(&caps).unwrap();

    let (id, _params) = match connection.initialize_start() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[Mini-C LSP] Initialize failed: {}", e);
            return;
        }
    };

    let init_result = InitializeResult {
        capabilities: serde_json::from_value(server_capabilities).unwrap(),
        server_info: Some(ServerInfo {
            name: "mini-c-lsp".to_string(),
            version: Some("1.0.0".to_string()),
        }),
    };

    let resp = Response::new_ok(id, serde_json::to_value(&init_result).unwrap());
    connection.sender.send(Message::Response(resp)).unwrap();

    eprintln!("[Mini-C LSP] Initialized");

    let state = Arc::new(Mutex::new(LspState::new()));

    for msg in &connection.receiver {
        match msg {
            Message::Request(req) => {
                if handle_shutdown(&connection, &req) {
                    break;
                }
                eprintln!("[Mini-C LSP] Request: {}", req.method);
            }
            Message::Notification(notif) => {
                handle_notification(&connection, &state, &notif);
            }
            Message::Response(_) => {}
        }
    }

    io_threads.join().unwrap();
    eprintln!("[Mini-C LSP] Server stopped");
}

/// Handle shutdown request
fn handle_shutdown(connection: &Connection, req: &Request) -> bool {
    if req.method == Shutdown::METHOD {
        let resp = Response::new_ok(req.id.clone(), Value::Null);
        connection.sender.send(Message::Response(resp)).unwrap();
        eprintln!("[Mini-C LSP] Shutdown");
        return true;
    }
    false
}

/// Handle notifications
fn handle_notification(connection: &Connection, state: &Arc<Mutex<LspState>>, notif: &Notification) {
    match notif.method.as_str() {
        DidOpenTextDocument::METHOD => {
            let params: DidOpenTextDocumentParams =
                match serde_json::from_value(serde_json::to_value(&notif.params).unwrap()) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("[Mini-C LSP] Failed to parse didOpen: {}", e);
                        return;
                    }
                };

            let uri = params.text_document.uri.clone();
            let text = params.text_document.text.clone();
            let version = Some(params.text_document.version);

            eprintln!("[Mini-C LSP] Opened: {}", uri.as_str());

            let mut state = state.lock().unwrap();
            state
                .documents
                .insert(uri.clone(), DocumentState { text: text.clone(), version });

            let diagnostics = check_diagnostics(&text);
            publish_diagnostics(connection, &uri, diagnostics);
        }

        DidChangeTextDocument::METHOD => {
            let params: DidChangeTextDocumentParams =
                match serde_json::from_value(serde_json::to_value(&notif.params).unwrap()) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("[Mini-C LSP] Failed to parse didChange: {}", e);
                        return;
                    }
                };

            let uri = params.text_document.uri.clone();
            let version = params.text_document.version;

            let text = params
                .content_changes
                .last()
                .map(|c| c.text.clone())
                .unwrap_or_default();

            eprintln!("[Mini-C LSP] Changed: {}", uri.as_str());

            let mut state = state.lock().unwrap();
            state.documents.insert(
                uri.clone(),
                DocumentState {
                    text: text.clone(),
                    version: Some(version),
                },
            );

            let diagnostics = check_diagnostics(&text);
            publish_diagnostics(connection, &uri, diagnostics);
        }

        DidSaveTextDocument::METHOD => {
            let params: DidSaveTextDocumentParams =
                match serde_json::from_value(serde_json::to_value(&notif.params).unwrap()) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("[Mini-C LSP] Failed to parse didSave: {}", e);
                        return;
                    }
                };

            let uri = params.text_document.uri.clone();
            eprintln!("[Mini-C LSP] Saved: {}", uri.as_str());

            let state = state.lock().unwrap();
            if let Some(doc) = state.documents.get(&uri) {
                let diagnostics = check_diagnostics(&doc.text);
                publish_diagnostics(connection, &uri, diagnostics);
            }
        }

        DidCloseTextDocument::METHOD => {
            let params: DidCloseTextDocumentParams =
                match serde_json::from_value(serde_json::to_value(&notif.params).unwrap()) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("[Mini-C LSP] Failed to parse didClose: {}", e);
                        return;
                    }
                };

            let uri = params.text_document.uri;
            eprintln!("[Mini-C LSP] Closed: {}", uri.as_str());

            let mut state = state.lock().unwrap();
            state.documents.remove(&uri);

            publish_diagnostics(connection, &uri, vec![]);
        }

        _ => {
            eprintln!("[Mini-C LSP] Unknown notification: {}", notif.method);
        }
    }
}

/// Publish diagnostics to the client
fn publish_diagnostics(connection: &Connection, uri: &Uri, diagnostics: Vec<Diagnostic>) {
    let params = PublishDiagnosticsParams {
        uri: uri.clone(),
        diagnostics,
        version: None,
    };

    let notif = Notification::new(
        PublishDiagnostics::METHOD.to_string(),
        serde_json::to_value(&params).unwrap(),
    );

    connection
        .sender
        .send(Message::Notification(notif))
        .unwrap();
}
