#!/usr/bin/env python3
"""4.2 IR Converter GUI - Four-tuple to LLVM IR conversion."""

import sys
import re
from pathlib import Path
from dataclasses import dataclass, field
from collections import OrderedDict
from typing import Optional

from PySide6.QtWidgets import (
    QApplication, QMainWindow, QWidget, QVBoxLayout, QHBoxLayout,
    QTabWidget, QTextEdit, QPushButton, QLabel, QTableWidget,
    QTableWidgetItem, QHeaderView, QSplitter, QGroupBox, QPlainTextEdit,
    QFileDialog, QComboBox, QFrame
)
from PySide6.QtCore import Qt
from PySide6.QtGui import QFont, QColor, QPalette


# =============================================================================
# Four-tuple Parser
# =============================================================================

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
        index=int(m.group(1)),
        op=m.group(2).strip(),
        arg1=m.group(3).strip(),
        arg2=m.group(4).strip(),
        result=m.group(5).strip(),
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


# =============================================================================
# LLVM IR Generator
# =============================================================================

def convert_to_llvm_ir(quads: list[Quadruple]) -> tuple[str, list[dict]]:
    """Convert quadruples to LLVM IR. Returns (ir_text, steps)."""
    steps = []
    output = []

    # Step 1: Collect regular variables
    regular_vars = set()
    for q in quads:
        for val in [q.arg1, q.arg2, q.result]:
            if not is_placeholder(val) and not is_temp(val) and not is_number(val):
                regular_vars.add(val)

    steps.append({
        'title': '识别变量类型',
        'detail': f'普通变量 (需要alloca): {sorted(regular_vars)}\n'
                  f'临时变量 (SSA值): {[q.result for q in quads if is_temp(q.result)]}'
    })

    # Step 2: Identify basic block boundaries
    jump_targets = set()
    jump_indices = set()
    for q in quads:
        if q.op.startswith('J'):
            jump_indices.add(q.index)
            try:
                jump_targets.add(int(q.result))
            except ValueError:
                pass

    block_starts = {0}
    block_starts.update(jump_targets)
    for j in jump_indices:
        block_starts.add(j + 1)

    steps.append({
        'title': '划分基本块',
        'detail': f'跳转指令位置: {sorted(jump_indices)}\n'
                  f'跳转目标: {sorted(jump_targets)}\n'
                  f'基本块起始: {sorted(block_starts)}'
    })

    # Step 3: Generate IR
    output.append("define i32 @main() {")
    output.append("entry:")

    for var in sorted(regular_vars):
        output.append(f"  %{var} = alloca i32")

    steps.append({
        'title': '生成alloca指令',
        'detail': '\n'.join(f"  %{var} = alloca i32" for var in sorted(regular_vars))
    })

    load_counter = 1
    cmp_counter = 1

    def emit_load(arg):
        nonlocal load_counter
        if is_number(arg):
            return arg
        elif is_temp(arg):
            return f"%{arg}"
        else:
            reg = f"%v{load_counter}"
            load_counter += 1
            output.append(f"  {reg} = load i32, ptr %{arg}")
            return reg

    for q in quads:
        # Emit block label
        if q.index != 0 and q.index in block_starts:
            output.append(f"L{q.index}:")

        if q.op == '=':
            # Assignment
            src = q.arg1
            dst = q.result

            if is_number(src):
                src_repr = f"i32 {src}"
            elif is_temp(src):
                src_repr = f"i32 %{src}"
            else:
                reg = f"%v{load_counter}"
                load_counter += 1
                output.append(f"  {reg} = load i32, ptr %{src}")
                src_repr = f"i32 {reg}"

            if is_temp(dst):
                if is_number(src):
                    output.append(f"  %{dst} = add i32 {src}, 0")
                elif is_temp(src):
                    output.append(f"  %{dst} = add i32 %{src}, 0")
                else:
                    loaded = f"%v{load_counter - 1}"
                    output.append(f"  %{dst} = add i32 {loaded}, 0")
            else:
                output.append(f"  store {src_repr}, ptr %{dst}")

            steps.append({
                'title': f'四元式 {q.index}: (=, {q.arg1}, _, {q.result})',
                'detail': f'赋值操作: {"store" if not is_temp(dst) else "add X, 0 (move)"}'
            })

        elif q.op in ('+', '-', '*', '/'):
            llvm_op = {'+': 'add', '-': 'sub', '*': 'mul', '/': 'sdiv'}[q.op]
            left = emit_load(q.arg1)
            right = emit_load(q.arg2)

            if is_temp(q.result):
                output.append(f"  %{q.result} = {llvm_op} i32 {left}, {right}")
            else:
                reg = f"%v{load_counter}"
                load_counter += 1
                output.append(f"  {reg} = {llvm_op} i32 {left}, {right}")
                output.append(f"  store i32 {reg}, ptr %{q.result}")

            steps.append({
                'title': f'四元式 {q.index}: ({q.op}, {q.arg1}, {q.arg2}, {q.result})',
                'detail': f'算术运算: {llvm_op}\n  左操作数: {left}\n  右操作数: {right}'
            })

        elif q.op.startswith('J') and q.op != 'J':
            # Conditional jump
            icmp_map = {
                'J>': 'sgt', 'J<': 'slt', 'J>=': 'sge',
                'J<=': 'sle', 'J==': 'eq', 'J!=': 'ne',
            }
            pred = icmp_map.get(q.op, 'eq')
            left = emit_load(q.arg1)
            right = emit_load(q.arg2)

            cmp_reg = f"%cmp{cmp_counter}"
            cmp_counter += 1
            output.append(f"  {cmp_reg} = icmp {pred} i32 {left}, {right}")

            target = int(q.result)
            fallthrough = q.index + 1
            output.append(f"  br i1 {cmp_reg}, label %L{target}, label %L{fallthrough}")

            steps.append({
                'title': f'四元式 {q.index}: ({q.op}, {q.arg1}, {q.arg2}, {q.result})',
                'detail': f'条件跳转: icmp {pred}\n  真分支: L{target}\n  假分支: L{fallthrough}'
            })

        elif q.op == 'J':
            # Unconditional jump
            target = int(q.result)
            output.append(f"  br label %L{target}")

            steps.append({
                'title': f'四元式 {q.index}: (J, _, _, {q.result})',
                'detail': f'无条件跳转: br label %L{target}'
            })

        elif q.op == 'return':
            val = emit_load(q.arg1)
            output.append(f"  ret i32 {val}")

            steps.append({
                'title': f'四元式 {q.index}: (return, {q.arg1}, _, _)',
                'detail': f'返回: ret i32 {val}'
            })

        else:
            output.append(f"  ; unsupported: {q.op}")

        # Fall-through branch
        is_terminator = q.op.startswith('J') or q.op == 'return'
        if not is_terminator:
            next_idx = q.index + 1
            if next_idx in block_starts and any(q2.index == next_idx for q2 in quads):
                output.append(f"  br label %L{next_idx}")

    output.append("}")

    return '\n'.join(output), steps


