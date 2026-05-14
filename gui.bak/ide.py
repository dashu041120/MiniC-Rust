#!/usr/bin/env python3
"""
Mini-C IDE - Part 4.3 of the Compiler Course Design Project
A professional IDE for the Mini-C language built with PySide6.

Usage:
    python gui/ide.py

Dependencies:
    pip install PySide6
"""

import json
import os
import sys
import subprocess
from pathlib import Path

from PySide6.QtWidgets import (
    QApplication,
    QMainWindow,
    QPlainTextEdit,
    QWidget,
    QHBoxLayout,
    QVBoxLayout,
    QSplitter,
    QToolBar,
    QStatusBar,
    QLabel,
    QFileDialog,
    QMessageBox,
    QTextEdit,
    QFrame,
)
from PySide6.QtCore import (
    Qt,
    QRect,
    QSize,
    QProcess,
    QObject,
    Signal,
    QTimer,
    QRegularExpression,
)
from PySide6.QtGui import (
    QColor,
    QFont,
    QFontDatabase,
    QPainter,
    QTextFormat,
    QSyntaxHighlighter,
    QTextCharFormat,
    QTextCursor,
    QKeySequence,
    QAction,
    QIcon,
    QPalette,
)


# ---------------------------------------------------------------------------
# LSP Client for communicating with the Rust LSP server
# ---------------------------------------------------------------------------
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

    def start(self) -> bool:
        """Start the LSP server process."""
        lsp_bin = self._compiler_dir / "target" / "debug" / "minic-lsp"
        if not lsp_bin.is_file():
            lsp_bin = self._compiler_dir / "target" / "release" / "minic-lsp"
        if not lsp_bin.is_file():
            import shutil
            lsp_bin = shutil.which("minic-lsp")
            if not lsp_bin:
                return False
            lsp_bin = Path(lsp_bin)

        self._process = QProcess()
        self._process.setProcessChannelMode(QProcess.ProcessChannelMode.SeparateChannels)
        self._process.readyReadStandardOutput.connect(self._on_stdout)
        self._process.readyReadStandardError.connect(self._on_stderr)
        self._process.start(str(lsp_bin))

        if not self._process.waitForStarted(3000):
            return False

        # Send initialize request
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

    def set_uri(self, uri: str):
        self._uri = uri

    def did_open(self, text: str):
        """Notify server of opened document."""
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
        """Notify server of changed document."""
        self._version += 1
        self._send_notification("textDocument/didChange", {
            "textDocument": {
                "uri": self._uri,
                "version": self._version,
            },
            "contentChanges": [{"text": text}],
        })

    def did_save(self, text: str):
        """Notify server of saved document."""
        self._send_notification("textDocument/didSave", {
            "textDocument": {"uri": self._uri},
            "text": text,
        })

    def did_close(self):
        """Notify server of closed document."""
        self._send_notification("textDocument/didClose", {
            "textDocument": {"uri": self._uri},
        })

    def _next_id(self) -> int:
        self._request_id += 1
        return self._request_id

    def _send_request(self, method: str, params):
        if not self._process:
            return
        msg = {
            "jsonrpc": "2.0",
            "id": self._next_id(),
            "method": method,
        }
        if params is not None:
            msg["params"] = params
        self._send_message(msg)

    def _send_notification(self, method: str, params):
        if not self._process:
            return
        msg = {
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }
        self._send_message(msg)

    def _send_message(self, msg: dict):
        if not self._process:
            return
        content = json.dumps(msg)
        header = f"Content-Length: {len(content)}\r\n\r\n"
        data = (header + content).encode("utf-8")
        self._process.write(data)

    def _on_stdout(self):
        if not self._process:
            return
        data = self._process.readAllStandardOutput().data().decode("utf-8", errors="replace")
        self._buffer += data
        self._parse_messages()

    def _on_stderr(self):
        if not self._process:
            return
        # LSP server logs to stderr, ignore or log
        data = self._process.readAllStandardError().data().decode("utf-8", errors="replace")
        # Uncomment for debugging: print(f"[LSP stderr] {data}", file=sys.stderr)

    def _parse_messages(self):
        while True:
            # Look for Content-Length header
            header_end = self._buffer.find("\r\n\r\n")
            if header_end == -1:
                break

            header = self._buffer[:header_end]
            if not header.startswith("Content-Length:"):
                # Skip malformed header
                self._buffer = self._buffer[header_end + 4:]
                continue

            try:
                content_length = int(header.split(":")[1].strip())
            except (ValueError, IndexError):
                self._buffer = self._buffer[header_end + 4:]
                continue

            # Check if we have enough data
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


# ---------------------------------------------------------------------------
# Colour palette (dark theme inspired by VS Code)
# ---------------------------------------------------------------------------
class Theme:
    BG = "#1e1e2e"
    BG_EDITOR = "#1e1e2e"
    BG_PANEL = "#181825"
    BG_TOOLBAR = "#11111b"
    BG_SIDEBAR = "#11111b"
    FG = "#cdd6f4"
    FG_DIM = "#6c7086"
    FG_LINE_NUM = "#585b70"
    FG_LINE_NUM_ACTIVE = "#cdd6f4"
    SELECTION = "#45475a"
    LINE_HIGHLIGHT = "#2a2a3c"
    CURSOR = "#f5e0dc"

    # Syntax colours
    KEYWORD = "#cba6f7"      # mauve
    TYPE = "#89b4fa"         # blue
    FUNCTION = "#a6e3a1"     # green
    STRING = "#f9e2af"       # yellow
    NUMBER = "#fab387"       # peach
    COMMENT = "#6c7086"      # overlay0
    OPERATOR = "#89dceb"     # sky
    PREPROCESSOR = "#f38ba8" # red

    # Error panel
    ERROR = "#f38ba8"
    WARNING = "#f9e2af"
    INFO = "#89b4fa"
    SUCCESS = "#a6e3a1"

    BORDER = "#313244"


