#!/usr/bin/env python3
"""
Mini-C Compiler Visualizer
A PySide6 GUI for visualizing compilation stages of a Mini-C compiler.
Requires: PySide6, and optionally graphviz (for CFG rendering).
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from PySide6.QtCore import (
    Qt,
    QProcess,
    Signal,
    Slot,
    QSize,
    QTimer,
    QSettings,
)
from PySide6.QtGui import (
    QAction,
    QColor,
    QFont,
    QFontDatabase,
    QIcon,
    QKeySequence,
    QPainter,
    QPen,
    QBrush,
    QSyntaxHighlighter,
    QTextCharFormat,
    QTextCursor,
    QPixmap,
    QImage,
)
from PySide6.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QDialog,
    QDockWidget,
    QFileDialog,
    QGroupBox,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QMainWindow,
    QMenu,
    QMenuBar,
    QMessageBox,
    QPlainTextEdit,
    QProgressBar,
    QPushButton,
    QSplitter,
    QStatusBar,
    QStyle,
    QTabWidget,
    QTableWidget,
    QTableWidgetItem,
    QTextEdit,
    QToolBar,
    QTreeWidget,
    QTreeWidgetItem,
    QVBoxLayout,
    QWidget,
    QGraphicsScene,
    QGraphicsView,
    QGraphicsPixmapItem,
)

# ---------------------------------------------------------------------------
#  Paths
# ---------------------------------------------------------------------------
PROJECT_ROOT = Path(__file__).resolve().parent.parent
BINARY_PATH = PROJECT_ROOT / "target" / "release" / "minic"
EXAMPLES_DIR = PROJECT_ROOT / "examples"


# ---------------------------------------------------------------------------
#  Syntax highlighter for Mini-C
# ---------------------------------------------------------------------------
class MiniCHighlighter(QSyntaxHighlighter):
    """Syntax highlighter for Mini-C source code."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._rules: list[tuple[re.Pattern, QTextCharFormat]] = []

        # Keywords
        kw_fmt = QTextCharFormat()
        kw_fmt.setForeground(QColor("#C678DD"))
        kw_fmt.setFontWeight(QFont.Weight.Bold)
        keywords = r"\b(int|float|void|if|else|while|for|return|break|continue|print)\b"
        self._rules.append((re.compile(keywords), kw_fmt))

        # Types
        type_fmt = QTextCharFormat()
        type_fmt.setForeground(QColor("#E5C07B"))
        type_fmt.setFontWeight(QFont.Weight.Bold)
        self._rules.append((re.compile(r"\b(int|float|void)\b"), type_fmt))

        # Numbers
        num_fmt = QTextCharFormat()
        num_fmt.setForeground(QColor("#D19A66"))
        self._rules.append((re.compile(r"\b\d+(\.\d+)?\b"), num_fmt))

        # Strings
        str_fmt = QTextCharFormat()
        str_fmt.setForeground(QColor("#98C379"))
        self._rules.append((re.compile(r'"[^"]*"'), str_fmt))

        # Functions / calls
        func_fmt = QTextCharFormat()
        func_fmt.setForeground(QColor("#61AFEF"))
        self._rules.append((re.compile(r"\b[a-zA-Z_]\w*(?=\s*\()"), func_fmt))

        # Single-line comments
        self._comment_fmt = QTextCharFormat()
        self._comment_fmt.setForeground(QColor("#5C6370"))
        self._comment_fmt.setFontItalic(True)

        # Operators
        op_fmt = QTextCharFormat()
        op_fmt.setForeground(QColor("#56B6C2"))
        self._rules.append(
            (re.compile(r"[+\-*/%=<>!&|^~]+"), op_fmt)
        )

    def highlightBlock(self, text: str) -> None:
        for pattern, fmt in self._rules:
            for m in pattern.finditer(text):
                self.setFormat(m.start(), m.end() - m.start(), fmt)

        # Single-line comments
        idx = text.find("//")
        if idx >= 0:
            self.setFormat(idx, len(text) - idx, self._comment_fmt)


