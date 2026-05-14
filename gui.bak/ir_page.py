"""
4.2 IR Converter page — Quadruple to LLVM IR conversion.
Refactored from ir_converter_gui.py with MD3 styling.
"""

import re
from dataclasses import dataclass
from typing import Optional

from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QTabWidget, QPushButton,
    QLabel, QTableWidget, QTableWidgetItem, QHeaderView, QPlainTextEdit,
    QTextEdit, QComboBox, QSplitter, QFileDialog,
)
from PySide6.QtCore import Qt
from PySide6.QtGui import QFont, QColor

from .theme import MD3


# ---------------------------------------------------------------------------
# Quadruple Parser
# ---------------------------------------------------------------------------
@dataclass
class Quadruple:
    index: int
    op: str
    arg1: str
    arg2: str
    result: str


def parse_quadruple(line: str) -> Optional[Quadruple]:
    line = line.strip()
    if not line:
        return None
    m = re.match(r'(\d+)\s*:\s*\(([^,]+),\s*([^,]+),\s*([^,]+),\s*([^)]+)\)', line)
    if not m:
        return None
    return Quadruple(
        index=int(m.group(1)), op=m.group(2).strip(),
        arg1=m.group(3).strip(), arg2=m.group(4).strip(), result=m.group(5).strip(),
    )


def parse_all(text: str) -> list[Quadruple]:
    return [q for line in text.split('\n') if (q := parse_quadruple(line))]


def is_placeholder(s: str) -> bool:
    return s == '_'


def is_temp(s: str) -> bool:
    return len(s) >= 2 and s[0] == 't' and s[1:].isdigit()


def is_number(s: str) -> bool:
    if not s:
        return False
    s2 = s.lstrip('-')
    return bool(s2) and s2.isdigit()


