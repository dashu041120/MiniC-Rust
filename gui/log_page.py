"""
4.1 Log Scanner page — NFA/DFA-based keyword scanner for log files.
Refactored from log_scanner_gui.py with MD3 styling.
"""

import re
from collections import defaultdict, deque
from dataclasses import dataclass, field

from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QTabWidget, QPushButton,
    QLabel, QTableWidget, QTableWidgetItem, QHeaderView, QPlainTextEdit,
    QTextEdit, QComboBox, QFrame, QFileDialog, QSplitter, QGroupBox,
)
from PySide6.QtCore import Qt
from PySide6.QtGui import QFont, QColor, QTextCharFormat, QSyntaxHighlighter

from .theme import MD3


# ---------------------------------------------------------------------------
# Regex → NFA → DFA → Minimized DFA
# ---------------------------------------------------------------------------

@dataclass
class State:
    id: int
    is_accept: bool = False
    keyword: str = ""
    transitions: dict = field(default_factory=lambda: defaultdict(set))

NFAStateId = int

# ── Regex Parser ──
class RegexNode:
    pass

@dataclass
class CharNode(RegexNode):
    char: str

@dataclass
class CharSetNode(RegexNode):
    chars: set
    negated: bool = False

@dataclass
class ConcatNode(RegexNode):
    children: list

@dataclass
class AltNode(RegexNode):
    children: list

@dataclass
class StarNode(RegexNode):
    child: RegexNode

@dataclass
class PlusNode(RegexNode):
    child: RegexNode

@dataclass
class OptionalNode(RegexNode):
    child: RegexNode

@dataclass
class RepeatNode(RegexNode):
    child: RegexNode
    min_count: int
    max_count: int  # -1 for unbounded


class RegexParser:
    def __init__(self, pattern: str):
        self.pattern = pattern
        self.pos = 0

    def parse(self) -> RegexNode:
        node = self._parse_alt()
        return node

    def _parse_alt(self) -> RegexNode:
        children = [self._parse_concat()]
        while self.pos < len(self.pattern) and self.pattern[self.pos] == '|':
            self.pos += 1
            children.append(self._parse_concat())
        return AltNode(children) if len(children) > 1 else children[0]

    def _parse_concat(self) -> RegexNode:
        children = []
        while self.pos < len(self.pattern) and self.pattern[self.pos] not in ('|', ')'):
            children.append(self._parse_quantifier())
        return ConcatNode(children) if len(children) > 1 else (children[0] if children else CharNode(''))

    def _parse_quantifier(self) -> RegexNode:
        node = self._parse_atom()
        if self.pos < len(self.pattern):
            c = self.pattern[self.pos]
            if c == '*':
                self.pos += 1
                return StarNode(node)
            elif c == '+':
                self.pos += 1
                return PlusNode(node)
            elif c == '?':
                self.pos += 1
                return OptionalNode(node)
            elif c == '{':
                self.pos += 1
                return self._parse_repeat(node)
        return node

    def _parse_repeat(self, node: RegexNode) -> RegexNode:
        num_str = ""
        while self.pos < len(self.pattern) and self.pattern[self.pos].isdigit():
            num_str += self.pattern[self.pos]
            self.pos += 1
        min_c = int(num_str) if num_str else 0

        if self.pos < len(self.pattern) and self.pattern[self.pos] == ',':
            self.pos += 1
            num_str2 = ""
            while self.pos < len(self.pattern) and self.pattern[self.pos].isdigit():
                num_str2 += self.pattern[self.pos]
                self.pos += 1
            max_c = int(num_str2) if num_str2 else -1
        else:
            max_c = min_c

        if self.pos < len(self.pattern) and self.pattern[self.pos] == '}':
            self.pos += 1
        return RepeatNode(node, min_c, max_c)

    def _parse_atom(self) -> RegexNode:
        if self.pos >= len(self.pattern):
            return CharNode('')

        c = self.pattern[self.pos]

        if c == '(':
            self.pos += 1
            node = self._parse_alt()
            if self.pos < len(self.pattern) and self.pattern[self.pos] == ')':
                self.pos += 1
            return node

        if c == '[':
            return self._parse_char_class()

        if c == '\\':
            self.pos += 1
            if self.pos < len(self.pattern):
                esc = self.pattern[self.pos]
                self.pos += 1
                if esc == 'd':
                    return CharSetNode(set('0123456789'))
                elif esc == 'w':
                    return CharSetNode(set('abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_'))
                elif esc == 's':
                    return CharSetNode(set(' \t\n\r'))
                else:
                    return CharNode(esc)
            return CharNode('\\')

        if c == '.':
            self.pos += 1
            return CharSetNode(set(), negated=True)

        self.pos += 1
        return CharNode(c)

    def _parse_char_class(self) -> RegexNode:
        self.pos += 1  # skip [
        negated = False
        if self.pos < len(self.pattern) and self.pattern[self.pos] == '^':
            negated = True
            self.pos += 1
        chars = set()
        while self.pos < len(self.pattern) and self.pattern[self.pos] != ']':
            if self.pattern[self.pos] == '\\' and self.pos + 1 < len(self.pattern):
                self.pos += 1
                esc = self.pattern[self.pos]
                if esc == 'd':
                    chars.update('0123456789')
                elif esc == 'w':
                    chars.update('abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_')
                else:
                    chars.add(esc)
            else:
                chars.add(self.pattern[self.pos])
            self.pos += 1
        if self.pos < len(self.pattern):
            self.pos += 1  # skip ]
        return CharSetNode(chars, negated)