# ---------------------------------------------------------------------------
# Syntax Highlighter
# ---------------------------------------------------------------------------
class MiniCHighlighter(QSyntaxHighlighter):
    """Regex-based syntax highlighter for Mini-C."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._rules: list[tuple[QRegularExpression, QTextCharFormat, int]] = []
        self._build_rules()

    def _make_format(self, color: str, bold: bool = False, italic: bool = False) -> QTextCharFormat:
        fmt = QTextCharFormat()
        fmt.setForeground(QColor(color))
        if bold:
            fmt.setFontWeight(QFont.Weight.Bold)
        if italic:
            fmt.setFontItalic(True)
        return fmt

    def _build_rules(self):
        kw_format = self._make_format(Theme.KEYWORD, bold=True)
        type_format = self._make_format(Theme.TYPE, bold=True)
        func_format = self._make_format(Theme.FUNCTION)
        string_format = self._make_format(Theme.STRING)
        number_format = self._make_format(Theme.NUMBER)
        comment_format = self._make_format(Theme.COMMENT, italic=True)
        operator_format = self._make_format(Theme.OPERATOR)

        # Keywords
        keywords = r"\b(if|else|while|for|return|break|continue|print|input)\b"
        self._rules.append((QRegularExpression(keywords), kw_format, 0))

        # Type keywords
        types = r"\b(int|float|void)\b"
        self._rules.append((QRegularExpression(types), type_format, 0))

        # Function calls  identifier followed by (
        self._rules.append((QRegularExpression(r"\b([a-zA-Z_]\w*)\s*(?=\()"), func_format, 0))

        # Decimal integer literals
        self._rules.append((QRegularExpression(r"\b[0-9]+\b"), number_format, 0))

        # Float literals (e.g. 3.14, .5, 1.)
        self._rules.append((QRegularExpression(r"\b[0-9]*\.[0-9]+\b"), number_format, 0))

        # Operators
        ops = r"[+\-*/%=<>!&|]+"
        self._rules.append((QRegularExpression(ops), operator_format, 0))

        # Strings (double-quoted, no escaped quote handling for simplicity)
        self._rules.append((QRegularExpression(r'"[^"]*"'), string_format, 0))

        # Single-line comments
        self._rules.append((QRegularExpression(r"//[^\n]*"), comment_format, 0))

        # Multi-line comment delimiters (handled separately below)
        self._comment_start = QRegularExpression(r"/\*")
        self._comment_end = QRegularExpression(r"\*/")
        self._comment_format = comment_format

    def highlightBlock(self, text: str):
        # --- Single-line rules ---
        for pattern, fmt, group in self._rules:
            it = pattern.globalMatch(text)
            while it.hasNext():
                match = it.next()
                start = match.capturedStart(group)
                length = match.capturedLength(group)
                self.setFormat(start, length, fmt)

        # --- Multi-line (block) comments ---
        self.setCurrentBlockState(0)
        start_index = 0
        if self.previousBlockState() != 1:
            match = self._comment_start.match(text)
            start_index = match.capturedStart() if match.hasMatch() else -1
        else:
            start_index = 0

        while start_index >= 0:
            match_end = self._comment_end.match(text, start_index + 2)
            if match_end.hasMatch():
                length = match_end.capturedEnd() - start_index
                self.setCurrentBlockState(0)
            else:
                self.setCurrentBlockState(1)
                length = len(text) - start_index
            self.setFormat(start_index, length, self._comment_format)
            # Next occurrence
            next_match = self._comment_start.match(text, start_index + length)
            start_index = next_match.capturedStart() if next_match.hasMatch() else -1


# ---------------------------------------------------------------------------
# Line-number area widget
# ---------------------------------------------------------------------------
class LineNumberArea(QWidget):
    def __init__(self, editor: "CodeEditor"):
        super().__init__(editor)
        self._editor = editor

    def sizeHint(self) -> QSize:
        return QSize(self._editor.line_number_area_width(), 0)

    def paintEvent(self, event):
        self._editor.line_number_area_paint_event(event)


# ---------------------------------------------------------------------------
# Code editor with line numbers and current-line highlight
# ---------------------------------------------------------------------------
class CodeEditor(QPlainTextEdit):
    """Enhanced plain-text editor with line numbers, highlight, and auto-indent."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._line_number_area = LineNumberArea(self)

        # Monospace font
        font = QFont("Cascadia Code, JetBrains Mono, Fira Code, Consolas, monospace")
        font.setPointSize(12)
        font.setStyleHint(QFont.StyleHint.Monospace)
        self.setFont(font)
        self.setTabStopDistance(self.fontMetrics().horizontalAdvance("    "))

        self.blockCountChanged.connect(self._update_line_number_area_width)
        self.updateRequest.connect(self._update_line_number_area)
        self.cursorPositionChanged.connect(self._highlight_current_line)

        self._update_line_number_area_width(0)
        self._highlight_current_line()

        # Set palette for dark theme
        self._apply_palette()

    def _apply_palette(self):
        pal = self.palette()
        pal.setColor(QPalette.ColorRole.Base, QColor(Theme.BG_EDITOR))
        pal.setColor(QPalette.ColorRole.Text, QColor(Theme.FG))
        pal.setColor(QPalette.ColorRole.Highlight, QColor(Theme.SELECTION))
        pal.setColor(QPalette.ColorRole.HighlightedText, QColor(Theme.FG))
        self.setPalette(pal)

    # -- Line numbers --------------------------------------------------------
    def line_number_area_width(self) -> int:
        digits = max(1, len(str(self.blockCount())))
        space = 16 + self.fontMetrics().horizontalAdvance("9") * digits
        return space

    def _update_line_number_area_width(self, _):
        self.setViewportMargins(self.line_number_area_width(), 0, 0, 0)

    def _update_line_number_area(self, rect, dy):
        if dy:
            self._line_number_area.scroll(0, dy)
        else:
            self._line_number_area.update(0, rect.y(), self._line_number_area.width(), rect.height())
        if rect.contains(self.viewport().rect()):
            self._update_line_number_area_width(0)

    def resizeEvent(self, event):
        super().resizeEvent(event)
        cr = self.contentsRect()
        self._line_number_area.setGeometry(
            QRect(cr.left(), cr.top(), self.line_number_area_width(), cr.height())
        )

    def line_number_area_paint_event(self, event):
        painter = QPainter(self._line_number_area)
        painter.fillRect(event.rect(), QColor(Theme.BG_PANEL))

        block = self.firstVisibleBlock()
        block_number = block.blockNumber()
        top = round(self.blockBoundingGeometry(block).translated(self.contentOffset()).top())
        bottom = top + round(self.blockBoundingRect(block).height())

        current_line = self.textCursor().blockNumber()

        while block.isValid() and top <= event.rect().bottom():
            if block.isVisible() and bottom >= event.rect().top():
                number = str(block_number + 1)
                if block_number == current_line:
                    painter.setPen(QColor(Theme.FG_LINE_NUM_ACTIVE))
                    font = painter.font()
                    font.setBold(True)
                    painter.setFont(font)
                else:
                    painter.setPen(QColor(Theme.FG_LINE_NUM))
                    font = painter.font()
                    font.setBold(False)
                    painter.setFont(font)

                painter.drawText(
                    0,
                    top,
                    self._line_number_area.width() - 8,
                    self.fontMetrics().height(),
                    Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter,
                    number,
                )

            block = block.next()
            top = bottom
            bottom = top + round(self.blockBoundingRect(block).height())
            block_number += 1
        painter.end()

    # -- Current line highlight -----------------------------------------------
    def _highlight_current_line(self):
        extra = []
        if not self.isReadOnly():
            sel = QTextEdit.ExtraSelection()
            sel.format.setBackground(QColor(Theme.LINE_HIGHLIGHT))
            sel.format.setProperty(QTextFormat.Property.FullWidthSelection, True)
            sel.cursor = self.textCursor()
            sel.cursor.clearSelection()
            extra.append(sel)
        self.setExtraSelections(extra)

    # -- Auto-indentation ----------------------------------------------------
    def keyPressEvent(self, event):
        if event.key() in (Qt.Key.Key_Return, Qt.Key.Key_Enter):
            cursor = self.textCursor()
            block_text = cursor.block().text()

            # Compute leading whitespace of current line
            indent = ""
            for ch in block_text:
                if ch in (" ", "\t"):
                    indent += ch
                else:
                    break

            # If the line ends with '{', add one extra level
            stripped = block_text.rstrip()
            if stripped.endswith("{"):
                indent += "    "

            # If cursor is between { and } (i.e. line has only { ... }),
            # insert two newlines so the closing brace gets its own line
            char_after_cursor = ""
            cursor_at_end = cursor
            cursor_at_end.movePosition(
                QTextCursor.MoveOperation.NextCharacter, QTextCursor.MoveMode.MoveAnchor, 1
            )
            if not cursor_at_end.isNull():
                char_after_cursor = cursor.block().text()[
                    cursor.positionInBlock() : cursor.positionInBlock() + 1
                ]

            super().keyPressEvent(event)
            self.insertPlainText(indent)
            return

        # Dedent logic: when user types '}', reduce indent by 4 spaces
        if event.text() == "}":
            cursor = self.textCursor()
            block_text = cursor.block().text()
            leading = ""
            for ch in block_text:
                if ch in (" ", "\t"):
                    leading += ch
                else:
                    break

            # If the line is only whitespace, dedent before inserting
            stripped_line = block_text.strip()
            if stripped_line == "" and len(leading) >= 4:
                cursor.movePosition(
                    QTextCursor.MoveOperation.StartOfBlock, QTextCursor.MoveMode.KeepAnchor
                )
                new_indent = leading[:-4]
                cursor.insertText(new_indent)
                super().keyPressEvent(event)
                return

        super().keyPressEvent(event)