# ---------------------------------------------------------------------------
#  IR syntax highlighter
# ---------------------------------------------------------------------------
class IRHighlighter(QSyntaxHighlighter):
    """Syntax highlighter for three-address code / IR."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._current_line = -1

        # Line numbers
        self._ln_fmt = QTextCharFormat()
        self._ln_fmt.setForeground(QColor("#5C6370"))

        # Labels
        self._label_fmt = QTextCharFormat()
        self._label_fmt.setForeground(QColor("#E5C07B"))
        self._label_fmt.setFontWeight(QFont.Weight.Bold)

        # Keywords
        self._kw_fmt = QTextCharFormat()
        self._kw_fmt.setForeground(QColor("#C678DD"))

        # Temporaries
        self._temp_fmt = QTextCharFormat()
        self._temp_fmt.setForeground(QColor("#61AFEF"))

        # Current line highlight
        self._highlight_fmt = QTextCharFormat()
        self._highlight_fmt.setBackground(QColor("#2C3E50"))

    def set_current_line(self, line: int) -> None:
        self._current_line = line
        self.rehighlight()

    def highlightBlock(self, text: str) -> None:
        block_num = self.currentBlock().blockNumber()

        # Highlight current line
        if block_num == self._current_line:
            self.setFormat(0, len(text), self._highlight_fmt)

        # Line-number prefix like "  1:"
        m = re.match(r"^\s*\d+:", text)
        if m:
            self.setFormat(0, m.end(), self._ln_fmt)

        # Labels
        for m in re.finditer(r"\b\w+_\d+:|^\w+:", text):
            self.setFormat(m.start(), m.end() - m.start(), self._label_fmt)

        # Keywords
        keywords = (
            r"\b(function|end|param|return|goto|if|call|print|LABEL)\b"
        )
        for m in re.finditer(keywords, text):
            self.setFormat(m.start(), m.end() - m.start(), self._kw_fmt)

        # Temporaries
        for m in re.finditer(r"\bt\d+\b", text):
            self.setFormat(m.start(), m.end() - m.start(), self._temp_fmt)


# ---------------------------------------------------------------------------
#  Code Editor with line numbers
# ---------------------------------------------------------------------------
class LineNumberArea(QWidget):
    def __init__(self, editor: "CodeEditor"):
        super().__init__(editor)
        self._editor = editor

    def sizeHint(self):
        return QSize(self._editor.line_number_area_width(), 0)

    def paintEvent(self, event):
        self._editor.line_number_area_paint_event(event)


class CodeEditor(QPlainTextEdit):
    """Plain-text editor with line-number gutter."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._line_area = LineNumberArea(self)
        self.blockCountChanged.connect(self._update_line_area_width)
        self.updateRequest.connect(self._update_line_area)
        self.cursorPositionChanged.connect(self.highlightCurrentLine)
        self._update_line_area_width(0)
        self.highlightCurrentLine()

    # -- line number area --
    def line_number_area_width(self) -> int:
        digits = max(1, len(str(self.blockCount())))
        return 10 + self.fontMetrics().horizontalAdvance("9") * digits

    def _update_line_area_width(self, _):
        self.setViewportMargins(self.line_number_area_width(), 0, 0, 0)

    def _update_line_area(self, rect, dy):
        if dy:
            self._line_area.scroll(0, dy)
        else:
            self._line_area.update(0, rect.y(), self._line_area.width(), rect.height())
        if rect.contains(self.viewport().rect()):
            self._update_line_area_width(0)

    def resizeEvent(self, event):
        super().resizeEvent(event)
        cr = self.contentsRect()
        self._line_area.setGeometry(
            cr.left(), cr.top(), self.line_number_area_width(), cr.height()
        )

    def line_number_area_paint_event(self, event):
        painter = QPainter(self._line_area)
        painter.fillRect(event.rect(), QColor("#282C34"))
        block = self.firstVisibleBlock()
        block_number = block.blockNumber()
        top = round(
            self.blockBoundingGeometry(block).translated(self.contentOffset()).top()
        )
        bottom = top + round(self.blockBoundingRect(block).height())
        while block.isValid() and top <= event.rect().bottom():
            if block.isVisible() and bottom >= event.rect().top():
                painter.setPen(QColor("#5C6370"))
                painter.drawText(
                    0,
                    top,
                    self._line_area.width() - 4,
                    self.fontMetrics().height(),
                    Qt.AlignmentFlag.AlignRight,
                    str(block_number + 1),
                )
            block = block.next()
            top = bottom
            bottom = top + round(self.blockBoundingRect(block).height())
            block_number += 1
        painter.end()

    def highlightCurrentLine(self):
        sel = QTextEdit.ExtraSelection()
        sel.format.setBackground(QColor("#2C313A"))
        sel.format.setProperty(QTextCharFormat.Property.FullWidthSelection, True)
        sel.cursor = self.textCursor()
        sel.cursor.clearSelection()
        self.setExtraSelections([sel])


# ---------------------------------------------------------------------------
#  Token table helper
# ---------------------------------------------------------------------------
def parse_tokens(output: str) -> list[dict]:
    """Parse output of `minic tokens`."""
    results = []
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("==="):
            continue
        m = re.match(r"\[(\d+):(\d+)\]\s+(.*)", line)
        if m:
            results.append(
                {
                    "line": int(m.group(1)),
                    "col": int(m.group(2)),
                    "value": m.group(3),
                }
            )
    return results


def parse_quadruples(output: str) -> list[dict]:
    """Parse output of `minic quads`."""
    results = []
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("==="):
            continue
        m = re.match(r"\s*(\d+):\s*\((\w+),\s*([^,]*),\s*([^,]*),\s*([^)]*)\)", line)
        if m:
            results.append(
                {
                    "idx": int(m.group(1)),
                    "op": m.group(2).strip(),
                    "arg1": m.group(3).strip(),
                    "arg2": m.group(4).strip(),
                    "result": m.group(5).strip(),
                }
            )
    return results


def parse_trace(output: str) -> list[dict]:
    """Parse output of `minic trace`."""
    steps: list[dict] = []
    current: dict = {}
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("==="):
            continue
        m = re.match(r"PC:\s*(\d+)\s*\|\s*(.*)", line)
        if m:
            if current:
                steps.append(current)
            current = {
                "pc": int(m.group(1)),
                "instruction": m.group(2).strip(),
                "output": None,
                "variables": {},
            }
            continue
        m2 = re.match(r"Output:\s*(.*)", line)
        if m2 and current:
            current["output"] = m2.group(1).strip()
            continue
        m3 = re.match(r"Vars:\s*\{(.*)\}", line)
        if m3 and current:
            # Parse variables
            var_str = m3.group(1)
            for pair in re.finditer(r'"(\w+)":\s*(\w+)\(([^)]*)\)', var_str):
                name = pair.group(1)
                val = pair.group(3)
                current["variables"][name] = val
    if current:
        steps.append(current)
    return steps


def parse_ir_lines(output: str) -> list[str]:
    """Parse output of `minic ir` into individual lines."""
    lines = []
    for line in output.splitlines():
        if line.strip().startswith("==="):
            continue
        lines.append(line)
    return lines


def parse_cfg_dot(output: str) -> str:
    """Extract DOT content from cfg output."""
    return output.strip()