# ── Thompson's NFA Construction ──
class NFABuilder:
    def __init__(self):
        self._state_id = 0

    def new_state(self) -> int:
        s = self._state_id
        self._state_id += 1
        return s

    def build(self, node: RegexNode) -> tuple[int, int, dict]:
        """Returns (start, accept, transitions)."""
        self._state_id = 0
        self._trans = defaultdict(lambda: defaultdict(set))
        start, accept = self._build(node)
        return start, accept, dict(self._trans)

    def _build(self, node: RegexNode) -> tuple[int, int]:
        if isinstance(node, CharNode):
            s = self.new_state()
            a = self.new_state()
            self._trans[s][node.char].add(a)
            return s, a

        if isinstance(node, CharSetNode):
            s = self.new_state()
            a = self.new_state()
            if node.negated:
                self._trans[s][('\x00',)].add(a)  # special marker for "any"
            else:
                for c in node.chars:
                    self._trans[s][c].add(a)
            return s, a

        if isinstance(node, ConcatNode):
            if not node.children:
                s = self.new_state()
                return s, s
            s, a = self._build(node.children[0])
            for child in node.children[1:]:
                s2, a2 = self._build(child)
                self._trans[a]['ε'].add(s2)
                a = a2
            return s, a

        if isinstance(node, AltNode):
            s = self.new_state()
            a = self.new_state()
            for child in node.children:
                cs, ca = self._build(child)
                self._trans[s]['ε'].add(cs)
                self._trans[ca]['ε'].add(a)
            return s, a

        if isinstance(node, StarNode):
            s = self.new_state()
            a = self.new_state()
            cs, ca = self._build(node.child)
            self._trans[s]['ε'].add(cs)
            self._trans[s]['ε'].add(a)
            self._trans[ca]['ε'].add(cs)
            self._trans[ca]['ε'].add(a)
            return s, a

        if isinstance(node, PlusNode):
            s = self.new_state()
            a = self.new_state()
            cs, ca = self._build(node.child)
            self._trans[s]['ε'].add(cs)
            self._trans[ca]['ε'].add(cs)
            self._trans[ca]['ε'].add(a)
            return s, a

        if isinstance(node, OptionalNode):
            s = self.new_state()
            a = self.new_state()
            cs, ca = self._build(node.child)
            self._trans[s]['ε'].add(cs)
            self._trans[s]['ε'].add(a)
            self._trans[ca]['ε'].add(a)
            return s, a

        if isinstance(node, RepeatNode):
            # Build min_count copies, then optional copies for the rest
            s = self.new_state()
            a = s
            for _ in range(node.min_count):
                cs, ca = self._build(node.child)
                self._trans[a]['ε'].add(cs)
                a = ca
            if node.max_count == -1:
                # unbounded: add star
                star_s, star_a = self._build(node.child)
                self._trans[a]['ε'].add(star_s)
                self._trans[star_a]['ε'].add(star_s)
                a = star_a
            else:
                for _ in range(node.max_count - node.min_count):
                    cs, ca = self._build(node.child)
                    opt_s = self.new_state()
                    opt_a = self.new_state()
                    self._trans[a]['ε'].add(opt_s)
                    self._trans[opt_s]['ε'].add(cs)
                    self._trans[ca]['ε'].add(opt_a)
                    self._trans[opt_s]['ε'].add(opt_a)
                    a = opt_a
            if a == s:
                a = self.new_state()
                self._trans[s]['ε'].add(a)
            return s, a

        s = self.new_state()
        return s, s