# ---------------------------------------------------------------------------
# LLVM IR Generator
# ---------------------------------------------------------------------------
def convert_to_llvm_ir(quads: list[Quadruple]) -> tuple[str, list[dict]]:
    steps = []
    output = []

    # Collect regular variables
    regular_vars = set()
    for q in quads:
        for val in [q.arg1, q.arg2, q.result]:
            if not is_placeholder(val) and not is_temp(val) and not is_number(val):
                regular_vars.add(val)

    steps.append({
        'title': 'Identify Variables',
        'detail': f'Regular (alloca): {sorted(regular_vars)}\n'
                  f'Temporary (SSA): {[q.result for q in quads if is_temp(q.result)]}'
    })

    # Basic block boundaries
    jump_targets = set()
    jump_indices = set()
    for q in quads:
        if q.op.startswith('J'):
            jump_indices.add(q.index)
            try:
                jump_targets.add(int(q.result))
            except ValueError:
                pass

    block_starts = {0} | jump_targets
    for j in jump_indices:
        block_starts.add(j + 1)

    steps.append({
        'title': 'Basic Block Boundaries',
        'detail': f'Jump instructions: {sorted(jump_indices)}\n'
                  f'Jump targets: {sorted(jump_targets)}\n'
                  f'Block starts: {sorted(block_starts)}'
    })

    # Generate IR
    output.append("define i32 @main() {")
    output.append("entry:")
    for var in sorted(regular_vars):
        output.append(f"  %{var} = alloca i32")

    steps.append({
        'title': 'alloca Instructions',
        'detail': '\n'.join(f"  %{var} = alloca i32" for var in sorted(regular_vars))
    })

    load_counter = [1]
    cmp_counter = [1]

    def emit_load(arg):
        if is_number(arg):
            return arg
        elif is_temp(arg):
            return f"%{arg}"
        else:
            reg = f"%v{load_counter[0]}"
            load_counter[0] += 1
            output.append(f"  {reg} = load i32, ptr %{arg}")
            return reg

    for q in quads:
        if q.index != 0 and q.index in block_starts:
            output.append(f"L{q.index}:")

        if q.op == '=':
            src = q.arg1
            dst = q.result
            if is_number(src):
                src_repr = f"i32 {src}"
            elif is_temp(src):
                src_repr = f"i32 %{src}"
            else:
                reg = f"%v{load_counter[0]}"
                load_counter[0] += 1
                output.append(f"  {reg} = load i32, ptr %{src}")
                src_repr = f"i32 {reg}"

            if is_temp(dst):
                if is_number(src):
                    output.append(f"  %{dst} = add i32 {src}, 0")
                elif is_temp(src):
                    output.append(f"  %{dst} = add i32 %{src}, 0")
                else:
                    loaded = f"%v{load_counter[0] - 1}"
                    output.append(f"  %{dst} = add i32 {loaded}, 0")
            else:
                output.append(f"  store {src_repr}, ptr %{dst}")

            steps.append({
                'title': f'Quad {q.index}: (=, {q.arg1}, _, {q.result})',
                'detail': f'Assignment: {"store" if not is_temp(dst) else "add X, 0 (move)"}'
            })

        elif q.op in ('+', '-', '*', '/'):
            llvm_op = {'+': 'add', '-': 'sub', '*': 'mul', '/': 'sdiv'}[q.op]
            left = emit_load(q.arg1)
            right = emit_load(q.arg2)
            if is_temp(q.result):
                output.append(f"  %{q.result} = {llvm_op} i32 {left}, {right}")
            else:
                reg = f"%v{load_counter[0]}"
                load_counter[0] += 1
                output.append(f"  {reg} = {llvm_op} i32 {left}, {right}")
                output.append(f"  store i32 {reg}, ptr %{q.result}")
            steps.append({
                'title': f'Quad {q.index}: ({q.op}, {q.arg1}, {q.arg2}, {q.result})',
                'detail': f'Arithmetic: {llvm_op}\n  Left: {left}\n  Right: {right}'
            })

        elif q.op.startswith('J') and q.op != 'J':
            icmp_map = {'J>': 'sgt', 'J<': 'slt', 'J>=': 'sge', 'J<=': 'sle', 'J==': 'eq', 'J!=': 'ne'}
            pred = icmp_map.get(q.op, 'eq')
            left = emit_load(q.arg1)
            right = emit_load(q.arg2)
            cmp_reg = f"%cmp{cmp_counter[0]}"
            cmp_counter[0] += 1
            output.append(f"  {cmp_reg} = icmp {pred} i32 {left}, {right}")
            target = int(q.result)
            fallthrough = q.index + 1
            output.append(f"  br i1 {cmp_reg}, label %L{target}, label %L{fallthrough}")
            steps.append({
                'title': f'Quad {q.index}: ({q.op}, {q.arg1}, {q.arg2}, {q.result})',
                'detail': f'Conditional: icmp {pred}\n  True: L{target}\n  False: L{fallthrough}'
            })

        elif q.op == 'J':
            target = int(q.result)
            output.append(f"  br label %L{target}")
            steps.append({
                'title': f'Quad {q.index}: (J, _, _, {q.result})',
                'detail': f'Unconditional jump: br label %L{target}'
            })

        elif q.op == 'return':
            val = emit_load(q.arg1)
            output.append(f"  ret i32 {val}")
            steps.append({
                'title': f'Quad {q.index}: (return, {q.arg1}, _, _)',
                'detail': f'Return: ret i32 {val}'
            })

        else:
            output.append(f"  ; unsupported: {q.op}")

        is_terminator = q.op.startswith('J') or q.op == 'return'
        if not is_terminator:
            next_idx = q.index + 1
            if next_idx in block_starts and any(q2.index == next_idx for q2 in quads):
                output.append(f"  br label %L{next_idx}")

    output.append("}")
    return '\n'.join(output), steps


# ---------------------------------------------------------------------------
# Examples
# ---------------------------------------------------------------------------
EXAMPLES = {
    "Basic Arithmetic": """0: (=, 10, _, a)
1: (=, 20, _, b)
2: (+, a, b, t1)
3: (=, t1, _, c)
4: (return, c, _, _)""",

    "Conditional (max)": """0: (=, 10, _, a)
1: (=, 20, _, b)
2: (J>, a, b, 4)
3: (J, _, _, 6)
4: (=, a, _, max)
5: (J, _, _, 7)
6: (=, b, _, max)
7: (return, max, _, _)""",

    "Multi-branch": """0: (=, 5, _, x)
1: (=, 10, _, y)
2: (=, 0, _, result)
3: (J<, x, y, 5)
4: (J, _, _, 8)
5: (+, x, y, t1)
6: (=, t1, _, result)
7: (J, _, _, 11)
8: (-, x, y, t2)
9: (=, t2, _, result)
10: (J, _, _, 11)
11: (return, result, _, _)""",

    "Loop Sum (1..5)": """0: (=, 1, _, i)
1: (=, 0, _, sum)
2: (J<=, i, 5, 4)
3: (J, _, _, 8)
4: (+, sum, i, t1)
5: (=, t1, _, sum)
6: (+, i, 1, t2)
7: (=, t2, _, i)
8: (J, _, _, 2)
9: (return, sum, _, _)""",
}