# ---------------------------------------------------------------------------
#  Run the minic binary
# ---------------------------------------------------------------------------
def run_minic(command: str, source_path: str) -> tuple[str, str, int]:
    """Run the minic binary and return (stdout, stderr, returncode)."""
    if not BINARY_PATH.exists():
        return "", f"Binary not found at {BINARY_PATH}. Run: cargo build --release", 1
    try:
        result = subprocess.run(
            [str(BINARY_PATH), command, source_path],
            capture_output=True,
            text=True,
            timeout=10,
        )
        return result.stdout, result.stderr, result.returncode
    except subprocess.TimeoutExpired:
        return "", "Execution timed out", 1
    except Exception as e:
        return "", str(e), 1


# ---------------------------------------------------------------------------
#  CFG Viewer Widget
# ---------------------------------------------------------------------------
class CFGViewer(QWidget):
    """Widget that renders a DOT graph as an image using graphviz."""

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._label = QLabel("Compile a program to see the Control Flow Graph")
        self._label.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._label.setStyleSheet("color: #5C6370; font-size: 14px;")
        layout.addWidget(self._label)

        self._scene = QGraphicsScene(self)
        self._view = QGraphicsView(self._scene)
        self._view.setRenderHint(QPainter.RenderHint.Antialiasing)
        self._view.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
        layout.addWidget(self._view)

        self._dot_source = ""

    def set_dot(self, dot_source: str) -> None:
        self._dot_source = dot_source
        if not dot_source.strip():
            self._label.setText("No CFG data available")
            self._scene.clear()
            return
        self._render()

    def _render(self):
        try:
            with tempfile.NamedTemporaryFile(
                suffix=".dot", mode="w", delete=False
            ) as f:
                f.write(self._dot_source)
                dot_path = f.name

            png_path = dot_path + ".png"
            result = subprocess.run(
                ["dot", "-Tpng", "-Gdpi=150", dot_path, "-o", png_path],
                capture_output=True,
                text=True,
                timeout=10,
            )
            if result.returncode != 0:
                self._label.setText(f"Graphviz error:\n{result.stderr}")
                return

            self._scene.clear()
            image = QImage(png_path)
            if image.isNull():
                self._label.setText("Failed to render CFG image")
                return
            pixmap = QPixmap.fromImage(image)
            self._scene.addPixmap(pixmap)
            self._scene.setSceneRect(self._scene.itemsBoundingRect())
            self._view.fitInView(
                self._scene.sceneRect(), Qt.AspectRatioMode.KeepAspectRatio
            )
            self._label.hide()
        except FileNotFoundError:
            self._label.setText(
                "Graphviz not found. Install with: sudo pacman -S graphviz"
            )
        except Exception as e:
            self._label.setText(f"Error rendering CFG: {e}")
        finally:
            try:
                os.unlink(dot_path)
                os.unlink(png_path)
            except Exception:
                pass

    def resizeEvent(self, event):
        super().resizeEvent(event)
        if self._scene.items():
            self._view.fitInView(
                self._scene.sceneRect(), Qt.AspectRatioMode.KeepAspectRatio
            )


# ---------------------------------------------------------------------------
#  AST Viewer Widget
# ---------------------------------------------------------------------------
class ASTViewer(QWidget):
    """Widget for displaying AST from JSON output."""

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._tree = QTreeWidget()
        self._tree.setHeaderLabels(["Node", "Value"])
        self._tree.setColumnCount(2)
        self._tree.header().setStretchLastSection(True)
        self._tree.header().setSectionResizeMode(
            0, QHeaderView.ResizeMode.ResizeToContents
        )
        layout.addWidget(self._tree)

        self._info_label = QLabel("Compile a program to see the AST (from JSON IR)")
        self._info_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._info_label.setStyleSheet("color: #5C6370; font-size: 12px; padding: 4px;")
        layout.addWidget(self._info_label)

    def set_json_data(self, json_text: str) -> None:
        """Parse JSON IR and display as tree."""
        self._tree.clear()
        try:
            data = json.loads(json_text)
        except json.JSONDecodeError as e:
            self._info_label.setText(f"JSON parse error: {e}")
            return

        root = QTreeWidgetItem(["IR Program", ""])
        self._tree.addTopLevelItem(root)

        # Globals
        if "globals" in data and data["globals"]:
            globals_node = QTreeWidgetItem(["Globals", ""])
            root.addChild(globals_node)
            for g in data["globals"]:
                globals_node.addChild(QTreeWidgetItem([str(g), ""]))

        # Instructions grouped by function
        if "instructions" in data:
            instrs_node = QTreeWidgetItem(["Instructions", f"{len(data['instructions'])} total"])
            root.addChild(instrs_node)

            current_func = None
            func_node = None
            for i, instr in enumerate(data["instructions"]):
                op = instr.get("op", "?")
                arg1 = self._value_str(instr.get("arg1"))
                arg2 = self._value_str(instr.get("arg2"))
                result = self._value_str(instr.get("result"))

                if op == "FuncBegin":
                    current_func = arg1
                    func_node = QTreeWidgetItem([f"function {arg1}", ""])
                    instrs_node.addChild(func_node)
                    continue
                elif op == "FuncEnd":
                    current_func = None
                    func_node = None
                    continue

                label = f"[{i}] {op}"
                parts = []
                if arg1 and arg1 != "_":
                    parts.append(f"arg1={arg1}")
                if arg2 and arg2 != "_":
                    parts.append(f"arg2={arg2}")
                if result and result != "_":
                    parts.append(f"result={result}")

                node = QTreeWidgetItem([label, ", ".join(parts)])
                if func_node:
                    func_node.addChild(node)
                else:
                    instrs_node.addChild(node)

        root.setExpanded(True)
        for i in range(root.childCount()):
            root.child(i).setExpanded(True)
        self._info_label.setText(
            f"IR Program: {len(data.get('instructions', []))} instructions"
        )

    @staticmethod
    def _value_str(val) -> str:
        if val is None:
            return "_"
        if isinstance(val, dict):
            for k, v in val.items():
                return f"{k}({v})"
        return str(val)