# =============================================================================
# GUI
# =============================================================================

STYLESHEET = """
QMainWindow { background-color: #1e1e2e; }
QLabel { color: #cdd6f4; }
QLabel#header { color: #89b4fa; font-size: 16px; font-weight: bold; }
QGroupBox {
    color: #cdd6f4;
    border: 1px solid #45475a;
    border-radius: 8px;
    margin-top: 8px;
    padding-top: 16px;
    font-weight: bold;
}
QGroupBox::title { subcontrol-origin: margin; left: 12px; padding: 0 6px; }
QTabWidget::pane { border: 1px solid #45475a; background: #1e1e2e; }
QTabBar::tab {
    background: #313244; color: #bac2de; padding: 8px 16px;
    border: 1px solid #45475a; border-bottom: none; border-top-left-radius: 6px;
    border-top-right-radius: 6px;
}
QTabBar::tab:selected { background: #45475a; color: #cdd6f4; }
QTextEdit, QPlainTextEdit {
    background: #181825; color: #cdd6f4; border: 1px solid #45475a;
    border-radius: 6px; font-family: 'Courier New', monospace; font-size: 13px;
}
QPushButton {
    background: #313244; color: #cdd6f4; border: 1px solid #45475a;
    border-radius: 6px; padding: 6px 16px; font-weight: bold;
}
QPushButton:hover { background: #45475a; border-color: #89b4fa; }
QPushButton:pressed { background: #585b70; }
QTableWidget {
    background: #181825; color: #cdd6f4; border: 1px solid #45475a;
    gridline-color: #313244; font-family: 'Courier New', monospace;
}
QHeaderView::section {
    background: #313244; color: #89b4fa; border: 1px solid #45475a;
    padding: 4px; font-weight: bold;
}
QComboBox {
    background: #313244; color: #cdd6f4; border: 1px solid #45475a;
    border-radius: 4px; padding: 4px 8px;
}
"""


