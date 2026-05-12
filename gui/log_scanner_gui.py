#!/usr/bin/env python3
"""4.1 Log Scanner GUI - NFA/DFA visualization and keyword scanning."""

import sys
import json
import re
from pathlib import Path
from dataclasses import dataclass, field
from collections import defaultdict, deque
from typing import Optional

from PySide6.QtWidgets import (
    QApplication, QMainWindow, QWidget, QVBoxLayout, QHBoxLayout,
    QTabWidget, QTextEdit, QPushButton, QLabel, QTableWidget,
    QTableWidgetItem, QHeaderView, QSplitter, QGroupBox, QPlainTextEdit,
    QFileDialog, QComboBox, QFrame, QScrollArea
)
from PySide6.QtCore import Qt, QProcess
from PySide6.QtGui import QFont, QColor, QTextCharFormat, QSyntaxHighlighter, QTextCursor


# =============================================================================
# Regex -> NFA -> DFA -> MinDFA (Python implementation for visualization)
# =============================================================================

@dataclass
class NfaState:
    id: int
    transitions: dict = field(default_factory=lambda: defaultdict(set))
    epsilon: set = field(default_factory=set)

@dataclass
class NfaFragment:
    start: int
    accept: int

class RegexParser:
    """Simple regex parser for our patterns."""

    def __init__(self, pattern: str):
        self.pattern = pattern
        self.pos = 0

    def parse(self):
        result = self._parse_alt()
        return result

    def _parse_alt(self):
        left = self._parse_concat()
        while self.pos < len(self.pattern) and self.pattern[self.pos] == '|':
            self.pos += 1
            right = self._parse_concat()
            left = ('Alt', left, right)
        return left

    def _parse_concat(self):
        nodes = []
        while self.pos < len(self.pattern) and self.pattern[self.pos] not in '|)':
            nodes.append(self._parse_quantified())
        if not nodes:
            return ('Epsilon',)
        result = nodes[0]
        for node in nodes[1:]:
            result = ('Concat', result, node)
        return result

    def _parse_quantified(self):
        atom = self._parse_atom()
        if self.pos < len(self.pattern):
            if self.pattern[self.pos] == '*':
                self.pos += 1
                return ('Star', atom)
            elif self.pattern[self.pos] == '+':
                self.pos += 1
                return ('Plus', atom)
            elif self.pattern[self.pos] == '?':
                self.pos += 1
                return ('Optional', atom)
            elif self.pattern[self.pos] == '{':
                self.pos += 1
                num_str = ''
                while self.pos < len(self.pattern) and self.pattern[self.pos].isdigit():
                    num_str += self.pattern[self.pos]
                    self.pos += 1
                n = int(num_str)
                if self.pos < len(self.pattern) and self.pattern[self.pos] == ',':
                    self.pos += 1
                    num_str2 = ''
                    while self.pos < len(self.pattern) and self.pattern[self.pos].isdigit():
                        num_str2 += self.pattern[self.pos]
                        self.pos += 1
                    if self.pos < len(self.pattern):
                        self.pos += 1  # skip '}'
                    if num_str2:
                        return ('RepeatRange', atom, n, int(num_str2))
                    else:
                        return ('Repeat', atom, n)  # {n,} = n or more
                else:
                    if self.pos < len(self.pattern):
                        self.pos += 1  # skip '}'
                    return ('Repeat', atom, n)
        return atom

    def _parse_atom(self):
        if self.pos >= len(self.pattern):
            return ('Epsilon',)

        c = self.pattern[self.pos]

        if c == '(':
            self.pos += 1
            result = self._parse_alt()
            if self.pos < len(self.pattern) and self.pattern[self.pos] == ')':
                self.pos += 1
            return result

        elif c == '[':
            self.pos += 1
            negated = False
            if self.pos < len(self.pattern) and self.pattern[self.pos] == '^':
                negated = True
                self.pos += 1
            ranges = []
            while self.pos < len(self.pattern) and self.pattern[self.pos] != ']':
                lo = self.pattern[self.pos]
                self.pos += 1
                if (self.pos + 1 < len(self.pattern) and
                    self.pattern[self.pos] == '-' and
                    self.pattern[self.pos + 1] != ']'):
                    self.pos += 1
                    hi = self.pattern[self.pos]
                    self.pos += 1
                    ranges.append((lo, hi))
                else:
                    ranges.append((lo, lo))
            if self.pos < len(self.pattern):
                self.pos += 1  # skip ']'
            if negated:
                return ('NegCharSet', ranges)
            return ('CharSet', ranges)

        elif c == '\\':
            self.pos += 1
            if self.pos < len(self.pattern):
                esc = self.pattern[self.pos]
                self.pos += 1
                if esc == 'd':
                    return ('CharSet', [('0', '9')])
                elif esc == 'w':
                    return ('CharSet', [('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')])
                elif esc == 's':
                    return ('CharSet', [(' ', ' '), ('\t', '\t')])
                else:
                    return ('Char', esc)
            return ('Epsilon',)

        elif c == '.':
            self.pos += 1
            return ('CharSet', [(' ', '~')])

        else:
            self.pos += 1
            return ('Char', c)