def build_combined_nfa(patterns: dict[str, str]) -> tuple[int, set, dict, dict]:
    """Build a combined NFA for all patterns. Returns (start, accept_states, transitions, accept_to_keyword)."""
    builder = NFABuilder()
    nfa_start = builder.new_state()
    accept_states = set()
    accept_to_keyword = {}

    for keyword, pattern in patterns.items():
        parser = RegexParser(pattern)
        ast = parser.parse()
        s, a, trans = builder.build(ast)
        builder._trans[nfa_start]['ε'].add(s)
        for state, char_map in trans.items():
            for char, targets in char_map.items():
                builder._trans[state][char].update(targets)
        builder._trans[a]  # ensure accept state exists in dict
        accept_states.add(a)
        accept_to_keyword[a] = keyword

    return nfa_start, accept_states, dict(builder._trans), accept_to_keyword


def epsilon_closure(states: set, nfa_trans: dict) -> set:
    closure = set(states)
    queue = deque(states)
    while queue:
        s = queue.popleft()
        for target in nfa_trans.get(s, {}).get('ε', set()):
            if target not in closure:
                closure.add(target)
                queue.append(target)
    return closure


def subset_construction(nfa_start, nfa_accept, nfa_trans, accept_to_keyword):
    """NFA → DFA via subset construction."""
    start_closure = epsilon_closure({nfa_start}, nfa_trans)
    dfa_states = [frozenset(start_closure)]
    dfa_trans = {}
    dfa_accept = {}
    state_map = {frozenset(start_closure): 0}
    queue = deque([frozenset(start_closure)])

    while queue:
        current = queue.popleft()
        current_id = state_map[current]

        # Find all input symbols
        symbols = set()
        for nfa_state in current:
            for sym in nfa_trans.get(nfa_state, {}):
                if sym != 'ε':
                    symbols.add(sym)

        dfa_trans[current_id] = {}
        for sym in sorted(symbols):
            next_states = set()
            for nfa_state in current:
                next_states.update(nfa_trans.get(nfa_state, {}).get(sym, set()))
            next_closure = epsilon_closure(next_states, nfa_trans)

            if not next_closure:
                continue

            frozen = frozenset(next_closure)
            if frozen not in state_map:
                state_map[frozen] = len(dfa_states)
                dfa_states.append(frozen)
                queue.append(frozen)

            next_id = state_map[frozen]
            dfa_trans[current_id][sym] = next_id

        # Check if accepting
        for nfa_state in current:
            if nfa_state in nfa_accept:
                dfa_accept[current_id] = accept_to_keyword[nfa_state]
                break

    return dfa_trans, dfa_accept


def minimize_dfa(dfa_trans, dfa_accept, num_states):
    """DFA minimization via partition refinement."""
    accepting = {s for s in range(num_states) if s in dfa_accept}
    non_accepting = {s for s in range(num_states) if s not in dfa_accept}

    partitions = []
    if accepting:
        # Sub-partition by keyword
        by_kw = defaultdict(set)
        for s in accepting:
            by_kw[dfa_accept[s]].add(s)
        partitions.extend(by_kw.values())
    if non_accepting:
        partitions.append(non_accepting)

    # Get alphabet
    alphabet = set()
    for t in dfa_trans.values():
        alphabet.update(t.keys())

    changed = True
    while changed:
        changed = False
        new_partitions = []
        for group in partitions:
            subgroups = defaultdict(set)
            for state in group:
                sig_parts = []
                for sym in sorted(alphabet):
                    target = dfa_trans.get(state, {}).get(sym, -1)
                    target_group = -1
                    for i, p in enumerate(partitions):
                        if target in p:
                            target_group = i
                            break
                    sig_parts.append(target_group)
                sig = tuple(sig_parts)
                subgroups[sig].add(state)
            if len(subgroups) > 1:
                changed = True
            new_partitions.extend(subgroups.values())
        partitions = new_partitions

    # Build mapping
    state_to_group = {}
    for i, group in enumerate(partitions):
        for s in group:
            state_to_group[s] = i

    min_trans = {}
    min_accept = {}
    for i, group in enumerate(partitions):
        rep = next(iter(group))
        min_trans[i] = {}
        for sym, target in dfa_trans.get(rep, {}).items():
            min_trans[i][sym] = state_to_group[target]
        if rep in dfa_accept:
            min_accept[i] = dfa_accept[rep]

    return min_trans, min_accept, len(partitions)