EXAMPLES = {
    "示例1: 基本算术与赋值": """0: (=, 10, _, a)
1: (=, 20, _, b)
2: (+, a, b, t1)
3: (=, t1, _, c)
4: (return, c, _, _)""",

    "示例2: 条件跳转 (求最大值)": """0: (=, 10, _, a)
1: (=, 20, _, b)
2: (J>, a, b, 4)
3: (J, _, _, 6)
4: (=, a, _, max)
5: (J, _, _, 7)
6: (=, b, _, max)
7: (return, max, _, _)""",

    "示例3: 多分支条件": """0: (=, 5, _, x)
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

    "示例4: 循环求和 (1+2+...+5)": """0: (=, 1, _, i)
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


class IRConverterWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("4.2 四元式 → LLVM IR 转换器")
        self.setMinimumSize(1100, 700)
        self.setStyleSheet(STYLESHEET)

        central = QWidget()
        self.setCentralWidget(central)
        layout = QVBoxLayout(central)
        layout.setSpacing(12)
        layout.setContentsMargins(16, 12, 16, 12)

        # Header
        header = QLabel("4.2 四元式到LLVM IR的简化转换器")
        header.setObjectName("header")
        header.setAlignment(Qt.AlignCenter)
        layout.addWidget(header)

        # Tabs
        tabs = QTabWidget()
        layout.addWidget(tabs)

        # Tab 1: Converter
        tab1 = QWidget()
        tabs.addTab(tab1, "四元式转换")
        self._build_converter_tab(tab1)

        # Tab 2: Documentation
        tab2 = QWidget()
        tabs.addTab(tab2, "转换规则说明")
        self._build_docs_tab(tab2)

    def _build_converter_tab(self, parent):
        layout = QVBoxLayout(parent)

        # Example selector
        ex_layout = QHBoxLayout()
        ex_layout.addWidget(QLabel("示例:"))
        self.example_combo = QComboBox()
        self.example_combo.addItems(EXAMPLES.keys())
        ex_layout.addWidget(self.example_combo)
        btn_load = QPushButton("加载示例")
        btn_load.clicked.connect(self._load_example)
        ex_layout.addWidget(btn_load)
        btn_file = QPushButton("打开文件")
        btn_file.clicked.connect(self._open_file)
        ex_layout.addWidget(btn_file)
        ex_layout.addStretch()
        layout.addLayout(ex_layout)

        # Main splitter
        splitter = QSplitter(Qt.Horizontal)

        # Left: input
        input_group = QGroupBox("四元式输入 (格式: N: (op, arg1, arg2, result))")
        il = QVBoxLayout(input_group)
        self.quad_input = QPlainTextEdit()
        self.quad_input.setPlaceholderText("在此输入四元式...\n\n示例:\n0: (=, 10, _, a)\n1: (=, 20, _, b)\n2: (+, a, b, t1)\n3: (return, t1, _, _)")
        il.addWidget(self.quad_input)

        btn_layout = QHBoxLayout()
        btn_convert = QPushButton("转换")
        btn_convert.clicked.connect(self._convert)
        btn_convert.setStyleSheet("QPushButton { background: #89b4fa; color: #1e1e2e; font-size: 14px; padding: 8px 24px; }")
        btn_layout.addWidget(btn_convert)
        btn_clear = QPushButton("清空")
        btn_clear.clicked.connect(lambda: self.quad_input.clear())
        btn_layout.addWidget(btn_clear)
        btn_layout.addStretch()
        il.addLayout(btn_layout)

        splitter.addWidget(input_group)

        # Right: output
        right_splitter = QSplitter(Qt.Vertical)

        # LLVM IR output
        output_group = QGroupBox("LLVM IR 输出")
        ol = QVBoxLayout(output_group)
        self.ir_output = QTextEdit()
        self.ir_output.setReadOnly(True)
        self.ir_output.setFont(QFont("Courier New", 12))
        ol.addWidget(self.ir_output)

        right_splitter.addWidget(output_group)

        # Conversion steps
        steps_group = QGroupBox("转换过程详解")
        sl = QVBoxLayout(steps_group)
        self.steps_output = QTextEdit()
        self.steps_output.setReadOnly(True)
        self.steps_output.setFont(QFont("Courier New", 11))
        sl.addWidget(self.steps_output)

        right_splitter.addWidget(steps_group)
        splitter.addWidget(right_splitter)

        splitter.setSizes([400, 600])
        layout.addWidget(splitter)

        # Quadruple table
        table_group = QGroupBox("四元式表格")
        tl = QVBoxLayout(table_group)
        self.quad_table = QTableWidget()
        self.quad_table.setColumnCount(5)
        self.quad_table.setHorizontalHeaderLabels(["编号", "操作", "操作数1", "操作数2", "结果"])
        self.quad_table.horizontalHeader().setSectionResizeMode(QHeaderView.Stretch)
        self.quad_table.verticalHeader().setVisible(False)
        tl.addWidget(self.quad_table)
        layout.addWidget(table_group)

    def _build_docs_tab(self, parent):
        layout = QVBoxLayout(parent)

        doc = QTextEdit()
        doc.setReadOnly(True)
        doc.setHtml("""
<h2 style="color: #89b4fa;">四元式到LLVM IR转换规则</h2>

<h3 style="color: #f9e2af;">1. 变量处理</h3>
<p><b>普通变量</b> (a, b, c, max, ...): 生成 <code>%var = alloca i32</code></p>
<p><b>临时变量</b> (t1, t2, ...): SSA值，不需要alloca</p>
<p><b>常量</b> (10, 20, ...): 直接使用</p>

<h3 style="color: #f9e2af;">2. 赋值四元式: (=, value, _, target)</h3>
<pre style="color: #a6e3a1;">
  ; value是常量 → store
  store i32 10, ptr %a

  ; value是变量 → load + store
  %v1 = load i32, ptr %a
  store i32 %v1, ptr %b

  ; value是临时变量 → store
  store i32 %t1, ptr %c
</pre>

<h3 style="color: #f9e2af;">3. 算术四元式: (+, a, b, t1)</h3>
<pre style="color: #a6e3a1;">
  %v1 = load i32, ptr %a    ; 如果a是普通变量，需要load
  %v2 = load i32, ptr %b
  %t1 = add i32 %v1, %v2    ; 结果是SSA值

  ; 其他运算: sub, mul, sdiv
</pre>

<h3 style="color: #f9e2af;">4. 条件跳转: (J>, a, b, target)</h3>
<pre style="color: #a6e3a1;">
  %v1 = load i32, ptr %a
  %v2 = load i32, ptr %b
  %cmp1 = icmp sgt i32 %v1, %v2   ; sgt = signed greater than
  br i1 %cmp1, label %L{target}, label %L{index+1}

  ; 比较谓词: sgt, slt, sge, sle, eq, ne
</pre>

<h3 style="color: #f9e2af;">5. 无条件跳转: (J, _, _, target)</h3>
<pre style="color: #a6e3a1;">
  br label %L{target}
</pre>

<h3 style="color: #f9e2af;">6. 返回: (return, value, _, _)</h3>
<pre style="color: #a6e3a1;">
  %v = load i32, ptr %value   ; 如果value是普通变量
  ret i32 %v

  ret i32 42                  ; 如果value是常量
</pre>

<h3 style="color: #f9e2af;">7. 基本块划分</h3>
<ul>
<li>索引0总是entry块</li>
<li>跳转目标开始新的基本块 (L{target})</li>
<li>跳转指令之后的指令也开始新的基本块</li>
<li>非终结指令后如果紧跟新块，需要添加fall-through分支</li>
</ul>

<h3 style="color: #f9e2af;">8. 关键概念</h3>
<table>
<tr><td><code>alloca</code></td><td>给变量分配栈空间</td></tr>
<tr><td><code>store</code></td><td>把值写进变量空间</td></tr>
<tr><td><code>load</code></td><td>从变量空间取出值</td></tr>
<tr><td><code>icmp</code></td><td>整数比较</td></tr>
<tr><td><code>br</code></td><td>分支跳转</td></tr>
<tr><td><code>ret</code></td><td>返回</td></tr>
</table>
""")
        layout.addWidget(doc)

    def _load_example(self):
        name = self.example_combo.currentText()
        if name in EXAMPLES:
            self.quad_input.setPlainText(EXAMPLES[name])

    def _open_file(self):
        path, _ = QFileDialog.getOpenFileName(self, "打开四元式文件", "", "Text Files (*.txt);;All Files (*)")
        if path:
            with open(path, 'r', encoding='utf-8') as f:
                self.quad_input.setPlainText(f.read())

    def _convert(self):
        text = self.quad_input.toPlainText()
        if not text.strip():
            return

        quads = parse_all(text)
        if not quads:
            self.ir_output.setPlainText("错误: 无法解析四元式")
            return

        # Update table
        self.quad_table.setRowCount(len(quads))
        for i, q in enumerate(quads):
            self.quad_table.setItem(i, 0, QTableWidgetItem(str(q.index)))
            self.quad_table.setItem(i, 1, QTableWidgetItem(q.op))
            self.quad_table.setItem(i, 2, QTableWidgetItem(q.arg1))
            self.quad_table.setItem(i, 3, QTableWidgetItem(q.arg2))
            self.quad_table.setItem(i, 4, QTableWidgetItem(q.result))

        # Convert
        ir_text, steps = convert_to_llvm_ir(quads)

        # Display IR
        self.ir_output.setPlainText(ir_text)

        # Display steps
        self.steps_output.clear()
        for step in steps:
            self.steps_output.append(f"{'='*60}")
            self.steps_output.append(f"【{step['title']}】")
            self.steps_output.append(step['detail'])
            self.steps_output.append("")


def main():
    app = QApplication(sys.argv)
    app.setStyle("Fusion")

    palette = QPalette()
    palette.setColor(QPalette.Window, QColor("#1e1e2e"))
    palette.setColor(QPalette.WindowText, QColor("#cdd6f4"))
    palette.setColor(QPalette.Base, QColor("#181825"))
    palette.setColor(QPalette.Text, QColor("#cdd6f4"))
    palette.setColor(QPalette.Button, QColor("#313244"))
    palette.setColor(QPalette.ButtonText, QColor("#cdd6f4"))
    palette.setColor(QPalette.Highlight, QColor("#89b4fa"))
    palette.setColor(QPalette.HighlightedText, QColor("#1e1e2e"))
    app.setPalette(palette)

    window = IRConverterWindow()
    window.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