class NfaBuilder:
    def __init__(self):
        self.state_counter = 0
        self.states = {}

    def new_state(self):
        sid = self.state_counter
        self.state_counter += 1
        self.states[sid] = {'transitions': defaultdict(set), 'epsilon': set()}
        return sid

    def build(self, ast):
        if ast[0] == 'Char':
            s = self.new_state()
            a = self.new_state()
            self.states[s]['transitions'][ast[1]].add(a)
            return (s, a)
        elif ast[0] == 'CharSet':
            s = self.new_state()
            a = self.new_state()
            for lo, hi in ast[1]:
                for c in range(ord(lo), ord(hi) + 1):
                    self.states[s]['transitions'][chr(c)].add(a)
            return (s, a)
        elif ast[0] == 'NegCharSet':
            s = self.new_state()
            a = self.new_state()
            excluded = set()
            for lo, hi in ast[1]:
                for c in range(ord(lo), ord(hi) + 1):
                    excluded.add(chr(c))
            for c in range(32, 127):
                ch = chr(c)
                if ch not in excluded:
                    self.states[s]['transitions'][ch].add(a)
            return (s, a)
        elif ast[0] == 'Concat':
            s1, a1 = self.build(ast[1])
            s2, a2 = self.build(ast[2])
            self.states[a1]['epsilon'].add(s2)
            return (s1, a2)
        elif ast[0] == 'Alt':
            s = self.new_state()
            a = self.new_state()
            s1, a1 = self.build(ast[1])
            s2, a2 = self.build(ast[2])
            self.states[s]['epsilon'].update([s1, s2])
            self.states[a1]['epsilon'].add(a)
            self.states[a2]['epsilon'].add(a)
            return (s, a)
        elif ast[0] == 'Star':
            s = self.new_state()
            a = self.new_state()
            s1, a1 = self.build(ast[1])
            self.states[s]['epsilon'].update([s1, a])
            self.states[a1]['epsilon'].update([s1, a])
            return (s, a)
        elif ast[0] == 'Plus':
            s1, a1 = self.build(ast[1])
            s = self.new_state()
            a = self.new_state()
            self.states[s]['epsilon'].add(s1)
            self.states[a1]['epsilon'].update([s1, a])
            return (s, a)
        elif ast[0] == 'Optional':
            s = self.new_state()
            a = self.new_state()
            s1, a1 = self.build(ast[1])
            self.states[s]['epsilon'].update([s1, a])
            self.states[a1]['epsilon'].add(a)
            return (s, a)
        elif ast[0] == 'Repeat':
            # Build n copies concatenated
            s_first = None
            a_prev = None
            for i in range(ast[2]):
                s, a = self.build(ast[1])
                if s_first is None:
                    s_first = s
                if a_prev is not None:
                    self.states[a_prev]['epsilon'].add(s)
                a_prev = a
            if s_first is None:
                s = self.new_state()
                return (s, s)
            return (s_first, a_prev)
        elif ast[0] == 'RepeatRange':
            fragments = []
            for i in range(ast[2]):
                fragments.append(self.build(ast[1]))
            for i in range(ast[3] - ast[2]):
                s_opt = self.new_state()
                a_opt = self.new_state()
                s_inner, a_inner = self.build(ast[1])
                self.states[s_opt]['epsilon'].update([s_inner, a_opt])
                self.states[a_inner]['epsilon'].add(a_opt)
                fragments.append((s_opt, a_opt))
            s = fragments[0][0]
            a = fragments[-1][1]
            for i in range(len(fragments) - 1):
                self.states[fragments[i][1]]['epsilon'].add(fragments[i + 1][0])
            return (s, a)
        elif ast[0] == 'Epsilon':
            s = self.new_state()
            return (s, s)
        else:
            s = self.new_state()
            return (s, s)