def scan_with_dfa(dfa_trans, dfa_accept, text: str) -> list[dict]:
    """Scan text using DFA, returning matches."""
    matches = []
    lines = text.split('\n')
    for line_no, line in enumerate(lines):
        pos = 0
        while pos < len(line):
            best_match = None
            best_kw = None
            state = 0
            match_start = pos
            cur = pos

            while cur < len(line):
                ch = line[cur]
                if state in dfa_trans and ch in dfa_trans[state]:
                    state = dfa_trans[state][ch]
                    cur += 1
                    if state in dfa_accept:
                        best_match = line[match_start:cur]
                        best_kw = dfa_accept[state]
                else:
                    break

            if best_match and best_kw:
                matches.append({
                    "line": line_no + 1,
                    "keyword": best_kw,
                    "text": best_match,
                    "start": match_start,
                    "end": match_start + len(best_match),
                })
                pos = match_start + len(best_match)
            else:
                pos += 1
    return matches


# ---------------------------------------------------------------------------
# Default patterns
# ---------------------------------------------------------------------------
DEFAULT_PATTERNS = {
    "DATE":   (r"\d{4}-\d{2}-\d{2}", "2026-05-06"),
    "TIME":   (r"\d{2}:\d{2}:\d{2}", "10:12:33"),
    "LEVEL":  (r"(INFO|WARN|ERROR|DEBUG)", "INFO"),
    "IP":     (r"\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}", "192.168.1.20"),
    "STATUS": (r"status=\d+", "status=403"),
    "USER":   (r"user=\w+", "user=admin"),
}

KEYWORD_COLORS = {
    "DATE":   MD3.SYN_STRING,
    "TIME":   MD3.SYN_FUNCTION,
    "LEVEL":  MD3.ERROR,
    "IP":     MD3.SYN_TYPE,
    "STATUS": MD3.SYN_NUMBER,
    "USER":   MD3.SYN_KEYWORD,
}

EXAMPLE_LOGS = """2026-05-06 10:12:33 INFO  user=admin status=200 ip=192.168.1.10
2026-05-06 10:12:34 ERROR user=root status=500 ip=10.0.0.1
2026-05-06 10:12:35 WARN  user=guest status=403 ip=172.16.0.5
2026-05-06 10:13:01 DEBUG user=admin status=200 ip=192.168.1.10
2026-05-06 10:13:02 INFO  user=test status=404 ip=10.0.0.2
"""


# ---------------------------------------------------------------------------
# Log Highlighter
# ---------------------------------------------------------------------------
class LogHighlighter(QSyntaxHighlighter):
    def __init__(self, parent=None):
        super().__init__(parent)
        self._matches: list[dict] = []

    def set_matches(self, matches: list[dict]):
        self._matches = matches
        self.rehighlight()

    def highlightBlock(self, text: str):
        block_num = self.currentBlock().blockNumber() + 1
        for m in self._matches:
            if m["line"] == block_num:
                color = KEYWORD_COLORS.get(m["keyword"], MD3.ON_SURFACE)
                fmt = QTextCharFormat()
                fmt.setForeground(QColor(color))
                fmt.setFontWeight(QFont.Weight.Bold)
                self.setFormat(m["start"], m["end"] - m["start"], fmt)