# ---------------------------------------------------------------------------
#  Token Viewer Tab
# ---------------------------------------------------------------------------
class TokenViewer(QWidget):
    """Displays tokens in a table."""

    COLUMNS = ["Line", "Column", "Token Value"]

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._table = QTableWidget()
        self._table.setColumnCount(len(self.COLUMNS))
        self._table.setHorizontalHeaderLabels(self.COLUMNS)
        self._table.horizontalHeader().setStretchLastSection(True)
        self._table.setAlternatingRowColors(True)
        self._table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self._table.setSelectionBehavior(QTableWidget.SelectionBehavior.SelectRows)
        layout.addWidget(self._table)

        self._count_label = QLabel("")
        self._count_label.setStyleSheet("color: #5C6370; padding: 2px;")
        layout.addWidget(self._count_label)

    def set_tokens(self, tokens: list[dict]) -> None:
        self._table.setRowCount(len(tokens))
        for i, tok in enumerate(tokens):
            self._table.setItem(i, 0, QTableWidgetItem(str(tok["line"])))
            self._table.setItem(i, 1, QTableWidgetItem(str(tok["col"])))
            item = QTableWidgetItem(tok["value"])
            # Color-code certain tokens
            val = tok["value"]
            if val in ("int", "float", "void", "if", "else", "while", "for",
                        "return", "break", "continue"):
                item.setForeground(QColor("#C678DD"))
            elif val == "print":
                item.setForeground(QColor("#61AFEF"))
            elif re.match(r"^\d", val):
                item.setForeground(QColor("#D19A66"))
            self._table.setItem(i, 2, item)
        self._count_label.setText(f"{len(tokens)} tokens")


# ---------------------------------------------------------------------------
#  Quadruples Viewer Tab
# ---------------------------------------------------------------------------
class QuadViewer(QWidget):
    """Displays quadruples in a table."""

    COLUMNS = ["Index", "Operator", "Arg1", "Arg2", "Result"]

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._table = QTableWidget()
        self._table.setColumnCount(len(self.COLUMNS))
        self._table.setHorizontalHeaderLabels(self.COLUMNS)
        self._table.horizontalHeader().setStretchLastSection(True)
        self._table.setAlternatingRowColors(True)
        self._table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self._table.setSelectionBehavior(QTableWidget.SelectionBehavior.SelectRows)
        layout.addWidget(self._table)

        self._count_label = QLabel("")
        self._count_label.setStyleSheet("color: #5C6370; padding: 2px;")
        layout.addWidget(self._count_label)

    def set_quads(self, quads: list[dict]) -> None:
        self._table.setRowCount(len(quads))
        for i, q in enumerate(quads):
            self._table.setItem(i, 0, QTableWidgetItem(str(q["idx"])))
            op_item = QTableWidgetItem(q["op"])
            op_item.setForeground(QColor("#C678DD"))
            op_item.setFont(QFont("", -1, QFont.Weight.Bold))
            self._table.setItem(i, 1, op_item)
            self._table.setItem(i, 2, QTableWidgetItem(q["arg1"]))
            self._table.setItem(i, 3, QTableWidgetItem(q["arg2"]))
            self._table.setItem(i, 4, QTableWidgetItem(q["result"]))
        self._count_label.setText(f"{len(quads)} quadruples")