def epsilon_closure(states, nfa_states):
    closure = set(states)
    queue = deque(states)
    while queue:
        s = queue.popleft()
        for next_s in nfa_states[s]['epsilon']:
            if next_s not in closure:
                closure.add(next_s)
                queue.append(next_s)
    return frozenset(closure)


def nfa_move(states, c, nfa_states):
    result = set()
    for s in states:
        result.update(nfa_states[s]['transitions'].get(c, set()))
    return result


def build_nfa_for_pattern(pattern):
    parser = RegexParser(pattern)
    ast = parser.parse()
    builder = NfaBuilder()
    start, accept = builder.build(ast)
    return start, accept, builder.states


def build_combined_nfa(patterns):
    """Build a combined NFA for all patterns. Returns (start, accept_map, states)."""
    builder = NfaBuilder()
    combined_start = builder.new_state()
    accept_map = {}

    for pattern, name in patterns:
        parser = RegexParser(pattern)
        ast = parser.parse()
        s, a = builder.build(ast)
        builder.states[combined_start]['epsilon'].add(s)
        accept_map[a] = name

    return combined_start, accept_map, builder.states


def subset_construction(nfa_start, accept_map, nfa_states):
    """Convert NFA to DFA using subset construction."""
    alphabet = set()
    for s in nfa_states.values():
        alphabet.update(s['transitions'].keys())

    start_set = epsilon_closure({nfa_start}, nfa_states)
    dfa_states = [start_set]
    dfa_transitions = {}
    dfa_accept = {}
    state_map = {start_set: 0}
    queue = deque([0])

    if not start_set.isdisjoint(accept_map.keys()):
        dfa_accept[0] = [accept_map[s] for s in start_set if s in accept_map]

    while queue:
        dfa_idx = queue.popleft()
        current = dfa_states[dfa_idx]

        for c in alphabet:
            moved = nfa_move(current, c, nfa_states)
            if not moved:
                continue
            next_set = epsilon_closure(moved, nfa_states)

            if next_set not in state_map:
                new_idx = len(dfa_states)
                state_map[next_set] = new_idx
                dfa_states.append(next_set)
                if not next_set.isdisjoint(accept_map.keys()):
                    dfa_accept[new_idx] = [accept_map[s] for s in next_set if s in accept_map]
                queue.append(new_idx)

            dfa_transitions[(dfa_idx, c)] = state_map[next_set]

    return {
        'num_states': len(dfa_states),
        'start': 0,
        'accept': dfa_accept,
        'transitions': dfa_transitions,
        'state_mapping': dfa_states,
    }