# ---------------------------------------------------------------------------
# Error list panel
# ---------------------------------------------------------------------------
class ErrorPanel(QWidget):
    """Bottom panel that shows compiler errors and warnings."""

    error_selected = Signal(int)  # line number

    def __init__(self, parent=None):
        super().__init__(parent)
        self._layout = QVBoxLayout(self)
        self._layout.setContentsMargins(0, 0, 0, 0)
        self._layout.setSpacing(0)

        # Header
        header = QFrame()
        header.setFixedHeight(28)
        header.setStyleSheet(f"background: {Theme.BG_TOOLBAR}; border: none;")
        header_layout = QHBoxLayout(header)
        header_layout.setContentsMargins(10, 0, 10, 0)

        self._title_label = QLabel("Problems")
        self._title_label.setStyleSheet(
            f"color: {Theme.FG_DIM}; font-size: 11px; font-weight: bold;"
        )
        header_layout.addWidget(self._title_label)
        header_layout.addStretch()

        self._count_label = QLabel("")
        self._count_label.setStyleSheet(f"color: {Theme.FG_DIM}; font-size: 11px;")
        header_layout.addWidget(self._count_label)

        self._layout.addWidget(header)

        # List area
        self._list = QTextEdit()
        self._list.setReadOnly(True)
        self._list.setFont(QFont("Cascadia Code, JetBrains Mono, Consolas, monospace", 10))
        self._list.setStyleSheet(
            f"""
            QTextEdit {{
                background: {Theme.BG_PANEL};
                color: {Theme.FG};
                border: none;
                padding: 4px;
            }}
            """
        )
        self._layout.addWidget(self._list)

        self._errors: list[str] = []

    def set_errors(self, errors: list[str]):
        self._errors = errors
        self._update_display()

    def clear_errors(self):
        self._errors.clear()
        self._update_display()

    def _update_display(self):
        if not self._errors:
            self._list.setHtml(
                f'<div style="color:{Theme.FG_DIM}; padding:8px;">No problems detected.</div>'
            )
            self._count_label.setText("")
            return

        parts = []
        for err in self._errors:
            # Parse error type for colour coding
            if "Lexical error" in err or "Lex error" in err:
                icon_color = Theme.ERROR
                icon = "&#x2716;"  # cross
            elif "Parse error" in err:
                icon_color = Theme.WARNING
                icon = "&#x26A0;"  # warning
            elif "Semantic error" in err:
                icon_color = Theme.PREPROCESSOR
                icon = "&#x2716;"
            elif "Runtime error" in err:
                icon_color = Theme.ERROR
                icon = "&#x2716;"
            else:
                icon_color = Theme.INFO
                icon = "&#x25CF;"

            escaped = err.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            parts.append(
                f'<div style="padding:2px 4px;">'
                f'<span style="color:{icon_color};">{icon}</span> '
                f'<span style="color:{Theme.FG};">{escaped}</span>'
                f'</div>'
            )

        self._list.setHtml(
            f'<div style="background:{Theme.BG_PANEL};">{"".join(parts)}</div>'
        )
        err_count = sum(1 for e in self._errors if "error" in e.lower())
        warn_count = len(self._errors) - err_count
        counts = []
        if err_count:
            counts.append(
                f'<span style="color:{Theme.ERROR};">{err_count} error(s)</span>'
            )
        if warn_count:
            counts.append(
                f'<span style="color:{Theme.WARNING};">{warn_count} warning(s)</span>'
            )
        self._count_label.setText(" | ".join(counts))
        self._count_label.setTextFormat(Qt.TextFormat.RichText)


