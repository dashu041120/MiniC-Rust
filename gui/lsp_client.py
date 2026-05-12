"""
LSP Client for communicating with the Rust minic-lsp server.
Protocol: LSP 3.16 over JSON-RPC stdin/stdout.
"""

import json
import os
from pathlib import Path

from PySide6.QtCore import QObject, QProcess, Signal


class LSPClient(QObject):
    """LSP client that communicates with the minic-lsp server."""

    diagnostics_received = Signal(str, list)  # uri, diagnostics

    def __init__(self, compiler_dir: Path, parent=None):
        super().__init__(parent)
        self._process: QProcess | None = None
        self._compiler_dir = compiler_dir
        self._request_id = 0
        self._buffer = ""
        self._uri = "file:///untitled.mini"
        self._version = 0
        self._initialized = False

    @property
    def initialized(self) -> bool:
        return self._initialized

    def start(self) -> bool:
        """Start the LSP server process."""
        lsp_bin = self._compiler_dir / "target" / "debug" / "minic-lsp"
        if not lsp_bin.is_file():
            lsp_bin = self._compiler_dir / "target" / "release" / "minic-lsp"
        if not lsp_bin.is_file():
            import shutil
            which = shutil.which("minic-lsp")
            if which:
                lsp_bin = Path(which)
            else:
                return False

        self._process = QProcess()
        self._process.setProcessChannelMode(QProcess.ProcessChannelMode.SeparateChannels)
        self._process.readyReadStandardOutput.connect(self._on_stdout)
        self._process.readyReadStandardError.connect(self._on_stderr)
        self._process.start(str(lsp_bin))

        if not self._process.waitForStarted(3000):
            return False

        self._send_request("initialize", {
            "processId": os.getpid(),
            "capabilities": {},
            "rootUri": "file:///",
        })
        self._send_notification("initialized", {})
        self._initialized = True
        return True

    def stop(self):
        """Stop the LSP server."""
        if self._process:
            self._send_request("shutdown", None)
            self._send_notification("exit", None)
            self._process.waitForFinished(1000)
            self._process = None
            self._initialized = False

    def set_uri(self, uri: str):
        self._uri = uri

    def did_open(self, text: str):
        self._version += 1
        self._send_notification("textDocument/didOpen", {
            "textDocument": {
                "uri": self._uri,
                "languageId": "mini-c",
                "version": self._version,
                "text": text,
            }
        })

    def did_change(self, text: str):
        self._version += 1
        self._send_notification("textDocument/didChange", {
            "textDocument": {
                "uri": self._uri,
                "version": self._version,
            },
            "contentChanges": [{"text": text}],
        })

    def did_save(self, text: str):
        self._send_notification("textDocument/didSave", {
            "textDocument": {"uri": self._uri},
            "text": text,
        })

    def did_close(self):
        self._send_notification("textDocument/didClose", {
            "textDocument": {"uri": self._uri},
        })

    # -- Internal ------------------------------------------------------------
    def _next_id(self) -> int:
        self._request_id += 1
        return self._request_id

    def _send_request(self, method: str, params):
        if not self._process:
            return
        msg = {"jsonrpc": "2.0", "id": self._next_id(), "method": method}
        if params is not None:
            msg["params"] = params
        self._send_message(msg)

    def _send_notification(self, method: str, params):
        if not self._process:
            return
        msg = {"jsonrpc": "2.0", "method": method, "params": params}
        self._send_message(msg)

    def _send_message(self, msg: dict):
        if not self._process:
            return
        content = json.dumps(msg)
        header = f"Content-Length: {len(content)}\r\n\r\n"
        self._process.write((header + content).encode("utf-8"))

    def _on_stdout(self):
        if not self._process:
            return
        data = self._process.readAllStandardOutput().data().decode("utf-8", errors="replace")
        self._buffer += data
        self._parse_messages()

    def _on_stderr(self):
        pass  # LSP server debug logs

    def _parse_messages(self):
        while True:
            header_end = self._buffer.find("\r\n\r\n")
            if header_end == -1:
                break

            header = self._buffer[:header_end]
            if not header.startswith("Content-Length:"):
                self._buffer = self._buffer[header_end + 4:]
                continue

            try:
                content_length = int(header.split(":")[1].strip())
            except (ValueError, IndexError):
                self._buffer = self._buffer[header_end + 4:]
                continue

            msg_start = header_end + 4
            if len(self._buffer) < msg_start + content_length:
                break

            content = self._buffer[msg_start:msg_start + content_length]
            self._buffer = self._buffer[msg_start + content_length:]

            try:
                msg = json.loads(content)
                self._handle_message(msg)
            except json.JSONDecodeError:
                pass

    def _handle_message(self, msg: dict):
        method = msg.get("method", "")
        if method == "textDocument/publishDiagnostics":
            params = msg.get("params", {})
            uri = params.get("uri", "")
            diagnostics = params.get("diagnostics", [])
            self.diagnostics_received.emit(uri, diagnostics)