def minimize_dfa(dfa):
    """Minimize DFA using partition refinement."""
    alphabet = set()
    for (_, c) in dfa['transitions']:
        alphabet.add(c)

    # Initial partition: by accept/keyword status
    keyword_groups = defaultdict(set)
    non_accept = set()
    for i in range(dfa['num_states']):
        if i in dfa['accept']:
            kws = tuple(sorted(dfa['accept'][i]))
            keyword_groups[kws].add(i)
        else:
            non_accept.add(i)

    partitions = list(keyword_groups.values())
    if non_accept:
        partitions.append(non_accept)

    changed = True
    while changed:
        changed = False
        new_partitions = []
        for partition in partitions:
            groups = defaultdict(set)
            for state in partition:
                sig = []
                for c in sorted(alphabet):
                    target = dfa['transitions'].get((state, c))
                    if target is not None:
                        for pi, p in enumerate(partitions):
                            if target in p:
                                sig.append(pi)
                                break
                        else:
                            sig.append(-1)
                    else:
                        sig.append(-1)
                groups[tuple(sig)].add(state)

            if len(groups) > 1:
                changed = True
                new_partitions.extend(groups.values())
            else:
                new_partitions.append(partition)
        partitions = new_partitions

    # Build minimal DFA
    state_to_partition = {}
    for pi, partition in enumerate(partitions):
        for s in partition:
            state_to_partition[s] = pi

    min_transitions = {}
    min_accept = {}

    for pi, partition in enumerate(partitions):
        rep = min(partition)
        if rep in dfa['accept']:
            min_accept[pi] = dfa['accept'][rep]
        for c in alphabet:
            target = dfa['transitions'].get((rep, c))
            if target is not None:
                min_transitions[(pi, c)] = state_to_partition[target]

    return {
        'num_states': len(partitions),
        'start': state_to_partition[dfa['start']],
        'accept': min_accept,
        'transitions': min_transitions,
        'state_origins': [list(p) for p in partitions],
    }


def scan_with_dfa(dfa, text):
    """Scan text using the minimal DFA."""
    results = []
    chars = list(text)

    for start_pos in range(len(chars)):
        state = dfa['start']
        last_accept = None
        last_pos = None

        for pos in range(start_pos, len(chars)):
            c = chars[pos]
            next_state = dfa['transitions'].get((state, c))
            if next_state is None:
                break
            state = next_state
            if state in dfa['accept']:
                last_accept = dfa['accept'][state]
                last_pos = pos + 1

        if last_accept is not None:
            matched = ''.join(chars[start_pos:last_pos])
            for kw in last_accept:
                results.append({
                    'text': matched,
                    'keyword': kw,
                    'start': start_pos,
                    'end': last_pos,
                })

    results.sort(key=lambda m: (m['start'], m['keyword']))
    return results


# =============================================================================
# Patterns
# =============================================================================

LOG_PATTERNS = [
    (r"\d{4}-\d{2}-\d{2}", "DATE"),
    (r"\d{2}:\d{2}:\d{2}", "TIME"),
    (r"(INFO|WARN|ERROR|DEBUG)", "LEVEL"),
    (r"\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}", "IP"),
    (r"status=\d+", "STATUS"),
    (r"user=\w+", "USER"),
    (r"ip=\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}", "IP"),
]

KEYWORD_COLORS = {
    "DATE": "#f9e2af",
    "TIME": "#a6e3a1",
    "LEVEL": "#f38ba8",
    "IP": "#89b4fa",
    "STATUS": "#fab387",
    "USER": "#cba6f7",
    "ACTION": "#94e2d5",
}


# =============================================================================
# Syntax Highlighter for Log Input
# =============================================================================

class LogHighlighter(QSyntaxHighlighter):
    def __init__(self, parent=None):
        super().__init__(parent)
        self.matches = []

    def set_matches(self, matches):
        self.matches = matches
        self.rehighlight()

    def highlightBlock(self, text):
        block_num = self.currentBlock().blockNumber()
        line_matches = [m for m in self.matches if m.get('line') == block_num]

        for m in line_matches:
            fmt = QTextCharFormat()
            color = KEYWORD_COLORS.get(m['keyword'], "#ffffff")
            fmt.setForeground(QColor(color))
            fmt.setFontWeight(QFont.Bold)
            start = m['start']
            length = m['end'] - m['start']
            self.setFormat(start, length, fmt)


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


class LogScannerWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("4.1 日志扫描器 — 基于自动机的关键词识别")
        self.setMinimumSize(1100, 700)
        self.setStyleSheet(STYLESHEET)

        self.nfa = None
        self.dfa = None
        self.min_dfa = None

        central = QWidget()
        self.setCentralWidget(central)
        layout = QVBoxLayout(central)
        layout.setSpacing(12)
        layout.setContentsMargins(16, 12, 16, 12)

        # Header
        header = QLabel("4.1 基于自动机的日志文件关键词扫描器")
        header.setObjectName("header")
        header.setAlignment(Qt.AlignCenter)
        layout.addWidget(header)

        # Tabs
        tabs = QTabWidget()
        layout.addWidget(tabs)

        # Tab 1: Patterns & NFA/DFA construction
        tab1 = QWidget()
        tabs.addTab(tab1, "正则表达式与自动机构造")
        self._build_patterns_tab(tab1)

        # Tab 2: Scanning
        tab2 = QWidget()
        tabs.addTab(tab2, "日志扫描")
        self._build_scan_tab(tab2)

        # Tab 3: NFA visualization
        tab3 = QWidget()
        tabs.addTab(tab3, "NFA状态图")
        self._build_nfa_tab(tab3)

        # Tab 4: DFA visualization
        tab4 = QWidget()
        tabs.addTab(tab4, "DFA状态图")
        self._build_dfa_tab(tab4)

        # Build automata on startup
        self._build_automata()

    def _build_patterns_tab(self, parent):
        layout = QVBoxLayout(parent)

        # Pattern table
        group = QGroupBox("正则表达式规则")
        gl = QVBoxLayout(group)

        self.pattern_table = QTableWidget()
        self.pattern_table.setColumnCount(3)
        self.pattern_table.setHorizontalHeaderLabels(["关键词", "正则表达式", "示例"])
        self.pattern_table.horizontalHeader().setSectionResizeMode(0, QHeaderView.ResizeToContents)
        self.pattern_table.horizontalHeader().setSectionResizeMode(1, QHeaderView.Stretch)
        self.pattern_table.horizontalHeader().setSectionResizeMode(2, QHeaderView.ResizeToContents)
        self.pattern_table.verticalHeader().setVisible(False)

        examples = {
            "DATE": "2026-05-10",
            "TIME": "08:17:42",
            "LEVEL": "INFO / WARN / ERROR / DEBUG",
            "IP": "172.16.8.31",
            "STATUS": "status=200",
            "USER": "user=root",
        }

        self.pattern_table.setRowCount(len(LOG_PATTERNS))
        for i, (regex, name) in enumerate(LOG_PATTERNS):
            self.pattern_table.setItem(i, 0, QTableWidgetItem(name))
            self.pattern_table.setItem(i, 1, QTableWidgetItem(regex))
            self.pattern_table.setItem(i, 2, QTableWidgetItem(examples.get(name, "")))

        gl.addWidget(self.pattern_table)
        layout.addWidget(group)

        # Build button
        btn_layout = QHBoxLayout()
        btn_build = QPushButton("重新构造自动机")
        btn_build.clicked.connect(self._build_automata)
        btn_layout.addWidget(btn_build)
        btn_layout.addStretch()
        layout.addLayout(btn_layout)

        # Stats
        stats_group = QGroupBox("自动机统计")
        sl = QVBoxLayout(stats_group)
        self.stats_label = QLabel("尚未构造")
        self.stats_label.setStyleSheet("font-size: 14px;")
        sl.addWidget(self.stats_label)
        layout.addWidget(stats_group)

        # Construction steps
        steps_group = QGroupBox("构造过程")
        stl = QVBoxLayout(steps_group)
        self.steps_text = QTextEdit()
        self.steps_text.setReadOnly(True)
        self.steps_text.setMaximumHeight(200)
        stl.addWidget(self.steps_text)
        layout.addWidget(steps_group)

    def _build_scan_tab(self, parent):
        layout = QVBoxLayout(parent)

        splitter = QSplitter(Qt.Vertical)

        # Input
        input_group = QGroupBox("日志输入")
        il = QVBoxLayout(input_group)

        # Example selector
        ex_layout = QHBoxLayout()
        ex_layout.addWidget(QLabel("示例:"))
        self.example_combo = QComboBox()
        self.example_combo.addItems([
            "示例1: 单行日志",
            "示例2: 多行系统日志",
        ])
        ex_layout.addWidget(self.example_combo)
        btn_load = QPushButton("加载示例")
        btn_load.clicked.connect(self._load_example)
        ex_layout.addWidget(btn_load)
        ex_layout.addStretch()
        il.addLayout(ex_layout)

        self.log_input = QPlainTextEdit()
        self.log_input.setPlaceholderText("在此输入日志文本...")
        il.addWidget(self.log_input)

        btn_layout = QHBoxLayout()
        btn_scan = QPushButton("扫描")
        btn_scan.clicked.connect(self._scan)
        btn_layout.addWidget(btn_scan)
        btn_file = QPushButton("打开文件")
        btn_file.clicked.connect(self._open_file)
        btn_layout.addWidget(btn_file)
        btn_layout.addStretch()
        il.addLayout(btn_layout)

        splitter.addWidget(input_group)

        # Output
        output_group = QGroupBox("扫描结果")
        ol = QVBoxLayout(output_group)

        self.highlighter = LogHighlighter()
        self.log_input_highlighted = QPlainTextEdit()
        self.log_input_highlighted.setReadOnly(True)
        self.log_input_highlighted.setPlaceholderText("高亮显示的输入...")
        self.highlighter = LogHighlighter(self.log_input_highlighted.document())

        self.result_table = QTableWidget()
        self.result_table.setColumnCount(5)
        self.result_table.setHorizontalHeaderLabels(["行号", "关键词", "匹配文本", "起始位置", "结束位置"])
        self.result_table.horizontalHeader().setSectionResizeMode(QHeaderView.Stretch)
        self.result_table.verticalHeader().setVisible(False)

        ol.addWidget(QLabel("匹配结果:"))
        ol.addWidget(self.result_table)

        splitter.addWidget(output_group)
        layout.addWidget(splitter)

    def _build_nfa_tab(self, parent):
        layout = QVBoxLayout(parent)

        info = QLabel("NFA (非确定有限自动机) 状态转换表 — 由Thompson构造法从正则表达式生成")
        info.setStyleSheet("color: #a6adc8; font-size: 12px;")
        layout.addWidget(info)

        self.nfa_table = QTableWidget()
        self.nfa_table.setColumnCount(4)
        self.nfa_table.setHorizontalHeaderLabels(["状态", "输入", "目标状态", "类型"])
        self.nfa_table.horizontalHeader().setSectionResizeMode(QHeaderView.Stretch)
        self.nfa_table.verticalHeader().setVisible(False)
        layout.addWidget(self.nfa_table)

    def _build_dfa_tab(self, parent):
        layout = QVBoxLayout(parent)

        tabs_inner = QTabWidget()

        # DFA tab
        dfa_widget = QWidget()
        dl = QVBoxLayout(dfa_widget)
        self.dfa_table = QTableWidget()
        self.dfa_table.setColumnCount(4)
        self.dfa_table.setHorizontalHeaderLabels(["状态", "输入", "目标状态", "接受关键词"])
        self.dfa_table.horizontalHeader().setSectionResizeMode(QHeaderView.Stretch)
        self.dfa_table.verticalHeader().setVisible(False)
        dl.addWidget(self.dfa_table)
        tabs_inner.addTab(dfa_widget, "原始DFA")

        # Min DFA tab
        min_widget = QWidget()
        ml = QVBoxLayout(min_widget)
        self.min_dfa_table = QTableWidget()
        self.min_dfa_table.setColumnCount(4)
        self.min_dfa_table.setHorizontalHeaderLabels(["状态", "输入", "目标状态", "接受关键词"])
        self.min_dfa_table.horizontalHeader().setSectionResizeMode(QHeaderView.Stretch)
        self.min_dfa_table.verticalHeader().setVisible(False)
        ml.addWidget(self.min_dfa_table)
        tabs_inner.addTab(min_widget, "最小化DFA")

        layout.addWidget(tabs_inner)

    def _build_automata(self):
        """Build NFA, DFA, and minimized DFA from patterns."""
        self.steps_text.clear()
        self.steps_text.append("=== 自动机构造过程 ===\n")

        # Step 1: Build NFA
        self.steps_text.append("[1/3] Thompson构造法: 正则表达式 → NFA")
        start, accept_map, nfa_states = build_combined_nfa(LOG_PATTERNS)
        self.steps_text.append(f"  NFA 状态数: {len(nfa_states)}")
        self.steps_text.append(f"  起始状态: {start}")
        self.steps_text.append(f"  接受状态: {list(accept_map.keys())}")
        self.steps_text.append("")

        self.nfa = {
            'start': start,
            'accept_map': accept_map,
            'states': nfa_states,
        }

        # Step 2: Subset construction
        self.steps_text.append("[2/3] 子集构造法: NFA → DFA")
        dfa = subset_construction(start, accept_map, nfa_states)
        self.dfa = dfa
        self.steps_text.append(f"  DFA 状态数: {dfa['num_states']}")
        self.steps_text.append(f"  接受状态: {list(dfa['accept'].keys())}")
        self.steps_text.append("")

        # Step 3: Minimize
        self.steps_text.append("[3/3] Hopcroft最小化: DFA → 最小DFA")
        min_dfa = minimize_dfa(dfa)
        self.min_dfa = min_dfa
        self.steps_text.append(f"  最小DFA状态数: {min_dfa['num_states']}")
        self.steps_text.append(f"  状态压缩: {dfa['num_states']} → {min_dfa['num_states']}")
        self.steps_text.append("\n=== 构造完成 ===")

        # Update stats
        self.stats_label.setText(
            f"NFA: {len(nfa_states)} 状态  |  "
            f"DFA: {dfa['num_states']} 状态  |  "
            f"最小DFA: {min_dfa['num_states']} 状态"
        )

        # Update NFA table
        self._update_nfa_table()
        self._update_dfa_tables()

    def _update_nfa_table(self):
        if not self.nfa:
            return
        rows = []
        for sid, state in sorted(self.nfa['states'].items()):
            for c, targets in sorted(state['transitions'].items()):
                for t in sorted(targets):
                    rows.append((sid, f"'{c}'", t, ""))
            for t in sorted(state['epsilon']):
                rows.append((sid, "ε", t, ""))

        accept_set = set(self.nfa['accept_map'].keys())
        self.nfa_table.setRowCount(len(rows))
        for i, (s, label, t, _) in enumerate(rows):
            self.nfa_table.setItem(i, 0, QTableWidgetItem(str(s)))
            self.nfa_table.setItem(i, 1, QTableWidgetItem(label))
            self.nfa_table.setItem(i, 2, QTableWidgetItem(str(t)))
            typ = ""
            if s == self.nfa['start']:
                typ = "起始"
            if t in accept_set:
                kw = self.nfa['accept_map'].get(t, "")
                typ = f"接受({kw})"
            self.nfa_table.setItem(i, 3, QTableWidgetItem(typ))

    def _update_dfa_tables(self):
        # DFA table
        if self.dfa:
            rows = []
            for (s, c), t in sorted(self.dfa['transitions'].items()):
                kw = ""
                if t in self.dfa['accept']:
                    kw = ", ".join(self.dfa['accept'][t])
                rows.append((s, f"'{c}'", t, kw))

            self.dfa_table.setRowCount(len(rows))
            for i, (s, label, t, kw) in enumerate(rows):
                self.dfa_table.setItem(i, 0, QTableWidgetItem(str(s)))
                self.dfa_table.setItem(i, 1, QTableWidgetItem(label))
                self.dfa_table.setItem(i, 2, QTableWidgetItem(str(t)))
                self.dfa_table.setItem(i, 3, QTableWidgetItem(kw))

        # Min DFA table
        if self.min_dfa:
            rows = []
            for (s, c), t in sorted(self.min_dfa['transitions'].items()):
                kw = ""
                if t in self.min_dfa['accept']:
                    kw = ", ".join(self.min_dfa['accept'][t])
                rows.append((s, f"'{c}'", t, kw))

            self.min_dfa_table.setRowCount(len(rows))
            for i, (s, label, t, kw) in enumerate(rows):
                self.min_dfa_table.setItem(i, 0, QTableWidgetItem(str(s)))
                self.min_dfa_table.setItem(i, 1, QTableWidgetItem(label))
                self.min_dfa_table.setItem(i, 2, QTableWidgetItem(str(t)))
                self.min_dfa_table.setItem(i, 3, QTableWidgetItem(kw))

    def _load_example(self):
        idx = self.example_combo.currentIndex()
        if idx == 0:
            self.log_input.setPlainText(
                "2026-05-10 08:17:42 INFO ip=172.16.8.31 user=root status=200"
            )
        elif idx == 1:
            self.log_input.setPlainText(
                "2026-05-10 08:17:42 INFO 172.16.8.31 root User root logged in via SSH from 192.168.1.100\n"
                "2026-05-10 08:18:15 ERROR 172.16.8.31 root sshd[1890]: Failed password for invalid user admin from 203.0.113.45\n"
                "2026-05-10 08:19:30 WARN 172.16.8.31 root kernel: TCP: Possible SYN flooding on port 443. Sending cookies.\n"
                "2026-05-10 08:20:05 INFO 172.16.8.31 root systemd[1]: Started nginx.service\n"
                "2026-05-10 08:21:22 ERROR 172.16.8.31 root postfix/smtpd[2890]: reject: RCPT from unknown[10.0.0.23]: 450 4.7.1\n"
                "2026-05-10 08:22:10 WARN 172.16.8.31 root docker[1720]: Container nginx using 85% memory (850MB/1GB)\n"
                "2026-05-10 08:23:00 INFO 172.16.8.31 root cron[1423]: (root) CMD (run-parts /etc/cron.hourly)"
            )

    def _open_file(self):
        path, _ = QFileDialog.getOpenFileName(self, "打开日志文件", "", "Log Files (*.log *.txt);;All Files (*)")
        if path:
            with open(path, 'r', encoding='utf-8', errors='replace') as f:
                self.log_input.setPlainText(f.read())

    def _scan(self):
        if not self.min_dfa:
            return

        text = self.log_input.toPlainText()
        if not text.strip():
            return

        lines = text.split('\n')
        all_matches = []
        all_display_matches = []

        for line_num, line in enumerate(lines):
            if not line.strip():
                continue
            matches = scan_with_dfa(self.min_dfa, line)
            for m in matches:
                m['line'] = line_num
                all_display_matches.append(m)
            all_matches.extend(matches)

        # Update result table
        self.result_table.setRowCount(len(all_display_matches))
        for i, m in enumerate(all_display_matches):
            self.result_table.setItem(i, 0, QTableWidgetItem(str(m['line'] + 1)))

            kw_item = QTableWidgetItem(m['keyword'])
            color = KEYWORD_COLORS.get(m['keyword'], "#ffffff")
            kw_item.setForeground(QColor(color))
            kw_item.setFont(QFont("Courier New", 11, QFont.Bold))
            self.result_table.setItem(i, 1, kw_item)

            self.result_table.setItem(i, 2, QTableWidgetItem(m['text']))
            self.result_table.setItem(i, 3, QTableWidgetItem(str(m['start'])))
            self.result_table.setItem(i, 4, QTableWidgetItem(str(m['end'])))

        # Update highlighted display
        self.highlighter.set_matches(all_display_matches)


def main():
    app = QApplication(sys.argv)
    app.setStyle("Fusion")

    from PySide6.QtGui import QPalette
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

    window = LogScannerWindow()
    window.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
