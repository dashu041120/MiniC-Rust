"""
IDE + Visualizer page — unified editor with compilation visualization.
Merges the code editor (with LSP) and all visualization tabs into one view.
"""

import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QSplitter, QTabWidget,
    QPushButton, QLabel, QComboBox, QTableWidget, QTableWidgetItem,
    QHeaderView, QTreeWidget, QTreeWidgetItem, QPlainTextEdit,
    QTextEdit, QFrame, QFileDialog, QToolBar, QGraphicsScene,
    QGraphicsView, QMessageBox, QSizePolicy,
)
from PySide6.QtCore import Qt, QProcess, QTimer, Signal, QSize
from PySide6.QtGui import (
    QFont, QColor, QPainter, QPixmap, QImage, QAction, QKeySequence,
)

from .theme import MD3
from .widgets import CodeEditor, MiniCHighlighter, IRHighlighter, OutputPanel, ProblemPanel
from .lsp_client import LSPClient


# ---------------------------------------------------------------------------
# Paths
# ---------------------------------------------------------------------------
PROJECT_ROOT = Path(__file__).resolve().parent.parent
BINARY_CANDIDATES = [
    PROJECT_ROOT / "target" / "release" / "minic",
    PROJECT_ROOT / "target" / "debug" / "minic",
]
EXAMPLES_DIR = PROJECT_ROOT / "examples"


def find_compiler() -> str | None:
    for p in BINARY_CANDIDATES:
        if p.is_file():
            return str(p)
    import shutil
    return shutil.which("minic")


def run_minic(command: str, source_path: str) -> tuple[str, str, int]:
    compiler = find_compiler()
    if not compiler:
        return "", "minic binary not found. Run: cargo build", 1
    try:
        result = subprocess.run(
            [compiler, command, source_path],
            capture_output=True, text=True, timeout=10,
        )
        return result.stdout, result.stderr, result.returncode
    except subprocess.TimeoutExpired:
        return "", "Execution timed out", 1
    except Exception as e:
        return "", str(e), 1


# ---------------------------------------------------------------------------
# Parsers (from visualizer.py)
# ---------------------------------------------------------------------------
def parse_tokens(output: str) -> list[dict]:
    results = []
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("==="):
            continue
        m = re.match(r"\[(\d+):(\d+)\]\s+(.*)", line)
        if m:
            results.append({"line": int(m.group(1)), "col": int(m.group(2)), "value": m.group(3)})
    return results


def parse_quadruples(output: str) -> list[dict]:
    results = []
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("==="):
            continue
        m = re.match(r"\s*(\d+):\s*\((\w+),\s*([^,]*),\s*([^,]*),\s*([^)]*)\)", line)
        if m:
            results.append({
                "idx": int(m.group(1)), "op": m.group(2).strip(),
                "arg1": m.group(3).strip(), "arg2": m.group(4).strip(),
                "result": m.group(5).strip(),
            })
    return results


def parse_trace(output: str) -> list[dict]:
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
            current = {"pc": int(m.group(1)), "instruction": m.group(2).strip(), "output": None, "variables": {}}
            continue
        m2 = re.match(r"Output:\s*(.*)", line)
        if m2 and current:
            current["output"] = m2.group(1).strip()
            continue
        m3 = re.match(r"Vars:\s*\{(.*)\}", line)
        if m3 and current:
            for pair in re.finditer(r'"(\w+)":\s*(\w+)\(([^)]*)\)', m3.group(1)):
                current["variables"][pair.group(1)] = pair.group(3)
    if current:
        steps.append(current)
    return steps


def parse_ir_lines(output: str) -> list[str]:
    return [line for line in output.splitlines() if not line.strip().startswith("===")]


# ---------------------------------------------------------------------------
# CFG Viewer
# ---------------------------------------------------------------------------
class CFGGraphicsView(QGraphicsView):
    """QGraphicsView with scroll-wheel zoom support."""

    def __init__(self, scene, parent=None):
        super().__init__(scene, parent)
        self._zoom_factor = 1.0

    def wheelEvent(self, event):
        if event.angleDelta().y() > 0:
            factor = 1.15
        else:
            factor = 1 / 1.15
        self._zoom_factor *= factor
        self.scale(factor, factor)

    def reset_zoom(self):
        self.resetTransform()
        self._zoom_factor = 1.0

    def fit_view(self):
        if self.scene() and self.scene().items():
            self.fitInView(self.scene().sceneRect(), Qt.AspectRatioMode.KeepAspectRatio)
            self._zoom_factor = 1.0