# ---------------------------------------------------------------------------
# Log Scanner Page
# ---------------------------------------------------------------------------
class LogScannerPage(QWidget):
    def __init__(self, parent=None):
        super().__init__(parent)
        self._patterns = dict(DEFAULT_PATTERNS)
        self._nfa_trans = {}
        self._nfa_accept = set()
        self._accept_to_kw = {}
        self._dfa_trans = {}
        self._dfa_accept = {}
        self._min_trans = {}
        self._min_accept = {}
        self._min_states = 0

        self._build_ui()
        self._rebuild_automata()

    def _build_ui(self):
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        tabs = QTabWidget()

        # Tab 1: Patterns
        tab1 = QWidget()
        self._build_patterns_tab(tab1)
        tabs.addTab(tab1, "Patterns")

        # Tab 2: Scanner
        tab2 = QWidget()
        self._build_scanner_tab(tab2)
        tabs.addTab(tab2, "Scanner")

        # Tab 3: NFA
        tab3 = QWidget()
        self._build_nfa_tab(tab3)
        tabs.addTab(tab3, "NFA")

        # Tab 4: DFA
        tab4 = QWidget()
        self._build_dfa_tab(tab4)
        tabs.addTab(tab4, "DFA")

        layout.addWidget(tabs)

    def _build_patterns_tab(self, parent):
        layout = QVBoxLayout(parent)

        # Pattern table
        self._pattern_table = QTableWidget()
        self._pattern_table.setColumnCount(3)
        self._pattern_table.setHorizontalHeaderLabels(["Keyword", "Regex", "Example"])
        self._pattern_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._pattern_table.verticalHeader().setVisible(False)
        self._pattern_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self._update_pattern_table()
        layout.addWidget(self._pattern_table)

        # Stats + rebuild
        bottom = QHBoxLayout()
        self._stats_label = QLabel("")
        self._stats_label.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 12px;")
        bottom.addWidget(self._stats_label)
        bottom.addStretch()
        btn_rebuild = QPushButton("Rebuild Automata")
        btn_rebuild.clicked.connect(self._rebuild_automata)
        bottom.addWidget(btn_rebuild)
        layout.addLayout(bottom)

    def _build_scanner_tab(self, parent):
        layout = QVBoxLayout(parent)

        splitter = QSplitter(Qt.Orientation.Horizontal)

        # Left: input
        input_group = QWidget()
        il = QVBoxLayout(input_group)
        il.setContentsMargins(0, 0, 0, 0)

        input_toolbar = QHBoxLayout()
        btn_example = QPushButton("Load Example")
        btn_example.clicked.connect(lambda: self._log_input.setPlainText(EXAMPLE_LOGS))
        input_toolbar.addWidget(btn_example)
        btn_open = QPushButton("Open Log")
        btn_open.clicked.connect(self._open_log)
        input_toolbar.addWidget(btn_open)
        input_toolbar.addStretch()
        il.addLayout(input_toolbar)

        self._log_input = QPlainTextEdit()
        self._log_input.setPlaceholderText("Paste log text here...")
        self._log_input.setFont(QFont("Cascadia Code, monospace", 11))
        self._log_highlighter = LogHighlighter(self._log_input.document())
        il.addWidget(self._log_input)

        btn_scan = QPushButton("Scan")
        btn_scan.setProperty("primary", True)
        btn_scan.clicked.connect(self._scan)
        il.addWidget(btn_scan)

        splitter.addWidget(input_group)

        # Right: output
        output_group = QWidget()
        ol = QVBoxLayout(output_group)
        ol.setContentsMargins(0, 0, 0, 0)

        self._result_table = QTableWidget()
        self._result_table.setColumnCount(5)
        self._result_table.setHorizontalHeaderLabels(["Line", "Keyword", "Matched", "Start", "End"])
        self._result_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._result_table.verticalHeader().setVisible(False)
        self._result_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        ol.addWidget(self._result_table)

        self._scan_info = QLabel("")
        self._scan_info.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 12px;")
        ol.addWidget(self._scan_info)

        splitter.addWidget(output_group)
        splitter.setSizes([500, 500])
        layout.addWidget(splitter)

    def _build_nfa_tab(self, parent):
        layout = QVBoxLayout(parent)
        self._nfa_table = QTableWidget()
        self._nfa_table.setColumnCount(4)
        self._nfa_table.setHorizontalHeaderLabels(["State", "Input", "Target", "Type"])
        self._nfa_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._nfa_table.verticalHeader().setVisible(False)
        self._nfa_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        layout.addWidget(self._nfa_table)

    def _build_dfa_tab(self, parent):
        layout = QVBoxLayout(parent)
        dfa_tabs = QTabWidget()

        self._orig_dfa_table = QTableWidget()
        self._orig_dfa_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._orig_dfa_table.verticalHeader().setVisible(False)
        self._orig_dfa_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        dfa_tabs.addTab(self._orig_dfa_table, "Original DFA")

        self._min_dfa_table = QTableWidget()
        self._min_dfa_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self._min_dfa_table.verticalHeader().setVisible(False)
        self._min_dfa_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        dfa_tabs.addTab(self._min_dfa_table, "Minimized DFA")

        layout.addWidget(dfa_tabs)

    def _update_pattern_table(self):
        self._pattern_table.setRowCount(len(self._patterns))
        for i, (kw, (regex, example)) in enumerate(self._patterns.items()):
            self._pattern_table.setItem(i, 0, QTableWidgetItem(kw))
            self._pattern_table.setItem(i, 1, QTableWidgetItem(regex))
            self._pattern_table.setItem(i, 2, QTableWidgetItem(example))

    def _rebuild_automata(self):
        # Build NFA (extract regex from (regex, example) tuples)
        regex_patterns = {kw: regex for kw, (regex, _) in self._patterns.items()}
        start, accepts, trans, a2k = build_combined_nfa(regex_patterns)
        self._nfa_trans = trans
        self._nfa_accept = accepts
        self._accept_to_kw = a2k

        # NFA → DFA
        dfa_trans, dfa_accept = subset_construction(start, accepts, trans, a2k)
        self._dfa_trans = dfa_trans
        self._dfa_accept = dfa_accept

        # Minimize DFA
        m_trans, m_accept, m_count = minimize_dfa(dfa_trans, dfa_accept, len(dfa_trans))
        self._min_trans = m_trans
        self._min_accept = m_accept
        self._min_states = m_count

        # Update stats
        self._stats_label.setText(
            f"NFA: {len(trans)} states | DFA: {len(dfa_trans)} states | Minimized: {m_count} states"
        )

        # Update NFA table
        rows = []
        for state in sorted(trans.keys()):
            for sym, targets in sorted(trans[state].items()):
                for t in sorted(targets):
                    typ = ""
                    if state == start:
                        typ = "START"
                    if state in accepts:
                        typ = f"ACCEPT({a2k[state]})"
                    rows.append((state, sym, t, typ))
        self._nfa_table.setRowCount(len(rows))
        for i, (s, sym, t, typ) in enumerate(rows):
            self._nfa_table.setItem(i, 0, QTableWidgetItem(str(s)))
            self._nfa_table.setItem(i, 1, QTableWidgetItem(sym if sym != 'ε' else 'ε (epsilon)'))
            self._nfa_table.setItem(i, 2, QTableWidgetItem(str(t)))
            self._nfa_table.setItem(i, 3, QTableWidgetItem(typ))

        # Update DFA tables
        self._populate_dfa_table(self._orig_dfa_table, dfa_trans, dfa_accept)
        self._populate_dfa_table(self._min_dfa_table, m_trans, m_accept)

    def _populate_dfa_table(self, table, dfa_trans, dfa_accept):
        alphabet = set()
        for t in dfa_trans.values():
            alphabet.update(t.keys())
        alphabet = sorted(alphabet)

        cols = ["State"] + alphabet + ["Accept"]
        table.setColumnCount(len(cols))
        table.setHorizontalHeaderLabels(cols)
        table.setRowCount(len(dfa_trans))

        for row_idx, state in enumerate(sorted(dfa_trans.keys())):
            table.setItem(row_idx, 0, QTableWidgetItem(str(state)))
            for col_idx, sym in enumerate(alphabet):
                target = dfa_trans[state].get(sym)
                table.setItem(row_idx, col_idx + 1, QTableWidgetItem(str(target) if target is not None else ""))
            kw = dfa_accept.get(state, "")
            table.setItem(row_idx, len(cols) - 1, QTableWidgetItem(kw))

    def _scan(self):
        text = self._log_input.toPlainText()
        matches = scan_with_dfa(self._min_trans, self._min_accept, text)
        self._log_highlighter.set_matches(matches)

        self._result_table.setRowCount(len(matches))
        for i, m in enumerate(matches):
            self._result_table.setItem(i, 0, QTableWidgetItem(str(m["line"])))
            kw_item = QTableWidgetItem(m["keyword"])
            kw_item.setForeground(QColor(KEYWORD_COLORS.get(m["keyword"], MD3.ON_SURFACE)))
            kw_item.setFont(QFont("Cascadia Code", 11, QFont.Weight.Bold))
            self._result_table.setItem(i, 1, kw_item)
            self._result_table.setItem(i, 2, QTableWidgetItem(m["text"]))
            self._result_table.setItem(i, 3, QTableWidgetItem(str(m["start"])))
            self._result_table.setItem(i, 4, QTableWidgetItem(str(m["end"])))

        self._scan_info.setText(f"Found {len(matches)} matches")

    def _open_log(self):
        path, _ = QFileDialog.getOpenFileName(self, "Open Log File", "", "Log (*.log *.txt);;All (*)")
        if path:
            try:
                from pathlib import Path
                self._log_input.setPlainText(Path(path).read_text(encoding="utf-8"))
            except OSError:
                pass