# ---------------------------------------------------------------------------
# IR Converter Page
# ---------------------------------------------------------------------------
class IRConverterPage(QWidget):
    def __init__(self, parent=None):
        super().__init__(parent)
        self._build_ui()

    def _build_ui(self):
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        tabs = QTabWidget()

        # Tab 1: Converter
        tab1 = QWidget()
        self._build_converter_tab(tab1)
        tabs.addTab(tab1, "Converter")

        # Tab 2: Documentation
        tab2 = QWidget()
        self._build_docs_tab(tab2)
        tabs.addTab(tab2, "Documentation")

        layout.addWidget(tabs)

    def _build_converter_tab(self, parent):
        layout = QVBoxLayout(parent)

        # Top toolbar
        toolbar = QHBoxLayout()
        lbl = QLabel("Example:")
        lbl.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 12px;")
        toolbar.addWidget(lbl)
        self._example_combo = QComboBox()
        self._example_combo.addItems(EXAMPLES.keys())
        toolbar.addWidget(self._example_combo)
        btn_load = QPushButton("Load")
        btn_load.clicked.connect(self._load_example)
        toolbar.addWidget(btn_load)
        btn_open = QPushButton("Open")
        btn_open.clicked.connect(self._open_file)
        toolbar.addWidget(btn_open)
        toolbar.addStretch()
        layout.addLayout(toolbar)

        # Main splitter
        splitter = QSplitter(Qt.Orientation.Horizontal)

        # Left: input
        input_widget = QWidget()
        il = QVBoxLayout(input_widget)
        il.setContentsMargins(0, 0, 0, 0)
        lbl_input = QLabel("Quadruples (format: N: (op, arg1, arg2, result))")
        lbl_input.setStyleSheet(f"color: {MD3.PRIMARY}; font-size: 12px; font-weight: 700; padding: 4px;")
        il.addWidget(lbl_input)

        self._quad_input = QPlainTextEdit()
        self._quad_input.setPlaceholderText("Enter quadruples here...\n\nExample:\n0: (=, 10, _, a)\n1: (=, 20, _, b)\n2: (+, a, b, t1)\n3: (return, t1, _, _)")
        self._quad_input.setFont(QFont("Cascadia Code, monospace", 12))
        il.addWidget(self._quad_input)

        btn_layout = QHBoxLayout()
        btn_convert = QPushButton("Convert")
        btn_convert.setProperty("primary", True)
        btn_convert.clicked.connect(self._convert)
        btn_layout.addWidget(btn_convert)
        btn_clear = QPushButton("Clear")
        btn_clear.clicked.connect(lambda: self._quad_input.clear())
        btn_layout.addWidget(btn_clear)
        btn_layout.addStretch()
        il.addLayout(btn_layout)

        splitter.addWidget(input_widget)

        # Right: output
        right_splitter = QSplitter(Qt.Orientation.Vertical)

        # LLVM IR output
        ir_widget = QWidget()
        ir_layout = QVBoxLayout(ir_widget)
        ir_layout.setContentsMargins(0, 0, 0, 0)
        lbl_ir = QLabel("LLVM IR Output")
        lbl_ir.setStyleSheet(f"color: {MD3.PRIMARY}; font-size: 12px; font-weight: 700; padding: 4px;")
        ir_layout.addWidget(lbl_ir)
        self._ir_output = QTextEdit()
        self._ir_output.setReadOnly(True)
        self._ir_output.setFont(QFont("Cascadia Code, monospace", 12))
        ir_layout.addWidget(self._ir_output)
        right_splitter.addWidget(ir_widget)

        # Steps
        steps_widget = QWidget()
        steps_layout = QVBoxLayout(steps_widget)
        steps_layout.setContentsMargins(0, 0, 0, 0)
        lbl_steps = QLabel("Conversion Steps")
        lbl_steps.setStyleSheet(f"color: {MD3.PRIMARY}; font-size: 12px; font-weight: 700; padding: 4px;")
        steps_layout.addWidget(lbl_steps)
        self._steps_output = QTextEdit()
        self._steps_output.setReadOnly(True)
        self._steps_output.setFont(QFont("Cascadia Code, monospace", 11))
        steps_layout.addWidget(self._steps_output)
        right_splitter.addWidget(steps_widget)

        splitter.addWidget(right_splitter)
        splitter.setSizes([400, 600])
        layout.addWidget(splitter)

        # Quadruple table
        self._quad_table = QTableWidget()
        self._quad_table.setColumnCount(5)
        self._quad_table.setHorizontalHeaderLabels(["Index", "Op", "Arg1", "Arg2", "Result"])
        self._quad_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._quad_table.verticalHeader().setVisible(False)
        self._quad_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        layout.addWidget(self._quad_table)

    def _build_docs_tab(self, parent):
        layout = QVBoxLayout(parent)
        doc = QTextEdit()
        doc.setReadOnly(True)
        doc.setHtml(f"""
<h2 style="color: {MD3.PRIMARY};">Quadruple → LLVM IR Conversion Rules</h2>

<h3 style="color: {MD3.SYN_STRING};">1. Variables</h3>
<p><b>Regular</b> (a, b, c): <code>%var = alloca i32</code></p>
<p><b>Temporary</b> (t1, t2): SSA values, no alloca</p>
<p><b>Constants</b> (10, 20): Used directly</p>

<h3 style="color: {MD3.SYN_STRING};">2. Assignment: (=, value, _, target)</h3>
<pre style="color: {MD3.SYN_FUNCTION};">
  store i32 10, ptr %a       ; constant
  %v1 = load i32, ptr %a     ; variable → load + store
  store i32 %v1, ptr %b
  store i32 %t1, ptr %c      ; temp → store
</pre>

<h3 style="color: {MD3.SYN_STRING};">3. Arithmetic: (+, a, b, t1)</h3>
<pre style="color: {MD3.SYN_FUNCTION};">
  %v1 = load i32, ptr %a
  %v2 = load i32, ptr %b
  %t1 = add i32 %v1, %v2
  ; ops: add, sub, mul, sdiv
</pre>

<h3 style="color: {MD3.SYN_STRING};">4. Conditional Jump: (J>, a, b, target)</h3>
<pre style="color: {MD3.SYN_FUNCTION};">
  %cmp1 = icmp sgt i32 %v1, %v2
  br i1 %cmp1, label %L{chr(123)}target{chr(125)}, label %L{chr(123)}index+1{chr(125)}
  ; predicates: sgt, slt, sge, sle, eq, ne
</pre>

<h3 style="color: {MD3.SYN_STRING};">5. Unconditional Jump: (J, _, _, target)</h3>
<pre style="color: {MD3.SYN_FUNCTION};">  br label %L{chr(123)}target{chr(125)}</pre>

<h3 style="color: {MD3.SYN_STRING};">6. Return: (return, value, _, _)</h3>
<pre style="color: {MD3.SYN_FUNCTION};">
  %v = load i32, ptr %value
  ret i32 %v
  ret i32 42                  ; constant
</pre>

<h3 style="color: {MD3.SYN_STRING};">7. Key Concepts</h3>
<table>
<tr><td><code>alloca</code></td><td>Stack allocation</td></tr>
<tr><td><code>store</code></td><td>Write to memory</td></tr>
<tr><td><code>load</code></td><td>Read from memory</td></tr>
<tr><td><code>icmp</code></td><td>Integer comparison</td></tr>
<tr><td><code>br</code></td><td>Branch / jump</td></tr>
<tr><td><code>ret</code></td><td>Return</td></tr>
</table>
""")
        layout.addWidget(doc)

    def _load_example(self):
        name = self._example_combo.currentText()
        if name in EXAMPLES:
            self._quad_input.setPlainText(EXAMPLES[name])

    def _open_file(self):
        path, _ = QFileDialog.getOpenFileName(self, "Open Quadruple File", "", "Text (*.txt);;All (*)")
        if path:
            try:
                from pathlib import Path
                self._quad_input.setPlainText(Path(path).read_text(encoding="utf-8"))
            except OSError:
                pass

    def _convert(self):
        text = self._quad_input.toPlainText()
        if not text.strip():
            return
        quads = parse_all(text)
        if not quads:
            self._ir_output.setPlainText("Error: cannot parse quadruples")
            return

        # Update table
        self._quad_table.setRowCount(len(quads))
        for i, q in enumerate(quads):
            self._quad_table.setItem(i, 0, QTableWidgetItem(str(q.index)))
            op_item = QTableWidgetItem(q.op)
            op_item.setForeground(QColor(MD3.SYN_KEYWORD))
            op_item.setFont(QFont("Cascadia Code", 11, QFont.Weight.Bold))
            self._quad_table.setItem(i, 1, op_item)
            self._quad_table.setItem(i, 2, QTableWidgetItem(q.arg1))
            self._quad_table.setItem(i, 3, QTableWidgetItem(q.arg2))
            self._quad_table.setItem(i, 4, QTableWidgetItem(q.result))

        # Convert
        ir_text, steps = convert_to_llvm_ir(quads)
        self._ir_output.setPlainText(ir_text)

        # Display steps
        self._steps_output.clear()
        for step in steps:
            self._steps_output.append(f"{'=' * 60}")
            self._steps_output.append(f"[{step['title']}]")
            self._steps_output.append(step['detail'])
            self._steps_output.append("")