class CFGViewer(QWidget):
    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._label = QLabel("Compile a program to see the Control Flow Graph")
        self._label.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._label.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 14px;")
        layout.addWidget(self._label)

        # View container with overlay zoom buttons
        view_container = QWidget()
        vc_layout = QVBoxLayout(view_container)
        vc_layout.setContentsMargins(0, 0, 0, 0)

        self._scene = QGraphicsScene(self)
        self._view = CFGGraphicsView(self._scene)
        self._view.setRenderHint(QPainter.RenderHint.Antialiasing)
        self._view.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
        vc_layout.addWidget(self._view)

        # Zoom buttons overlay (bottom-right)
        zoom_bar = QHBoxLayout()
        zoom_bar.setContentsMargins(0, 0, 4, 4)
        zoom_bar.addStretch()

        self._btn_zoom_in = QPushButton("+")
        self._btn_zoom_in.setFixedSize(28, 28)
        self._btn_zoom_in.setToolTip("Zoom In")
        self._btn_zoom_in.clicked.connect(lambda: self._zoom(1.25))
        zoom_bar.addWidget(self._btn_zoom_in)

        self._btn_zoom_out = QPushButton("-")
        self._btn_zoom_out.setFixedSize(28, 28)
        self._btn_zoom_out.setToolTip("Zoom Out")
        self._btn_zoom_out.clicked.connect(lambda: self._zoom(1 / 1.25))
        zoom_bar.addWidget(self._btn_zoom_out)

        self._btn_zoom_fit = QPushButton("Fit")
        self._btn_zoom_fit.setFixedHeight(28)
        self._btn_zoom_fit.setToolTip("Fit to view")
        self._btn_zoom_fit.clicked.connect(self._view.fit_view)
        zoom_bar.addWidget(self._btn_zoom_fit)

        vc_layout.addLayout(zoom_bar)
        layout.addWidget(view_container)

        self._dot_source = ""

    def _zoom(self, factor: float):
        self._view._zoom_factor *= factor
        self._view.scale(factor, factor)

    def set_dot(self, dot_source: str):
        self._dot_source = dot_source
        if not dot_source.strip():
            self._label.setText("No CFG data available")
            self._scene.clear()
            return
        self._render()

    def _render(self):
        try:
            with tempfile.NamedTemporaryFile(suffix=".dot", mode="w", delete=False) as f:
                f.write(self._dot_source)
                dot_path = f.name
            png_path = dot_path + ".png"
            result = subprocess.run(
                ["dot", "-Tpng", "-Gdpi=150", dot_path, "-o", png_path],
                capture_output=True, text=True, timeout=10,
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
            self._view.fit_view()
            self._label.hide()
        except FileNotFoundError:
            self._label.setText("Graphviz not found. Install: sudo pacman -S graphviz")
        except Exception as e:
            self._label.setText(f"Error: {e}")
        finally:
            try:
                os.unlink(dot_path)
                os.unlink(png_path)
            except Exception:
                pass

    def resizeEvent(self, event):
        super().resizeEvent(event)
        if self._scene.items() and self._view._zoom_factor == 1.0:
            self._view.fitInView(self._scene.sceneRect(), Qt.AspectRatioMode.KeepAspectRatio)


# ---------------------------------------------------------------------------
# AST Viewer
# ---------------------------------------------------------------------------
class ASTViewer(QWidget):
    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._tree = QTreeWidget()
        self._tree.setHeaderLabels(["Node", "Value"])
        self._tree.setColumnCount(2)
        self._tree.header().setStretchLastSection(True)
        self._tree.header().setSectionResizeMode(0, QHeaderView.ResizeMode.ResizeToContents)
        layout.addWidget(self._tree)

        self._info = QLabel("Compile a program to see the IR structure")
        self._info.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._info.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 12px; padding: 4px;")
        layout.addWidget(self._info)

    def set_json_data(self, json_text: str):
        self._tree.clear()
        try:
            data = json.loads(json_text)
        except json.JSONDecodeError as e:
            self._info.setText(f"JSON parse error: {e}")
            return

        root = QTreeWidgetItem(["IR Program", ""])
        self._tree.addTopLevelItem(root)

        if data.get("globals"):
            g_node = QTreeWidgetItem(["Globals", ""])
            root.addChild(g_node)
            for g in data["globals"]:
                g_node.addChild(QTreeWidgetItem([str(g), ""]))

        if "instructions" in data:
            i_node = QTreeWidgetItem(["Instructions", f"{len(data['instructions'])} total"])
            root.addChild(i_node)
            func_node = None
            for i, instr in enumerate(data["instructions"]):
                op = instr.get("op", "?")
                arg1 = self._vs(instr.get("arg1"))
                arg2 = self._vs(instr.get("arg2"))
                result = self._vs(instr.get("result"))
                if op == "FuncBegin":
                    func_node = QTreeWidgetItem([f"function {arg1}", ""])
                    i_node.addChild(func_node)
                    continue
                elif op == "FuncEnd":
                    func_node = None
                    continue
                parts = []
                if arg1 and arg1 != "_":
                    parts.append(f"arg1={arg1}")
                if arg2 and arg2 != "_":
                    parts.append(f"arg2={arg2}")
                if result and result != "_":
                    parts.append(f"result={result}")
                node = QTreeWidgetItem([f"[{i}] {op}", ", ".join(parts)])
                (func_node or i_node).addChild(node)

        root.setExpanded(True)
        for i in range(root.childCount()):
            root.child(i).setExpanded(True)
        self._info.setText(f"IR Program: {len(data.get('instructions', []))} instructions")

    @staticmethod
    def _vs(val) -> str:
        if val is None:
            return "_"
        if isinstance(val, dict):
            for k, v in val.items():
                return f"{k}({v})"
        return str(val)


# ---------------------------------------------------------------------------
# Trace Viewer
# ---------------------------------------------------------------------------
class TraceViewer(QWidget):
    step_changed = Signal(int)

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        # Controls - compact single-row toolbar
        ctrl = QHBoxLayout()
        ctrl.setContentsMargins(4, 2, 4, 2)
        ctrl.setSpacing(4)

        self._btn_first = QPushButton("⏮")
        self._btn_first.setToolTip("First step")
        self._btn_prev = QPushButton("◀")
        self._btn_prev.setToolTip("Previous step")
        self._btn_next = QPushButton("▶")
        self._btn_next.setToolTip("Next step")
        self._btn_last = QPushButton("⏭")
        self._btn_last.setToolTip("Last step")

        self._step_label = QLabel("0 / 0")
        self._step_label.setStyleSheet(
            f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 12px; padding: 0 6px;"
        )

        for btn in (self._btn_first, self._btn_prev, self._btn_next, self._btn_last):
            btn.setFixedSize(32, 28)
            ctrl.addWidget(btn)
        ctrl.addWidget(self._step_label)
        ctrl.addStretch()
        layout.addLayout(ctrl)

        # Splitter: table + variables
        splitter = QSplitter(Qt.Orientation.Horizontal)

        self._table = QTableWidget()
        self._table.setColumnCount(4)
        self._table.setHorizontalHeaderLabels(["PC", "Instruction", "Output", "Variables"])
        self._table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._table.verticalHeader().setVisible(False)
        self._table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        splitter.addWidget(self._table)

        self._var_panel = QTextEdit()
        self._var_panel.setReadOnly(True)
        self._var_panel.setFont(QFont("Cascadia Code, monospace", 11))
        splitter.addWidget(self._var_panel)
        splitter.setSizes([600, 300])

        layout.addWidget(splitter)

        self._steps: list[dict] = []
        self._current = 0

        self._btn_first.clicked.connect(lambda: self._goto(0))
        self._btn_prev.clicked.connect(lambda: self._goto(max(0, self._current - 1)))
        self._btn_next.clicked.connect(lambda: self._goto(min(len(self._steps) - 1, self._current + 1)))
        self._btn_last.clicked.connect(lambda: self._goto(len(self._steps) - 1))
        self._table.currentCellChanged.connect(self._on_cell_changed)

    def set_steps(self, steps: list[dict]):
        self._steps = steps
        self._current = 0
        self._table.setRowCount(len(steps))
        for i, s in enumerate(steps):
            self._table.setItem(i, 0, QTableWidgetItem(str(s["pc"])))
            self._table.setItem(i, 1, QTableWidgetItem(s["instruction"]))
            self._table.setItem(i, 2, QTableWidgetItem(s.get("output") or ""))
            var_str = ", ".join(f"{k}={v}" for k, v in s.get("variables", {}).items())
            self._table.setItem(i, 3, QTableWidgetItem(var_str))
        if steps:
            self._goto(0)
        self._update_label()

    def _goto(self, idx: int):
        if not self._steps:
            return
        idx = max(0, min(idx, len(self._steps) - 1))
        self._current = idx
        self._table.selectRow(idx)
        self._update_var_panel(idx)
        self._update_label()
        self.step_changed.emit(idx)

    def _on_cell_changed(self, row, _col):
        if 0 <= row < len(self._steps):
            self._current = row
            self._update_var_panel(row)
            self._update_label()
            self.step_changed.emit(row)

    def _update_var_panel(self, idx: int):
        if idx >= len(self._steps):
            return
        step = self._steps[idx]
        vars_ = step.get("variables", {})
        if not vars_:
            self._var_panel.setPlainText("(no variables)")
            return
        lines = [f"{k} = {v}" for k, v in vars_.items()]
        self._var_panel.setPlainText("\n".join(lines))

    def _update_label(self):
        self._step_label.setText(f"{self._current + 1} / {len(self._steps)}")


# ---------------------------------------------------------------------------
# IDE + Visualizer Page
# ---------------------------------------------------------------------------
class IDEPage(QWidget):
    """Unified IDE + Compiler Visualizer page."""

    def __init__(self, parent=None):
        super().__init__(parent)

        self._current_file: str | None = None
        self._process: QProcess | None = None
        self._ir_lines: list[str] = []

        # LSP
        self._lsp = LSPClient(PROJECT_ROOT, self)
        self._lsp.diagnostics_received.connect(self._on_lsp_diagnostics)

        # Debounce timer
        self._check_timer = QTimer(self)
        self._check_timer.setSingleShot(True)
        self._check_timer.setInterval(300)
        self._check_timer.timeout.connect(self._lsp_check)

        self._build_ui()
        self._start_lsp()
        self._editor.textChanged.connect(self._on_text_changed)

        # Load default example
        self._load_examples()
        if self._examples:
            self._load_example(0)

    def _build_ui(self):
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)

        # Toolbar
        toolbar = QFrame()
        toolbar.setFixedHeight(48)
        toolbar.setStyleSheet(f"background: {MD3.SURFACE_CONTAINER}; border-bottom: 1px solid {MD3.OUTLINE_VARIANT};")
        tb_layout = QHBoxLayout(toolbar)
        tb_layout.setContentsMargins(12, 4, 12, 4)
        tb_layout.setSpacing(8)

        # Example selector
        lbl = QLabel("Example:")
        lbl.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 12px;")
        tb_layout.addWidget(lbl)
        self._example_combo = QComboBox()
        self._example_combo.setMinimumWidth(180)
        self._example_combo.currentIndexChanged.connect(self._load_example)
        tb_layout.addWidget(self._example_combo)

        tb_layout.addSpacing(8)

        # File buttons
        btn_open = QPushButton("Open")
        btn_open.setFixedHeight(32)
        btn_open.clicked.connect(self._open_file)
        tb_layout.addWidget(btn_open)

        self._btn_save = QPushButton("Save")
        self._btn_save.setFixedHeight(32)
        self._btn_save.clicked.connect(self._save_file)
        tb_layout.addWidget(self._btn_save)

        tb_layout.addSpacing(16)

        # Run / Check
        btn_run = QPushButton("  Run  ")
        btn_run.setFixedHeight(34)
        btn_run.setProperty("primary", True)
        btn_run.clicked.connect(self._run_program)
        tb_layout.addWidget(btn_run)

        self._btn_stop = QPushButton("Stop")
        self._btn_stop.setFixedHeight(34)
        self._btn_stop.setObjectName("ErrorButton")
        self._btn_stop.setEnabled(False)
        self._btn_stop.clicked.connect(self._stop_program)
        tb_layout.addWidget(self._btn_stop)

        btn_check = QPushButton("Check")
        btn_check.setFixedHeight(32)
        btn_check.setObjectName("TonalButton")
        btn_check.clicked.connect(self._check_errors)
        tb_layout.addWidget(btn_check)

        tb_layout.addSpacing(16)

        # Analyze All
        btn_all = QPushButton("Analyze All")
        btn_all.setFixedHeight(34)
        btn_all.clicked.connect(self._analyze_all)
        tb_layout.addWidget(btn_all)

        # Individual analysis buttons
        for label, cmd in [("Tokens", "tokens"), ("IR", "ir"), ("Quads", "quads"), ("CFG", "cfg"), ("Trace", "trace")]:
            btn = QPushButton(label)
            btn.setFixedHeight(32)
            btn.clicked.connect(lambda checked, c=cmd: self._run_analysis(c))
            tb_layout.addWidget(btn)

        tb_layout.addStretch()
        layout.addWidget(toolbar)

        # Main splitter: editor (left) + visualization (right)
        main_splitter = QSplitter(Qt.Orientation.Horizontal)

        # Editor
        editor_container = QWidget()
        ed_layout = QVBoxLayout(editor_container)
        ed_layout.setContentsMargins(0, 0, 0, 0)
        ed_layout.setSpacing(0)

        # File tab
        file_bar = QFrame()
        file_bar.setFixedHeight(32)
        file_bar.setStyleSheet(f"background: {MD3.SURFACE_CONTAINER_HIGH}; border-bottom: 1px solid {MD3.OUTLINE_VARIANT};")
        fb_layout = QHBoxLayout(file_bar)
        fb_layout.setContentsMargins(12, 0, 12, 0)
        self._file_label = QLabel("untitled.mini")
        self._file_label.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 11px; font-weight: 600;")
        fb_layout.addWidget(self._file_label)
        fb_layout.addStretch()
        self._mod_label = QLabel("")
        self._mod_label.setStyleSheet(f"color: {MD3.PRIMARY}; font-size: 11px;")
        fb_layout.addWidget(self._mod_label)
        ed_layout.addWidget(file_bar)

        self._editor = CodeEditor()
        self._highlighter = MiniCHighlighter(self._editor.document())
        self._editor.document().modificationChanged.connect(
            lambda m: self._mod_label.setText("*" if m else "")
        )
        ed_layout.addWidget(self._editor)

        main_splitter.addWidget(editor_container)

        # Visualization tabs
        viz_container = QWidget()
        viz_layout = QVBoxLayout(viz_container)
        viz_layout.setContentsMargins(0, 0, 0, 0)
        viz_layout.setSpacing(0)

        self._viz_tabs = QTabWidget()
        self._viz_tabs.setTabPosition(QTabWidget.TabPosition.North)

        # Token tab
        self._token_table = QTableWidget()
        self._token_table.setColumnCount(3)
        self._token_table.setHorizontalHeaderLabels(["Line", "Col", "Token"])
        self._token_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._token_table.verticalHeader().setVisible(False)
        self._token_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self._viz_tabs.addTab(self._token_table, "Tokens")

        # AST/IR Structure tab
        self._ast_viewer = ASTViewer()
        self._viz_tabs.addTab(self._ast_viewer, "AST")

        # IR tab
        self._ir_text = QPlainTextEdit()
        self._ir_text.setReadOnly(True)
        self._ir_text.setFont(QFont("Cascadia Code, monospace", 11))
        self._ir_highlighter = IRHighlighter(self._ir_text.document())
        self._viz_tabs.addTab(self._ir_text, "IR")

        # Quads tab
        self._quad_table = QTableWidget()
        self._quad_table.setColumnCount(5)
        self._quad_table.setHorizontalHeaderLabels(["Idx", "Op", "Arg1", "Arg2", "Result"])
        self._quad_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._quad_table.verticalHeader().setVisible(False)
        self._quad_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self._viz_tabs.addTab(self._quad_table, "Quads")

        # CFG tab
        self._cfg_viewer = CFGViewer()
        self._viz_tabs.addTab(self._cfg_viewer, "CFG")

        # Trace tab
        self._trace_viewer = TraceViewer()
        self._trace_viewer.step_changed.connect(self._on_trace_step)
        self._viz_tabs.addTab(self._trace_viewer, "Trace")

        viz_layout.addWidget(self._viz_tabs)
        main_splitter.addWidget(viz_container)
        main_splitter.setSizes([500, 600])

        # Bottom splitter: main + bottom panels
        v_splitter = QSplitter(Qt.Orientation.Vertical)
        v_splitter.addWidget(main_splitter)

        # Bottom panel (output + problems)
        self._bottom_tabs = QTabWidget()
        self._output_panel = OutputPanel()
        self._problem_panel = ProblemPanel()
        self._bottom_tabs.addTab(self._output_panel, "Output")
        self._bottom_tabs.addTab(self._problem_panel, "Problems")
        v_splitter.addWidget(self._bottom_tabs)
        v_splitter.setSizes([550, 180])

        layout.addWidget(v_splitter)

    # -- Examples ------------------------------------------------------------
    def _load_examples(self):
        self._examples = []
        if EXAMPLES_DIR.is_dir():
            for f in sorted(EXAMPLES_DIR.glob("*.mini")):
                self._examples.append(f)
                self._example_combo.addItem(f.stem)

    def _load_example(self, idx: int):
        if 0 <= idx < len(self._examples):
            path = self._examples[idx]
            try:
                content = path.read_text(encoding="utf-8")
                if self._lsp.initialized:
                    self._lsp.did_close()
                self._editor.setPlainText(content)
                self._current_file = str(path)
                self._editor.document().setModified(False)
                self._file_label.setText(path.name)
                if self._lsp.initialized:
                    self._lsp.set_uri(f"file://{path}")
                    self._lsp.did_open(content)
            except OSError:
                pass

    # -- File operations -----------------------------------------------------
    def _open_file(self):
        path, _ = QFileDialog.getOpenFileName(
            self, "Open Mini-C File", str(EXAMPLES_DIR), "Mini-C (*.mini);;All (*)"
        )
        if path:
            self._load_file(path)

    def _load_file(self, path: str):
        try:
            content = Path(path).read_text(encoding="utf-8")
            if self._lsp.initialized:
                self._lsp.did_close()
            self._editor.setPlainText(content)
            self._current_file = path
            self._editor.document().setModified(False)
            self._file_label.setText(Path(path).name)
            if self._lsp.initialized:
                self._lsp.set_uri(f"file://{path}")
                self._lsp.did_open(content)
        except OSError as e:
            QMessageBox.critical(self, "Error", f"Could not open: {e}")

    def _save_file(self):
        if self._current_file:
            self._write_file(self._current_file)
        else:
            path, _ = QFileDialog.getSaveFileName(
                self, "Save Mini-C File", "", "Mini-C (*.mini);;All (*)"
            )
            if path:
                self._write_file(path)

    def _write_file(self, path: str):
        try:
            Path(path).write_text(self._editor.toPlainText(), encoding="utf-8")
            self._current_file = path
            self._editor.document().setModified(False)
            self._file_label.setText(Path(path).name)
            if self._lsp.initialized:
                self._lsp.set_uri(f"file://{path}")
                self._lsp.did_save(self._editor.toPlainText())
        except OSError as e:
            QMessageBox.critical(self, "Error", f"Could not save: {e}")

    # -- LSP -----------------------------------------------------------------
    def _start_lsp(self):
        self._lsp.start()

    def _on_text_changed(self):
        self._check_timer.stop()
        self._check_timer.start()

    def _lsp_check(self):
        if self._lsp.initialized:
            self._lsp.did_change(self._editor.toPlainText())

    def _on_lsp_diagnostics(self, uri: str, diagnostics: list):
        errors = []
        for diag in diagnostics:
            msg = diag.get("message", "")
            line = diag.get("range", {}).get("start", {}).get("line", 0) + 1
            col = diag.get("range", {}).get("start", {}).get("character", 0) + 1
            severity = diag.get("severity", 1)
            sev = "Error" if severity == 1 else "Warning"
            errors.append(f"Line {line}:{col} [{sev}] {msg}")
        if errors:
            self._problem_panel.set_errors(errors)
        else:
            self._problem_panel.clear_errors()

    def _check_errors(self):
        if self._lsp.initialized:
            self._lsp.did_change(self._editor.toPlainText())
        else:
            self._run_compiler_check()

    def _run_compiler_check(self):
        compiler = find_compiler()
        if not compiler:
            self._problem_panel.set_errors(["minic binary not found"])
            return
        content = self._editor.toPlainText()
        with tempfile.NamedTemporaryFile(suffix=".mini", mode="w", delete=False, encoding="utf-8") as f:
            f.write(content)
            tmp = f.name
        try:
            result = subprocess.run([compiler, "run", tmp], capture_output=True, text=True, timeout=10)
            if result.returncode != 0:
                err = result.stderr.strip() or result.stdout.strip()
                errors = [l for l in err.split("\n") if l.strip()]
                self._problem_panel.set_errors(errors or ["Unknown error"])
            else:
                self._problem_panel.clear_errors()
        finally:
            try:
                os.unlink(tmp)
            except OSError:
                pass

    # -- Run -----------------------------------------------------------------
    def _get_temp_path(self) -> str:
        if self._current_file:
            Path(self._current_file).write_text(self._editor.toPlainText(), encoding="utf-8")
            return self._current_file
        with tempfile.NamedTemporaryFile(suffix=".mini", mode="w", delete=False, encoding="utf-8") as f:
            f.write(self._editor.toPlainText())
            return f.name

    def _run_program(self):
        compiler = find_compiler()
        if not compiler:
            self._problem_panel.set_errors(["minic binary not found. Run: cargo build"])
            return

        path = self._get_temp_path()
        self._output_panel.clear()
        self._problem_panel.clear_errors()
        self._bottom_tabs.setCurrentIndex(0)

        self._process = QProcess(self)
        self._process.setProcessChannelMode(QProcess.ProcessChannelMode.SeparateChannels)
        self._process.finished.connect(self._on_run_finished)
        self._process.readyReadStandardOutput.connect(
            lambda: self._output_panel.append_output(
                self._process.readAllStandardOutput().data().decode("utf-8", errors="replace")
            )
        )
        self._process.readyReadStandardError.connect(
            lambda: self._output_panel.append_output(
                self._process.readAllStandardError().data().decode("utf-8", errors="replace")
            )
        )
        self._btn_stop.setEnabled(True)
        self._process.start(compiler, ["run", path])

    def _stop_program(self):
        if self._process and self._process.state() != QProcess.ProcessState.NotRunning:
            self._process.kill()
            self._output_panel.append_output("\n[Process killed]")

    def _on_run_finished(self, exit_code, _):
        self._btn_stop.setEnabled(False)
        if self._process:
            remaining = self._process.readAllStandardOutput().data().decode("utf-8", errors="replace")
            if remaining:
                self._output_panel.append_output(remaining)
            err = self._process.readAllStandardError().data().decode("utf-8", errors="replace")
            if err:
                self._output_panel.append_output(err)
        if exit_code != 0:
            output_text = self._output_panel._text.toPlainText()
            errors = [l for l in output_text.split("\n") if l.strip().startswith(("Error:", "Lexical", "Parse", "Semantic", "Runtime"))]
            if errors:
                self._problem_panel.set_errors(errors)

    # -- Visualization -------------------------------------------------------
    def _write_temp(self) -> str | None:
        content = self._editor.toPlainText()
        if not content.strip():
            return None
        with tempfile.NamedTemporaryFile(suffix=".mini", mode="w", delete=False, encoding="utf-8") as f:
            f.write(content)
            return f.name

    def _run_analysis(self, command: str):
        path = self._write_temp()
        if not path:
            return
        stdout, stderr, rc = run_minic(command, path)
        try:
            os.unlink(path)
        except OSError:
            pass

        if rc != 0 and stderr:
            self._problem_panel.set_errors(stderr.strip().split("\n"))
            return

        if command == "tokens":
            tokens = parse_tokens(stdout)
            self._token_table.setRowCount(len(tokens))
            for i, t in enumerate(tokens):
                self._token_table.setItem(i, 0, QTableWidgetItem(str(t["line"])))
                self._token_table.setItem(i, 1, QTableWidgetItem(str(t["col"])))
                item = QTableWidgetItem(t["value"])
                if any(kw in t["value"] for kw in ("int", "float", "void", "if", "else", "while", "for", "return")):
                    item.setForeground(QColor(MD3.SYN_KEYWORD))
                self._token_table.setItem(i, 2, item)
            self._viz_tabs.setCurrentWidget(self._token_table)

        elif command == "ir":
            self._ir_lines = parse_ir_lines(stdout)
            self._ir_text.setPlainText("\n".join(self._ir_lines))
            self._viz_tabs.setCurrentWidget(self._ir_text)

        elif command == "quads":
            quads = parse_quadruples(stdout)
            self._quad_table.setRowCount(len(quads))
            for i, q in enumerate(quads):
                self._quad_table.setItem(i, 0, QTableWidgetItem(str(q["idx"])))
                op_item = QTableWidgetItem(q["op"])
                op_item.setForeground(QColor(MD3.SYN_KEYWORD))
                op_item.setFont(QFont("Cascadia Code", 11, QFont.Weight.Bold))
                self._quad_table.setItem(i, 1, op_item)
                self._quad_table.setItem(i, 2, QTableWidgetItem(q["arg1"]))
                self._quad_table.setItem(i, 3, QTableWidgetItem(q["arg2"]))
                self._quad_table.setItem(i, 4, QTableWidgetItem(q["result"]))
            self._viz_tabs.setCurrentWidget(self._quad_table)

        elif command == "cfg":
            self._cfg_viewer.set_dot(stdout.strip())
            self._viz_tabs.setCurrentWidget(self._cfg_viewer)

        elif command == "trace":
            steps = parse_trace(stdout)
            self._trace_viewer.set_steps(steps)
            self._viz_tabs.setCurrentWidget(self._trace_viewer)

        elif command == "json":
            self._ast_viewer.set_json_data(stdout)
            self._viz_tabs.setCurrentWidget(self._ast_viewer)

    def _analyze_all(self):
        path = self._write_temp()
        if not path:
            return

        for cmd in ("tokens", "ir", "quads", "json", "cfg", "trace"):
            stdout, stderr, rc = run_minic(cmd, path)
            if rc != 0 and stderr:
                self._problem_panel.set_errors(stderr.strip().split("\n"))
                continue

            if cmd == "tokens":
                tokens = parse_tokens(stdout)
                self._token_table.setRowCount(len(tokens))
                for i, t in enumerate(tokens):
                    self._token_table.setItem(i, 0, QTableWidgetItem(str(t["line"])))
                    self._token_table.setItem(i, 1, QTableWidgetItem(str(t["col"])))
                    self._token_table.setItem(i, 2, QTableWidgetItem(t["value"]))

            elif cmd == "ir":
                self._ir_lines = parse_ir_lines(stdout)
                self._ir_text.setPlainText("\n".join(self._ir_lines))

            elif cmd == "quads":
                quads = parse_quadruples(stdout)
                self._quad_table.setRowCount(len(quads))
                for i, q in enumerate(quads):
                    self._quad_table.setItem(i, 0, QTableWidgetItem(str(q["idx"])))
                    op_item = QTableWidgetItem(q["op"])
                    op_item.setForeground(QColor(MD3.SYN_KEYWORD))
                    self._quad_table.setItem(i, 1, op_item)
                    self._quad_table.setItem(i, 2, QTableWidgetItem(q["arg1"]))
                    self._quad_table.setItem(i, 3, QTableWidgetItem(q["arg2"]))
                    self._quad_table.setItem(i, 4, QTableWidgetItem(q["result"]))

            elif cmd == "json":
                self._ast_viewer.set_json_data(stdout)

            elif cmd == "cfg":
                self._cfg_viewer.set_dot(stdout.strip())

            elif cmd == "trace":
                self._trace_viewer.set_steps(parse_trace(stdout))

        try:
            os.unlink(path)
        except OSError:
            pass

    def _on_trace_step(self, idx: int):
        """Highlight corresponding IR line when trace step changes."""
        if not self._ir_lines:
            return
        steps = self._trace_viewer._steps
        if idx >= len(steps):
            return
        pc = steps[idx]["pc"]
        # Find the IR line matching this PC
        for i, line in enumerate(self._ir_lines):
            if line.strip().startswith(f"{pc}:"):
                self._ir_highlighter.set_current_line(i)
                block = self._ir_text.document().findBlockByLineNumber(i)
                if block.isValid():
                    cursor = self._ir_text.textCursor()
                    cursor.setPosition(block.position())
                    self._ir_text.setTextCursor(cursor)
                    self._ir_text.centerCursor()
                break

    # -- Cleanup -------------------------------------------------------------
    def shutdown_lsp(self):
        self._lsp.stop()