# ---------------------------------------------------------------------------
# Output panel
# ---------------------------------------------------------------------------
class OutputPanel(QWidget):
    """Panel that shows program output."""

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)

        # Header
        header = QFrame()
        header.setFixedHeight(28)
        header.setStyleSheet(f"background: {Theme.BG_TOOLBAR}; border: none;")
        header_layout = QHBoxLayout(header)
        header_layout.setContentsMargins(10, 0, 10, 0)

        title = QLabel("Output")
        title.setStyleSheet(f"color: {Theme.FG_DIM}; font-size: 11px; font-weight: bold;")
        header_layout.addWidget(title)
        header_layout.addStretch()
        layout.addWidget(header)

        self._text = QTextEdit()
        self._text.setReadOnly(True)
        self._text.setFont(QFont("Cascadia Code, JetBrains Mono, Consolas, monospace", 11))
        self._text.setStyleSheet(
            f"""
            QTextEdit {{
                background: {Theme.BG_PANEL};
                color: {Theme.FG};
                border: none;
                padding: 8px;
            }}
            """
        )
        layout.addWidget(self._text)

    def set_output(self, text: str):
        self._text.setPlainText(text)

    def append_output(self, text: str):
        cursor = self._text.textCursor()
        cursor.movePosition(cursor.MoveOperation.End)
        self._text.setTextCursor(cursor)
        self._text.insertPlainText(text)

    def clear(self):
        self._text.clear()