# ---------------------------------------------------------------------------
#  Execution Trace Viewer Tab
# ---------------------------------------------------------------------------
class TraceViewer(QWidget):
    """Displays execution trace with step-through capability."""

    step_changed = Signal(int)

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)

        # Controls
        ctrl = QHBoxLayout()
        self._btn_first = QPushButton("|< First")
        self._btn_prev = QPushButton("< Prev")
        self._btn_next = QPushButton("Next >")
        self._btn_last = QPushButton("Last >|")
        self._step_label = QLabel("Step 0 / 0")
        self._step_label.setStyleSheet(
            "font-weight: bold; color: #61AFEF; padding: 0 12px;"
        )

        for btn in (self._btn_first, self._btn_prev, self._btn_next, self._btn_last):
            btn.setFixedHeight(30)

        ctrl.addWidget(self._btn_first)
        ctrl.addWidget(self._btn_prev)
        ctrl.addWidget(self._step_label)
        ctrl.addWidget(self._btn_next)
        ctrl.addWidget(self._btn_last)
        ctrl.addStretch()
        layout.addLayout(ctrl)

        # Splitter: instruction table + variable state
        splitter = QSplitter(Qt.Orientation.Horizontal)

        # Instruction table
        self._table = QTableWidget()
        self._table.setColumnCount(4)
        self._table.setHorizontalHeaderLabels(["PC", "Instruction", "Output", "Variables"])
        self._table.horizontalHeader().setStretchLastSection(True)
        self._table.setAlternatingRowColors(True)
        self._table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self._table.setSelectionBehavior(QTableWidget.SelectionBehavior.SelectRows)
        splitter.addWidget(self._table)

        # Variable state panel
        var_group = QGroupBox("Variable State")
        var_layout = QVBoxLayout(var_group)
        self._var_table = QTableWidget()
        self._var_table.setColumnCount(2)
        self._var_table.setHorizontalHeaderLabels(["Variable", "Value"])
        self._var_table.horizontalHeader().setStretchLastSection(True)
        self._var_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        var_layout.addWidget(self._var_table)
        splitter.addWidget(var_group)

        splitter.setSizes([600, 300])
        layout.addWidget(splitter)

        self._steps: list[dict] = []
        self._current_step = -1

        self._btn_first.clicked.connect(self._go_first)
        self._btn_prev.clicked.connect(self._go_prev)
        self._btn_next.clicked.connect(self._go_next)
        self._btn_last.clicked.connect(self._go_last)

    def set_trace(self, steps: list[dict]) -> None:
        self._steps = steps
        self._table.setRowCount(len(steps))
        for i, s in enumerate(steps):
            self._table.setItem(i, 0, QTableWidgetItem(str(s["pc"])))
            self._table.setItem(i, 1, QTableWidgetItem(s["instruction"]))
            self._table.setItem(i, 2, QTableWidgetItem(s.get("output") or ""))
            vars_str = ", ".join(f"{k}={v}" for k, v in s.get("variables", {}).items())
            self._table.setItem(i, 3, QTableWidgetItem(vars_str))

        if steps:
            self._go_first()
        else:
            self._current_step = -1
            self._update_label()

    def _go_first(self):
        if self._steps:
            self._set_step(0)

    def _go_prev(self):
        if self._current_step > 0:
            self._set_step(self._current_step - 1)

    def _go_next(self):
        if self._current_step < len(self._steps) - 1:
            self._set_step(self._current_step + 1)

    def _go_last(self):
        if self._steps:
            self._set_step(len(self._steps) - 1)

    def _set_step(self, idx: int):
        self._current_step = idx
        self._table.selectRow(idx)
        self._table.scrollTo(self._table.model().index(idx, 0))
        self._update_label()
        self._update_vars()
        self.step_changed.emit(idx)

    def _update_label(self):
        total = len(self._steps)
        self._step_label.setText(
            f"Step {self._current_step + 1} / {total}" if total else "No trace data"
        )

    def _update_vars(self):
        if not self._steps or self._current_step < 0:
            self._var_table.setRowCount(0)
            return
        step = self._steps[self._current_step]
        variables = step.get("variables", {})
        self._var_table.setRowCount(len(variables))
        for i, (k, v) in enumerate(sorted(variables.items())):
            name_item = QTableWidgetItem(k)
            name_item.setForeground(QColor("#E5C07B"))
            self._var_table.setItem(i, 0, name_item)
            val_item = QTableWidgetItem(v)
            val_item.setForeground(QColor("#98C379"))
            self._var_table.setItem(i, 1, val_item)

    def get_current_pc(self) -> int:
        if 0 <= self._current_step < len(self._steps):
            return self._steps[self._current_step]["pc"]
        return -1


