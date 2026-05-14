#!/usr/bin/env python3
"""
Mini-C Language Server Protocol (LSP) Implementation

This LSP server provides real-time diagnostics for Mini-C language.
It uses the existing minic compiler for error checking.

Protocol: Language Server Protocol 3.16
Transport: JSON-RPC over stdin/stdout
"""

import sys
import json
import subprocess
import re
import os
import threading
from pathlib import Path
from typing import Any, Optional

# LSP Constants
LSP_VERSION = "3.16"

# Diagnostic Severity
class DiagnosticSeverity:
    ERROR = 1
    WARNING = 2
    INFORMATION = 3
    HINT = 4

# Text Document Sync Kind
class TextDocumentSyncKind:
    NONE = 0
    FULL = 1
    INCREMENTAL = 2


class LSPServer:
    """Mini-C Language Server Protocol implementation."""

    def __init__(self):
        self.documents: dict[str, str] = {}  # uri -> content
        self.compiler_path: Optional[str] = None
        self.initialized = False
        self.root_path: Optional[str] = None

        # Find the compiler
        self._find_compiler()

    def _find_compiler(self):
        """Locate the minic compiler binary."""
        base_dir = Path(__file__).resolve().parent.parent
        candidates = [
            base_dir / "target" / "debug" / "minic",
            base_dir / "target" / "release" / "minic",
        ]
        for c in candidates:
            if c.is_file():
                self.compiler_path = str(c)
                return

        # Try PATH
        import shutil
        which = shutil.which("minic")
        if which:
            self.compiler_path = which

    def log(self, message: str):
        """Log a message to stderr for debugging."""
        print(f"[Mini-C LSP] {message}", file=sys.stderr, flush=True)

    def send_message(self, method: str, params: Any = None):
        """Send a JSON-RPC notification to the client."""
        message = {
            "jsonrpc": "2.0",
            "method": method,
        }
        if params is not None:
            message["params"] = params

        content = json.dumps(message)
        response = f"Content-Length: {len(content)}\r\n\r\n{content}"
        sys.stdout.write(response)
        sys.stdout.flush()

    def send_response(self, id: int, result: Any = None, error: Any = None):
        """Send a JSON-RPC response to the client."""
        message = {
            "jsonrpc": "2.0",
            "id": id,
        }
        if error is not None:
            message["error"] = error
        else:
            message["result"] = result

        content = json.dumps(message)
        response = f"Content-Length: {len(content)}\r\n\r\n{content}"
        sys.stdout.write(response)
        sys.stdout.flush()

    def read_message(self) -> Optional[dict]:
        """Read a JSON-RPC message from stdin."""
        # Read headers
        content_length = 0
        while True:
            line = sys.stdin.readline()
            if not line:
                return None
            line = line.strip()
            if line == "":
                break
            if line.startswith("Content-Length:"):
                content_length = int(line.split(":")[1].strip())

        if content_length == 0:
            return None

        # Read content
        content = sys.stdin.read(content_length)
        try:
            return json.loads(content)
        except json.JSONDecodeError as e:
            self.log(f"Failed to parse JSON: {e}")
            return None

    def uri_to_path(self, uri: str) -> str:
        """Convert a file URI to a local path."""
        if uri.startswith("file://"):
            return uri[7:]
        return uri

    def path_to_uri(self, path: str) -> str:
        """Convert a local path to a file URI."""
        return f"file://{path}"

    def check_diagnostics(self, content: str, filepath: str = "<stdin>") -> list[dict]:
        """Run the minic compiler to check for diagnostics."""
        if not self.compiler_path:
            return []

        diagnostics = []

        try:
            # Write content to a temp file
            import tempfile
            with tempfile.NamedTemporaryFile(
                mode='w', suffix='.mini', delete=False, encoding='utf-8'
            ) as f:
                f.write(content)
                tmp_path = f.name

            # Run the compiler
            result = subprocess.run(
                [self.compiler_path, "run", tmp_path],
                capture_output=True,
                text=True,
                timeout=5
            )

            # Clean up
            try:
                os.unlink(tmp_path)
            except OSError:
                pass

            if result.returncode != 0:
                # Parse errors from stderr
                error_text = result.stderr.strip()
                if error_text:
                    for line in error_text.split('\n'):
                        if not line.strip():
                            continue

                        # Try to parse error location
                        # Format: "Error: Parse error at LINE:COL: message"
                        match = re.match(
                            r'(?:Error|Lexical error|Parse error|Semantic error|Runtime error)'
                            r'(?:\s+at\s+(\d+):(\d+))?\s*:\s*(.*)',
                            line
                        )
                        if match:
                            line_num = int(match.group(1)) - 1 if match.group(1) else 0
                            col_num = int(match.group(2)) - 1 if match.group(2) else 0
                            message = match.group(3).strip()

                            diagnostics.append({
                                "range": {
                                    "start": {"line": line_num, "character": col_num},
                                    "end": {"line": line_num, "character": col_num + 1}
                                },
                                "severity": DiagnosticSeverity.ERROR,
                                "source": "minic",
                                "message": message
                            })
                        else:
                            # Generic error without location
                            diagnostics.append({
                                "range": {
                                    "start": {"line": 0, "character": 0},
                                    "end": {"line": 0, "character": 1}
                                },
                                "severity": DiagnosticSeverity.ERROR,
                                "source": "minic",
                                "message": line.strip()
                            })

        except subprocess.TimeoutExpired:
            self.log("Compiler timeout")
        except Exception as e:
            self.log(f"Error running compiler: {e}")

        return diagnostics

    def publish_diagnostics(self, uri: str, diagnostics: list[dict]):
        """Send diagnostics to the client."""
        self.send_message("textDocument/publishDiagnostics", {
            "uri": uri,
            "diagnostics": diagnostics
        })

    def handle_initialize(self, id: int, params: dict):
        """Handle the initialize request."""
        self.root_path = params.get("rootPath", "")
        self.initialized = True

        # Return server capabilities
        result = {
            "capabilities": {
                "textDocumentSync": {
                    "openClose": True,
                    "change": TextDocumentSyncKind.FULL,
                    "save": {"includeText": True}
                },
                "diagnosticProvider": {
                    "interFileDependencies": False,
                    "workspaceDiagnostics": False
                }
            },
            "serverInfo": {
                "name": "mini-c-lsp",
                "version": "1.0.0"
            }
        }

        self.send_response(id, result)
        self.log("Initialized")

    def handle_initialized(self, params: dict):
        """Handle the initialized notification."""
        self.log("Client initialized")

    def handle_shutdown(self, id: int, params: dict):
        """Handle the shutdown request."""
        self.send_response(id, None)
        self.log("Shutdown")

    def handle_exit(self, params: dict):
        """Handle the exit notification."""
        self.log("Exit")
        sys.exit(0)

    def handle_did_open(self, params: dict):
        """Handle textDocument/didOpen notification."""
        text_doc = params["textDocument"]
        uri = text_doc["uri"]
        content = text_doc["text"]

        self.documents[uri] = content
        self.log(f"Opened: {uri}")

        # Check diagnostics
        filepath = self.uri_to_path(uri)
        diagnostics = self.check_diagnostics(content, filepath)
        self.publish_diagnostics(uri, diagnostics)

    def handle_did_change(self, params: dict):
        """Handle textDocument/didChange notification."""
        text_doc = params["textDocument"]
        uri = text_doc["uri"]
        content_changes = params["contentChanges"]

        # Full sync mode - replace entire content
        if content_changes:
            self.documents[uri] = content_changes[0].get("text", "")

        self.log(f"Changed: {uri}")

        # Check diagnostics
        content = self.documents.get(uri, "")
        filepath = self.uri_to_path(uri)
        diagnostics = self.check_diagnostics(content, filepath)
        self.publish_diagnostics(uri, diagnostics)

    def handle_did_save(self, params: dict):
        """Handle textDocument/didSave notification."""
        text_doc = params["textDocument"]
        uri = text_doc["uri"]

        self.log(f"Saved: {uri}")

        # Check diagnostics
        content = self.documents.get(uri, "")
        filepath = self.uri_to_path(uri)
        diagnostics = self.check_diagnostics(content, filepath)
        self.publish_diagnostics(uri, diagnostics)

    def handle_did_close(self, params: dict):
        """Handle textDocument/didClose notification."""
        text_doc = params["textDocument"]
        uri = text_doc["uri"]

        if uri in self.documents:
            del self.documents[uri]

        self.log(f"Closed: {uri}")

    def handle_request(self, message: dict):
        """Handle an incoming JSON-RPC message."""
        method = message.get("method", "")
        params = message.get("params", {})
        id = message.get("id")

        self.log(f"Request: {method}")

        # Request handlers (with response)
        if method == "initialize":
            self.handle_initialize(id, params)
        elif method == "shutdown":
            self.handle_shutdown(id, params)

        # Notification handlers (no response)
        elif method == "initialized":
            self.handle_initialized(params)
        elif method == "exit":
            self.handle_exit(params)
        elif method == "textDocument/didOpen":
            self.handle_did_open(params)
        elif method == "textDocument/didChange":
            self.handle_did_change(params)
        elif method == "textDocument/didSave":
            self.handle_did_save(params)
        elif method == "textDocument/didClose":
            self.handle_did_close(params)
        elif method == "$/cancelRequest":
            # Ignore cancellation
            pass
        else:
            self.log(f"Unhandled method: {method}")

    def run(self):
        """Main server loop."""
        self.log("Starting Mini-C LSP server...")
        self.log(f"Compiler: {self.compiler_path}")

        while True:
            message = self.read_message()
            if message is None:
                break

            try:
                self.handle_request(message)
            except Exception as e:
                self.log(f"Error handling request: {e}")
                import traceback
                traceback.print_exc(file=sys.stderr)


def main():
    """Entry point for the LSP server."""
    server = LSPServer()
    server.run()


if __name__ == "__main__":
    main()