# ---------------------------------------------------------------------------
# Main IDE window
# ---------------------------------------------------------------------------
class MiniCIDE(QMainWindow):
    """Main IDE window for Mini-C language."""

    def __init__(self):
        super().__init__()
        self.setWindowTitle("Mini-C IDE")
        self.resize(1200, 800)

        self._current_file: str | None = None
        self._process: QProcess | None = None
        self._check_process: QProcess | None = None

        # LSP client
        self._compiler_dir = Path(__file__).resolve().parent.parent
        self._lsp = LSPClient(self._compiler_dir)
        self._lsp.diagnostics_received.connect(self._on_lsp_diagnostics)

        # Real-time check timer (debounce for LSP)
        self._check_timer = QTimer(self)
        self._check_timer.setSingleShot(True)
        self._check_timer.setInterval(300)  # 300ms delay after typing stops
        self._check_timer.timeout.connect(self._lsp_check)

        self._apply_stylesheet()
        self._build_ui()
        self._build_toolbar()
        self._build_statusbar()
        self._load_example_if_no_file()

        # Start LSP server
        self._start_lsp()

        # Connect text changes to real-time check
        self._editor.textChanged.connect(self._on_text_changed)

    # -- Stylesheet ----------------------------------------------------------
    def _apply_stylesheet(self):
        self.setStyleSheet(
            f"""
            QMainWindow {{
                background: {Theme.BG};
            }}
            QToolBar {{
                background: {Theme.BG_TOOLBAR};
                border: none;
                padding: 4px;
                spacing: 4px;
            }}
            QToolBar QToolButton {{
                background: {Theme.BG_PANEL};
                color: {Theme.FG};
                border: 1px solid {Theme.BORDER};
                border-radius: 4px;
                padding: 5px 14px;
                font-size: 12px;
                font-weight: 600;
            }}
            QToolBar QToolButton:hover {{
                background: {Theme.SELECTION};
                border-color: {Theme.FG_DIM};
            }}
            QToolBar QToolButton:pressed {{
                background: {Theme.BG};
            }}
            QStatusBar {{
                background: {Theme.BG_TOOLBAR};
                color: {Theme.FG_DIM};
                border-top: 1px solid {Theme.BORDER};
                font-size: 11px;
            }}
            QSplitter::handle {{
                background: {Theme.BORDER};
            }}
            QSplitter::handle:horizontal {{
                width: 2px;
            }}
            QSplitter::handle:vertical {{
                height: 2px;
            }}
            QScrollBar:vertical {{
                background: {Theme.BG_EDITOR};
                width: 10px;
                border: none;
            }}
            QScrollBar::handle:vertical {{
                background: {Theme.BORDER};
                min-height: 30px;
                border-radius: 4px;
                margin: 2px;
            }}
            QScrollBar::handle:vertical:hover {{
                background: {Theme.FG_DIM};
            }}
            QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{
                height: 0;
            }}
            QScrollBar:horizontal {{
                background: {Theme.BG_EDITOR};
                height: 10px;
                border: none;
            }}
            QScrollBar::handle:horizontal {{
                background: {Theme.BORDER};
                min-width: 30px;
                border-radius: 4px;
                margin: 2px;
            }}
            QScrollBar::handle:horizontal:hover {{
                background: {Theme.FG_DIM};
            }}
            QScrollBar::add-line:horizontal, QScrollBar::sub-line:horizontal {{
                width: 0;
            }}
            """
        )

    # -- UI construction -----------------------------------------------------
    def _build_ui(self):
        central = QWidget()
        self.setCentralWidget(central)
        main_layout = QVBoxLayout(central)
        main_layout.setContentsMargins(0, 0, 0, 0)
        main_layout.setSpacing(0)

        # Main vertical splitter: editor on top, panels on bottom
        self._v_splitter = QSplitter(Qt.Orientation.Vertical)
        self._v_splitter.setHandleWidth(2)

        # Editor area
        self._editor = CodeEditor()
        self._highlighter = MiniCHighlighter(self._editor.document())

        # Wrap editor in a widget with a subtle title bar
        editor_container = QWidget()
        editor_layout = QVBoxLayout(editor_container)
        editor_layout.setContentsMargins(0, 0, 0, 0)
        editor_layout.setSpacing(0)

        editor_header = QFrame()
        editor_header.setFixedHeight(28)
        editor_header.setStyleSheet(f"background: {Theme.BG_TOOLBAR}; border: none;")
        eh_layout = QHBoxLayout(editor_header)
        eh_layout.setContentsMargins(10, 0, 10, 0)
        self._file_label = QLabel("untitled.mini")
        self._file_label.setStyleSheet(
            f"color: {Theme.FG_DIM}; font-size: 11px; font-weight: 600;"
        )
        eh_layout.addWidget(self._file_label)
        eh_layout.addStretch()

        self._modified_indicator = QLabel("")
        self._modified_indicator.setStyleSheet(f"color: {Theme.FG_DIM}; font-size: 11px;")
        eh_layout.addWidget(self._modified_indicator)

        editor_layout.addWidget(editor_header)
        editor_layout.addWidget(self._editor)

        self._v_splitter.addWidget(editor_container)

        # Bottom panel splitter (errors | output)
        self._h_splitter = QSplitter(Qt.Orientation.Horizontal)
        self._h_splitter.setHandleWidth(2)

        self._error_panel = ErrorPanel()
        self._output_panel = OutputPanel()

        self._h_splitter.addWidget(self._error_panel)
        self._h_splitter.addWidget(self._output_panel)
        self._h_splitter.setSizes([600, 600])

        self._v_splitter.addWidget(self._h_splitter)
        self._v_splitter.setSizes([600, 200])

        main_layout.addWidget(self._v_splitter)

        # Track modifications
        self._editor.document().modificationChanged.connect(self._on_modification_changed)

    # -- Toolbar -------------------------------------------------------------
    def _build_toolbar(self):
        toolbar = QToolBar("Main")
        toolbar.setMovable(False)
        toolbar.setIconSize(QSize(16, 16))
        self.addToolBar(toolbar)

        # File actions
        self._act_new = QAction("New", self)
        self._act_new.setShortcut(QKeySequence.StandardKey.New)
        self._act_new.triggered.connect(self._new_file)
        toolbar.addAction(self._act_new)

        self._act_open = QAction("Open", self)
        self._act_open.setShortcut(QKeySequence.StandardKey.Open)
        self._act_open.triggered.connect(self._open_file)
        toolbar.addAction(self._act_open)

        self._act_save = QAction("Save", self)
        self._act_save.setShortcut(QKeySequence.StandardKey.Save)
        self._act_save.triggered.connect(self._save_file)
        toolbar.addAction(self._act_save)

        self._act_save_as = QAction("Save As", self)
        self._act_save_as.setShortcut(QKeySequence("Ctrl+Shift+S"))
        self._act_save_as.triggered.connect(self._save_file_as)
        toolbar.addAction(self._act_save_as)

        toolbar.addSeparator()

        # Run / Stop / Clear
        self._act_run = QAction("Run", self)
        self._act_run.setShortcut(QKeySequence("Ctrl+R"))
        self._act_run.triggered.connect(self._run_program)
        toolbar.addAction(self._act_run)

        self._act_stop = QAction("Stop", self)
        self._act_stop.setShortcut(QKeySequence("Ctrl+Shift+R"))
        self._act_stop.setEnabled(False)
        self._act_stop.triggered.connect(self._stop_program)
        toolbar.addAction(self._act_stop)

        toolbar.addSeparator()

        self._act_check = QAction("Check", self)
        self._act_check.setShortcut(QKeySequence("Ctrl+E"))
        self._act_check.triggered.connect(self._check_errors)
        toolbar.addAction(self._act_check)

        self._act_clear = QAction("Clear", self)
        self._act_clear.triggered.connect(self._clear_panels)
        toolbar.addAction(self._act_clear)

        toolbar.addSeparator()

        # Font size
        self._act_zoom_in = QAction("Zoom+", self)
        self._act_zoom_in.setShortcut(QKeySequence.StandardKey.ZoomIn)
        self._act_zoom_in.triggered.connect(self._zoom_in)
        toolbar.addAction(self._act_zoom_in)

        self._act_zoom_out = QAction("Zoom-", self)
        self._act_zoom_out.setShortcut(QKeySequence.StandardKey.ZoomOut)
        self._act_zoom_out.triggered.connect(self._zoom_out)
        toolbar.addAction(self._act_zoom_out)

    # -- Status bar ----------------------------------------------------------
    def _build_statusbar(self):
        self._statusbar = QStatusBar()
        self.setStatusBar(self._statusbar)
        self._statusbar.showMessage("Ready")

        self._pos_label = QLabel("Ln 1, Col 1")
        self._pos_label.setStyleSheet(f"color: {Theme.FG_DIM}; padding-right: 12px;")
        self._statusbar.addPermanentWidget(self._pos_label)

        self._editor.cursorPositionChanged.connect(self._update_cursor_position)

    def _update_cursor_position(self):
        cursor = self._editor.textCursor()
        line = cursor.blockNumber() + 1
        col = cursor.columnNumber() + 1
        self._pos_label.setText(f"Ln {line}, Col {col}")

    def _on_modification_changed(self, modified: bool):
        if modified:
            self._modified_indicator.setText("*")
        else:
            self._modified_indicator.setText("")

    # -- File operations -----------------------------------------------------
    def _new_file(self):
        if self._maybe_save():
            # Notify LSP
            if self._lsp._initialized:
                self._lsp.did_close()

            self._editor.clear()
            self._current_file = None
            self._file_label.setText("untitled.mini")
            self._editor.document().setModified(False)
            self._error_panel.clear_errors()
            self._output_panel.clear()
            self._statusbar.showMessage("New file")

            # Notify LSP of new document
            if self._lsp._initialized:
                self._lsp.did_open("")

    def _open_file(self):
        if not self._maybe_save():
            return
        path, _ = QFileDialog.getOpenFileName(
            self, "Open Mini-C File", "", "Mini-C Files (*.mini);;All Files (*)"
        )
        if path:
            self._load_file(path)

    def _load_file(self, path: str):
        try:
            with open(path, "r", encoding="utf-8") as f:
                content = f.read()

            # Notify LSP of old document close
            if self._lsp._initialized:
                self._lsp.did_close()

            self._editor.setPlainText(content)
            self._current_file = path
            self._editor.document().setModified(False)
            self._file_label.setText(Path(path).name)
            self._statusbar.showMessage(f"Opened: {path}")

            # Notify LSP of new document
            if self._lsp._initialized:
                self._lsp.set_uri(f"file://{path}")
                self._lsp.did_open(content)
        except OSError as e:
            QMessageBox.critical(self, "Error", f"Could not open file:\n{e}")

    def _save_file(self):
        if self._current_file:
            self._write_file(self._current_file)
        else:
            self._save_file_as()

    def _save_file_as(self):
        path, _ = QFileDialog.getSaveFileName(
            self, "Save Mini-C File", "", "Mini-C Files (*.mini);;All Files (*)"
        )
        if path:
            self._write_file(path)

    def _write_file(self, path: str):
        try:
            with open(path, "w", encoding="utf-8") as f:
                f.write(self._editor.toPlainText())
            self._current_file = path
            self._editor.document().setModified(False)
            self._file_label.setText(Path(path).name)
            self._statusbar.showMessage(f"Saved: {path}")

            # Notify LSP
            if self._lsp._initialized:
                self._lsp.set_uri(f"file://{path}")
                self._lsp.did_save(self._editor.toPlainText())
        except OSError as e:
            QMessageBox.critical(self, "Error", f"Could not save file:\n{e}")

    def _maybe_save(self) -> bool:
        if not self._editor.document().isModified():
            return True
        ret = QMessageBox.question(
            self,
            "Mini-C IDE",
            "The document has been modified.\nDo you want to save changes?",
            QMessageBox.StandardButton.Save
            | QMessageBox.StandardButton.Discard
            | QMessageBox.StandardButton.Cancel,
        )
        if ret == QMessageBox.StandardButton.Save:
            self._save_file()
            return True
        elif ret == QMessageBox.StandardButton.Discard:
            return True
        return False

    # -- Run / Check ---------------------------------------------------------
    def _find_compiler(self) -> str | None:
        """Locate the minic binary."""
        candidates = [
            Path(__file__).resolve().parent.parent / "target" / "debug" / "minic",
            Path(__file__).resolve().parent.parent / "target" / "release" / "minic",
        ]
        # Also check the cargo manifest dir for relative resolution
        for c in candidates:
            if c.is_file():
                return str(c)
        # Try PATH
        import shutil
        which = shutil.which("minic")
        if which:
            return which
        return None

    def _run_program(self):
        compiler = self._find_compiler()
        if not compiler:
            self._error_panel.set_errors(
                ["Could not find 'minic' compiler. Build with: cargo build"]
            )
            return

        # Save to temp file if needed
        if self._current_file:
            self._save_file()
            filepath = self._current_file
        else:
            import tempfile
            tmp = tempfile.NamedTemporaryFile(
                suffix=".mini", mode="w", encoding="utf-8", delete=False
            )
            tmp.write(self._editor.toPlainText())
            tmp.close()
            filepath = tmp.name

        self._output_panel.clear()
        self._error_panel.clear_errors()
        self._statusbar.showMessage("Running...")
        self._act_run.setEnabled(False)
        self._act_stop.setEnabled(True)

        self._process = QProcess(self)
        self._process.setProcessChannelMode(QProcess.ProcessChannelMode.SeparateChannels)
        self._process.finished.connect(self._on_process_finished)
        self._process.readyReadStandardOutput.connect(self._on_stdout)
        self._process.readyReadStandardError.connect(self._on_stderr)
        self._process.start(compiler, ["run", filepath])

    def _stop_program(self):
        if self._process and self._process.state() != QProcess.ProcessState.NotRunning:
            self._process.kill()
            self._output_panel.append_output("\n[Process killed]")
            self._statusbar.showMessage("Process stopped")

    def _on_stdout(self):
        if self._process:
            data = self._process.readAllStandardOutput().data().decode("utf-8", errors="replace")
            self._output_panel.append_output(data)

    def _on_stderr(self):
        if self._process:
            data = self._process.readAllStandardError().data().decode("utf-8", errors="replace")
            self._output_panel.append_output(data)

    def _on_process_finished(self, exit_code, _exit_status):
        self._act_run.setEnabled(True)
        self._act_stop.setEnabled(False)

        # Read any remaining output
        if self._process:
            remaining_stdout = self._process.readAllStandardOutput().data().decode("utf-8", errors="replace")
            remaining_stderr = self._process.readAllStandardError().data().decode("utf-8", errors="replace")
            if remaining_stdout:
                self._output_panel.append_output(remaining_stdout)
            if remaining_stderr:
                self._output_panel.append_output(remaining_stderr)

        if exit_code == 0:
            self._statusbar.showMessage("Program finished successfully")
            self._error_panel.clear_errors()
        else:
            self._statusbar.showMessage(f"Program exited with code {exit_code}")
            # Parse errors from output
            output_text = self._output_panel._text.toPlainText()
            lines = output_text.strip().split("\n") if output_text.strip() else []
            all_err = [l for l in lines if l.strip().startswith(("Error:", "Lexical", "Parse", "Semantic", "Runtime"))]
            if all_err:
                self._error_panel.set_errors(all_err)

    def _check_errors(self):
        """Check for errors using LSP or fallback to compiler."""
        if self._lsp._initialized:
            # Use LSP
            text = self._editor.toPlainText()
            self._lsp.did_change(text)
            self._statusbar.showMessage("Checking...", 1000)
            return

        # Fallback: use compiler directly
        compiler = self._find_compiler()
        if not compiler:
            self._error_panel.set_errors(
                ["Could not find 'minic' compiler. Build with: cargo build"]
            )
            return

        if self._current_file:
            self._save_file()
            filepath = self._current_file
        else:
            import tempfile
            tmp = tempfile.NamedTemporaryFile(
                suffix=".mini", mode="w", encoding="utf-8", delete=False
            )
            tmp.write(self._editor.toPlainText())
            tmp.close()
            filepath = tmp.name

        self._error_panel.clear_errors()

        result = subprocess.run(
            [compiler, "run", filepath],
            capture_output=True,
            text=True,
            timeout=10,
        )

        if result.returncode == 0:
            self._error_panel.clear_errors()
            self._statusbar.showMessage("No errors found")
        else:
            err_text = result.stderr.strip() or result.stdout.strip()
            errors = [line for line in err_text.split("\n") if line.strip()]
            if errors:
                self._error_panel.set_errors(errors)
                self._statusbar.showMessage(f"{len(errors)} problem(s) found")
            else:
                self._error_panel.set_errors(["Unknown error occurred"])
                self._statusbar.showMessage("Check failed")

    # -- LSP -----------------------------------------------------------------
    def _start_lsp(self):
        """Start the LSP server."""
        if self._lsp.start():
            self._statusbar.showMessage("LSP server started", 2000)
            # Send initial document content
            self._lsp.did_open(self._editor.toPlainText())
        else:
            self._statusbar.showMessage("LSP server not found, using fallback check", 3000)

    def _on_lsp_diagnostics(self, uri: str, diagnostics: list):
        """Handle diagnostics from LSP server."""
        errors = []
        for diag in diagnostics:
            msg = diag.get("message", "")
            line = diag.get("range", {}).get("start", {}).get("line", 0) + 1
            col = diag.get("range", {}).get("start", {}).get("character", 0) + 1
            severity = diag.get("severity", 1)
            sev_str = "Error" if severity == 1 else "Warning"
            errors.append(f"Line {line}:{col} [{sev_str}] {msg}")

        if errors:
            self._error_panel.set_errors(errors)
            self._statusbar.showMessage(f"{len(errors)} problem(s)", 2000)
        else:
            self._error_panel.clear_errors()
            self._statusbar.showMessage("No errors", 2000)

    def _lsp_check(self):
        """Send document changes to LSP server."""
        if not self._lsp._initialized:
            return
        text = self._editor.toPlainText()
        self._lsp.did_change(text)

    # -- Real-time checking (fallback) ---------------------------------------
    def _on_text_changed(self):
        """Called when editor text changes. Resets the debounce timer."""
        self._check_timer.stop()
        self._check_timer.start()

    # -- Panels --------------------------------------------------------------
    def _clear_panels(self):
        self._error_panel.clear_errors()
        self._output_panel.clear()
        self._statusbar.showMessage("Panels cleared")

    # -- Zoom ----------------------------------------------------------------
    def _zoom_in(self):
        font = self._editor.font()
        if font.pointSize() < 36:
            font.setPointSize(font.pointSize() + 1)
            self._editor.setFont(font)

    def _zoom_out(self):
        font = self._editor.font()
        if font.pointSize() > 8:
            font.setPointSize(font.pointSize() - 1)
            self._editor.setFont(font)

    # -- Default content -----------------------------------------------------
    def _load_example_if_no_file(self):
        example_path = Path(__file__).resolve().parent.parent / "examples" / "fibonacci.mini"
        if example_path.is_file():
            self._load_file(str(example_path))
        else:
            self._editor.setPlainText(
                '// Mini-C IDE\n// Write your program here\n\nint main() {\n    print(42);\n    return 0;\n}\n'
            )
            self._editor.document().setModified(False)

    # -- Close event ---------------------------------------------------------
    def closeEvent(self, event):
        # Stop LSP server
        if self._lsp:
            self._lsp.stop()

        # Clean up temp file
        if hasattr(self, '_temp_check_filepath'):
            try:
                import os
                os.unlink(self._temp_check_filepath)
            except OSError:
                pass
        if self._maybe_save():
            event.accept()
        else:
            event.ignore()


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------
def main():
    # High-DPI scaling
    os.environ.setdefault("QT_ENABLE_HIGHDPI_SCALING", "1")

    app = QApplication(sys.argv)
    app.setApplicationName("Mini-C IDE")
    app.setStyle("Fusion")

    # Dark palette for native widgets (menus, dialogs, etc.)
    palette = QPalette()
    palette.setColor(QPalette.ColorRole.Window, QColor(Theme.BG))
    palette.setColor(QPalette.ColorRole.WindowText, QColor(Theme.FG))
    palette.setColor(QPalette.ColorRole.Base, QColor(Theme.BG_EDITOR))
    palette.setColor(QPalette.ColorRole.AlternateBase, QColor(Theme.BG_PANEL))
    palette.setColor(QPalette.ColorRole.ToolTipBase, QColor(Theme.BG_PANEL))
    palette.setColor(QPalette.ColorRole.ToolTipText, QColor(Theme.FG))
    palette.setColor(QPalette.ColorRole.Text, QColor(Theme.FG))
    palette.setColor(QPalette.ColorRole.Button, QColor(Theme.BG_PANEL))
    palette.setColor(QPalette.ColorRole.ButtonText, QColor(Theme.FG))
    palette.setColor(QPalette.ColorRole.BrightText, QColor(Theme.ERROR))
    palette.setColor(QPalette.ColorRole.Link, QColor(Theme.INFO))
    palette.setColor(QPalette.ColorRole.Highlight, QColor(Theme.SELECTION))
    palette.setColor(QPalette.ColorRole.HighlightedText, QColor(Theme.FG))
    app.setPalette(palette)

    window = MiniCIDE()
    window.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