# ---------------------------------------------------------------------------
#  Main Window
# ---------------------------------------------------------------------------
class MainWindow(QMainWindow):
    """Main application window for the Mini-C Compiler Visualizer."""

    DARK_STYLE = """
    QMainWindow, QWidget {
        background-color: #282C34;
        color: #ABB2BF;
    }
    QPlainTextEdit, QTextEdit, QTableWidget, QTreeWidget {
        background-color: #282C34;
        color: #ABB2BF;
        border: 1px solid #3E4451;
        font-family: 'Consolas', 'Courier New', monospace;
        font-size: 13px;
    }
    QTableWidget::item:selected, QTreeWidget::item:selected {
        background-color: #3E4451;
    }
    QHeaderView::section {
        background-color: #21252B;
        color: #ABB2BF;
        border: 1px solid #3E4451;
        padding: 4px;
    }
    QPushButton {
        background-color: #3E4451;
        color: #ABB2BF;
        border: 1px solid #4B5263;
        border-radius: 4px;
        padding: 5px 14px;
        font-weight: bold;
    }
    QPushButton:hover {
        background-color: #4B5263;
    }
    QPushButton:pressed {
        background-color: #528BFF;
        color: white;
    }
    QComboBox {
        background-color: #3E4451;
        color: #ABB2BF;
        border: 1px solid #4B5263;
        border-radius: 4px;
        padding: 4px 8px;
    }
    QComboBox QAbstractItemView {
        background-color: #282C34;
        color: #ABB2BF;
        selection-background-color: #3E4451;
    }
    QTabWidget::pane {
        border: 1px solid #3E4451;
    }
    QTabBar::tab {
        background-color: #21252B;
        color: #ABB2BF;
        border: 1px solid #3E4451;
        padding: 6px 16px;
    }
    QTabBar::tab:selected {
        background-color: #282C34;
        color: #61AFEF;
        border-bottom-color: #282C34;
    }
    QGroupBox {
        border: 1px solid #3E4451;
        border-radius: 4px;
        margin-top: 8px;
        padding-top: 8px;
        font-weight: bold;
        color: #61AFEF;
    }
    QGroupBox::title {
        subcontrol-origin: margin;
        subcontrol-position: top left;
        padding: 0 6px;
    }
    QSplitter::handle {
        background-color: #3E4451;
    }
    QLabel {
        color: #ABB2BF;
    }
    QStatusBar {
        background-color: #21252B;
        color: #5C6370;
    }
    QMenuBar {
        background-color: #21252B;
        color: #ABB2BF;
    }
    QMenuBar::item:selected {
        background-color: #3E4451;
    }
    QMenu {
        background-color: #282C34;
        color: #ABB2BF;
    }
    QMenu::item:selected {
        background-color: #3E4451;
    }
    QToolBar {
        background-color: #21252B;
        border: none;
        spacing: 4px;
    }
    """

    def __init__(self):
        super().__init__()
        self.setWindowTitle("Mini-C Compiler Visualizer")
        self.setMinimumSize(1200, 800)
        self.resize(1400, 900)

        self.setStyleSheet(self.DARK_STYLE)

        self._current_file: str | None = None
        self._ir_lines: list[str] = []
        self._trace_steps: list[dict] = []

        self._setup_ui()
        self._setup_menus()
        self._setup_toolbar()
        self._setup_statusbar()
        self._load_example_list()

    # -- UI Setup --
    def _setup_ui(self):
        central = QWidget()
        self.setCentralWidget(central)
        main_layout = QHBoxLayout(central)
        main_layout.setContentsMargins(4, 4, 4, 4)

        # Main vertical splitter: top area + output
        v_splitter = QSplitter(Qt.Orientation.Vertical)

        # Horizontal splitter: editor + visualization
        h_splitter = QSplitter(Qt.Orientation.Horizontal)

        # --- Left: Code Editor ---
        editor_group = QGroupBox("Source Code")
        editor_layout = QVBoxLayout(editor_group)
        editor_layout.setContentsMargins(4, 16, 4, 4)

        # Editor toolbar
        editor_bar = QHBoxLayout()

        self._example_combo = QComboBox()
        self._example_combo.setMinimumWidth(180)
        self._example_combo.currentIndexChanged.connect(self._on_example_selected)
        editor_bar.addWidget(QLabel("Examples:"))
        editor_bar.addWidget(self._example_combo)

        self._btn_load = QPushButton("Load File")
        self._btn_load.clicked.connect(self._load_file)
        editor_bar.addWidget(self._btn_load)

        self._btn_save = QPushButton("Save File")
        self._btn_save.clicked.connect(self._save_file)
        editor_bar.addWidget(self._btn_save)

        editor_bar.addStretch()
        editor_layout.addLayout(editor_bar)

        self._editor = CodeEditor()
        self._editor.setPlaceholderText("// Write your Mini-C code here...")
        font = QFont("Consolas", 13)
        font.setStyleHint(QFont.StyleHint.Monospace)
        self._editor.setFont(font)
        self._highlighter = MiniCHighlighter(self._editor.document())
        editor_layout.addWidget(self._editor)

        h_splitter.addWidget(editor_group)

        # --- Right: Visualization Tabs ---
        viz_group = QGroupBox("Visualization")
        viz_layout = QVBoxLayout(viz_group)
        viz_layout.setContentsMargins(4, 16, 4, 4)

        self._tabs = QTabWidget()

        # Tokens tab
        self._token_viewer = TokenViewer()
        self._tabs.addTab(self._token_viewer, "Tokens")

        # AST tab
        self._ast_viewer = ASTViewer()
        self._tabs.addTab(self._ast_viewer, "AST / IR Structure")

        # IR tab
        ir_widget = QWidget()
        ir_layout = QVBoxLayout(ir_widget)
        ir_layout.setContentsMargins(0, 0, 0, 0)
        self._ir_text = QPlainTextEdit()
        self._ir_text.setReadOnly(True)
        ir_font = QFont("Consolas", 13)
        ir_font.setStyleHint(QFont.StyleHint.Monospace)
        self._ir_text.setFont(ir_font)
        self._ir_highlighter = IRHighlighter(self._ir_text.document())
        ir_layout.addWidget(self._ir_text)
        self._tabs.addTab(ir_widget, "Three-Address Code")

        # Quadruples tab
        self._quad_viewer = QuadViewer()
        self._tabs.addTab(self._quad_viewer, "Quadruples")

        # CFG tab
        self._cfg_viewer = CFGViewer()
        self._tabs.addTab(self._cfg_viewer, "Control Flow Graph")

        # Execution Trace tab
        self._trace_viewer = TraceViewer()
        self._trace_viewer.step_changed.connect(self._on_trace_step_changed)
        self._tabs.addTab(self._trace_viewer, "Execution Trace")

        viz_layout.addWidget(self._tabs)
        h_splitter.addWidget(viz_group)

        h_splitter.setSizes([500, 700])
        v_splitter.addWidget(h_splitter)

        # --- Bottom: Output Panel ---
        output_group = QGroupBox("Output")
        output_layout = QVBoxLayout(output_group)
        output_layout.setContentsMargins(4, 16, 4, 4)

        self._output_text = QPlainTextEdit()
        self._output_text.setReadOnly(True)
        out_font = QFont("Consolas", 12)
        out_font.setStyleHint(QFont.StyleHint.Monospace)
        self._output_text.setFont(out_font)
        self._output_text.setMaximumBlockCount(5000)
        self._output_text.setStyleSheet(
            "QPlainTextEdit { background-color: #1E2127; color: #98C379; }"
        )
        output_layout.addWidget(self._output_text)

        v_splitter.addWidget(output_group)
        v_splitter.setSizes([650, 150])

        main_layout.addWidget(v_splitter)

    def _setup_menus(self):
        menubar = self.menuBar()

        # File menu
        file_menu = menubar.addMenu("&File")
        file_menu.addAction("&New", self._new_file, QKeySequence.StandardKey.New)
        file_menu.addAction("&Open...", self._load_file, QKeySequence.StandardKey.Open)
        file_menu.addAction("&Save", self._save_file, QKeySequence.StandardKey.Save)
        file_menu.addAction(
            "Save &As...", self._save_file_as, QKeySequence.StandardKey.SaveAs
        )
        file_menu.addSeparator()
        file_menu.addAction("E&xit", self.close, QKeySequence.StandardKey.Quit)

        # Compile menu
        compile_menu = menubar.addMenu("&Compile")
        compile_menu.addAction(
            "Compile && &Run", self._compile_run, QKeySequence("Ctrl+R")
        )
        compile_menu.addAction("Show &Tokens", self._show_tokens, QKeySequence("Ctrl+T"))
        compile_menu.addAction("Show &IR", self._show_ir, QKeySequence("Ctrl+I"))
        compile_menu.addAction("Show &Quadruples", self._show_quads)
        compile_menu.addAction("Show C&FG", self._show_cfg)
        compile_menu.addAction("Show &Trace", self._show_trace)
        compile_menu.addAction("Show &JSON", self._show_json)
        compile_menu.addSeparator()
        compile_menu.addAction("&All Analyses", self._run_all, QKeySequence("Ctrl+Shift+R"))

    def _setup_toolbar(self):
        toolbar = QToolBar("Main Toolbar")
        toolbar.setIconSize(QSize(20, 20))
        self.addToolBar(toolbar)

        # Compile & Run
        self._btn_run = QPushButton("  Compile && Run  ")
        self._btn_run.setStyleSheet(
            "QPushButton { background-color: #3A7B4D; color: white; font-weight: bold; "
            "padding: 6px 18px; border-radius: 4px; }"
            "QPushButton:hover { background-color: #4A9B5D; }"
        )
        self._btn_run.clicked.connect(self._compile_run)
        toolbar.addWidget(self._btn_run)

        toolbar.addSeparator()

        # All Analyses
        btn_all = QPushButton("  All Analyses  ")
        btn_all.setStyleSheet(
            "QPushButton { background-color: #3E4451; color: #61AFEF; font-weight: bold; "
            "padding: 6px 18px; border-radius: 4px; }"
            "QPushButton:hover { background-color: #4B5263; }"
        )
        btn_all.clicked.connect(self._run_all)
        toolbar.addWidget(btn_all)

        toolbar.addSeparator()

        # Individual buttons
        for label, slot in [
            ("Tokens", self._show_tokens),
            ("IR", self._show_ir),
            ("Quads", self._show_quads),
            ("CFG", self._show_cfg),
            ("Trace", self._show_trace),
        ]:
            btn = QPushButton(f" {label} ")
            btn.setFixedHeight(30)
            btn.clicked.connect(slot)
            toolbar.addWidget(btn)

    def _setup_statusbar(self):
        self._statusbar = QStatusBar()
        self.setStatusBar(self._statusbar)
        self._statusbar.showMessage("Ready")

    def _load_example_list(self):
        self._example_combo.clear()
        self._example_combo.addItem("-- Select Example --")
        if EXAMPLES_DIR.exists():
            for f in sorted(EXAMPLES_DIR.glob("*.mini")):
                self._example_combo.addItem(f.name, str(f))

    @Slot(int)
    def _on_example_selected(self, index: int):
        if index <= 0:
            return
        path = self._example_combo.itemData(index)
        if path and os.path.isfile(path):
            with open(path, "r") as f:
                self._editor.setPlainText(f.read())
            self._current_file = path
            self._statusbar.showMessage(f"Loaded: {path}")

    def _new_file(self):
        self._editor.clear()
        self._current_file = None
        self._statusbar.showMessage("New file")

    def _load_file(self):
        path, _ = QFileDialog.getOpenFileName(
            self, "Open Mini-C File", str(EXAMPLES_DIR), "Mini-C Files (*.mini);;All Files (*)"
        )
        if path:
            with open(path, "r") as f:
                self._editor.setPlainText(f.read())
            self._current_file = path
            self._statusbar.showMessage(f"Loaded: {path}")

    def _save_file(self):
        if self._current_file:
            self._write_to_file(self._current_file)
        else:
            self._save_file_as()

    def _save_file_as(self):
        path, _ = QFileDialog.getSaveFileName(
            self, "Save Mini-C File", str(EXAMPLES_DIR), "Mini-C Files (*.mini);;All Files (*)"
        )
        if path:
            self._current_file = path
            self._write_to_file(path)

    def _write_to_file(self, path: str):
        with open(path, "w") as f:
            f.write(self._editor.toPlainText())
        self._statusbar.showMessage(f"Saved: {path}")

    def _get_source_path(self) -> str | None:
        """Write current editor content to a temp file and return its path."""
        source = self._editor.toPlainText().strip()
        if not source:
            self._output_text.setPlainText("Error: No source code to compile.")
            return None

        if self._current_file:
            # Save current content to the file
            self._write_to_file(self._current_file)
            return self._current_file
        else:
            # Write to a temp file
            tmp = tempfile.NamedTemporaryFile(
                suffix=".mini", mode="w", delete=False, dir=str(EXAMPLES_DIR)
            )
            tmp.write(source)
            tmp.close()
            return tmp.name

    def _log_output(self, title: str, stdout: str, stderr: str):
        """Append compilation output to the output panel."""
        self._output_text.appendPlainText(f"{'=' * 60}")
        self._output_text.appendPlainText(f"[{title}]")
        if stdout:
            self._output_text.appendPlainText(stdout)
        if stderr:
            # Color errors red by selecting and formatting
            cursor = self._output_text.textCursor()
            cursor.movePosition(QTextCursor.MoveOperation.End)
            self._output_text.setTextCursor(cursor)
            self._output_text.appendPlainText(f"ERRORS:\n{stderr}")
        self._output_text.appendPlainText("")

    # -- Compilation commands --
    def _compile_run(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Running program...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("run", path)
        self._output_text.clear()
        if stdout:
            self._output_text.appendPlainText(stdout)
        if stderr:
            self._output_text.appendPlainText(f"ERRORS:\n{stderr}")
        self._statusbar.showMessage("Run complete" if rc == 0 else "Run failed")

    def _show_tokens(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Tokenizing...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("tokens", path)
        tokens = parse_tokens(stdout)
        self._token_viewer.set_tokens(tokens)
        self._tabs.setCurrentWidget(self._token_viewer)
        self._log_output("Tokens", stdout, stderr)
        self._statusbar.showMessage(f"Found {len(tokens)} tokens")

    def _show_ir(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Generating IR...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("ir", path)
        self._ir_lines = parse_ir_lines(stdout)
        self._ir_text.setPlainText(stdout)
        self._tabs.setCurrentWidget(self._ir_text.parent())
        self._log_output("Three-Address Code", stdout, stderr)
        self._statusbar.showMessage("IR generated")

    def _show_quads(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Generating quadruples...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("quads", path)
        quads = parse_quadruples(stdout)
        self._quad_viewer.set_quads(quads)
        self._tabs.setCurrentWidget(self._quad_viewer)
        self._log_output("Quadruples", stdout, stderr)
        self._statusbar.showMessage(f"Found {len(quads)} quadruples")

    def _show_cfg(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Generating CFG...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("cfg", path)
        dot_src = parse_cfg_dot(stdout)
        self._cfg_viewer.set_dot(dot_src)
        self._tabs.setCurrentWidget(self._cfg_viewer)
        self._log_output("Control Flow Graph", stdout, stderr)
        self._statusbar.showMessage("CFG generated")

    def _show_trace(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Generating execution trace...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("trace", path)
        self._trace_steps = parse_trace(stdout)
        self._trace_viewer.set_trace(self._trace_steps)
        self._tabs.setCurrentWidget(self._trace_viewer)
        self._log_output("Execution Trace", stdout, stderr)
        self._statusbar.showMessage(f"Trace: {len(self._trace_steps)} steps")

    def _show_json(self):
        path = self._get_source_path()
        if not path:
            return
        self._statusbar.showMessage("Generating JSON...")
        QApplication.processEvents()
        stdout, stderr, rc = run_minic("json", path)
        self._ast_viewer.set_json_data(stdout)
        self._tabs.setCurrentWidget(self._ast_viewer)
        self._log_output("JSON IR", stdout, stderr)
        self._statusbar.showMessage("JSON IR generated")

    def _run_all(self):
        """Run all analyses at once."""
        path = self._get_source_path()
        if not path:
            return
        self._output_text.clear()
        self._statusbar.showMessage("Running all analyses...")
        QApplication.processEvents()

        # Tokens
        stdout, stderr, _ = run_minic("tokens", path)
        tokens = parse_tokens(stdout)
        self._token_viewer.set_tokens(tokens)
        self._log_output("Tokens", stdout, stderr)

        # IR
        stdout, stderr, _ = run_minic("ir", path)
        self._ir_lines = parse_ir_lines(stdout)
        self._ir_text.setPlainText(stdout)
        self._log_output("Three-Address Code", stdout, stderr)

        # Quadruples
        stdout, stderr, _ = run_minic("quads", path)
        quads = parse_quadruples(stdout)
        self._quad_viewer.set_quads(quads)
        self._log_output("Quadruples", stdout, stderr)

        # CFG
        stdout, stderr, _ = run_minic("cfg", path)
        self._cfg_viewer.set_dot(parse_cfg_dot(stdout))
        self._log_output("CFG", stdout, stderr)

        # Trace
        stdout, stderr, _ = run_minic("trace", path)
        self._trace_steps = parse_trace(stdout)
        self._trace_viewer.set_trace(self._trace_steps)
        self._log_output("Trace", stdout, stderr)

        # JSON (for AST view)
        stdout, stderr, _ = run_minic("json", path)
        self._ast_viewer.set_json_data(stdout)
        self._log_output("JSON IR", stdout, stderr)

        # Run
        stdout, stderr, _ = run_minic("run", path)
        self._log_output("Program Output", stdout, stderr)

        self._statusbar.showMessage(
            f"All analyses complete: {len(tokens)} tokens, "
            f"{len(quads)} quads, {len(self._trace_steps)} trace steps"
        )

    @Slot(int)
    def _on_trace_step_changed(self, step_idx: int):
        """Highlight corresponding IR line when stepping through trace."""
        pc = self._trace_viewer.get_current_pc()
        if pc < 0 or not self._ir_lines:
            return

        # The PC values in the trace correspond to instruction indices.
        # In the IR text, instructions are numbered. Find the line
        # that contains the matching instruction number.
        target_line = -1
        for i, line in enumerate(self._ir_lines):
            m = re.match(r"\s*(\d+):", line)
            if m and int(m.group(1)) == pc:
                target_line = i
                break

        if target_line >= 0:
            self._ir_highlighter.set_current_line(target_line)
            # Scroll to the line in IR view
            block = self._ir_text.document().findBlockByNumber(target_line)
            cursor = self._ir_text.textCursor()
            cursor.setPosition(block.position())
            self._ir_text.setTextCursor(cursor)
            self._ir_text.ensureCursorVisible()


# ---------------------------------------------------------------------------
#  Entry point
# ---------------------------------------------------------------------------
def main():
    app = QApplication(sys.argv)
    app.setApplicationName("Mini-C Compiler Visualizer")
    app.setOrganizationName("CompilerCourse")

    # Use Fusion style for consistent cross-platform look
    app.setStyle("Fusion")

    window = MainWindow()
    window.show()

    # Load first example by default if available
    if EXAMPLES_DIR.exists():
        examples = sorted(EXAMPLES_DIR.glob("*.mini"))
        if examples:
            with open(examples[0], "r") as f:
                window._editor.setPlainText(f.read())
            window._current_file = str(examples[0])
            window._example_combo.setCurrentIndex(1)

    sys.exit(app.exec())


if __name__ == "__main__":
    main()
