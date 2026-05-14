"""
Shared widgets for Mini-C Compiler Suite.
CodeEditor, syntax highlighters, output/problem panels.
"""

from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QTextEdit, QPlainTextEdit, QFrame, QLabel,
)
from PySide6.QtCore import Qt, QRect, QSize, QRegularExpression, Signal
from PySide6.QtGui import (
    QColor, QFont, QPainter, QTextFormat, QSyntaxHighlighter,
    QTextCharFormat, QTextCursor, QPalette,
)

from .theme import MD3


# ---------------------------------------------------------------------------
# Line-number area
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
# Code editor with line numbers, auto-indent, current-line highlight
# ---------------------------------------------------------------------------
class CodeEditor(QPlainTextEdit):
    """Enhanced plain-text editor with line numbers and auto-indent."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._line_number_area = LineNumberArea(self)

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
        self._apply_palette()

    def _apply_palette(self):
        pal = self.palette()
        pal.setColor(QPalette.ColorRole.Base, QColor(MD3.SURFACE_CONTAINER_LOWEST))
        pal.setColor(QPalette.ColorRole.Text, QColor(MD3.ON_SURFACE))
        pal.setColor(QPalette.ColorRole.Highlight, QColor(MD3.PRIMARY_CONTAINER))
        pal.setColor(QPalette.ColorRole.HighlightedText, QColor(MD3.ON_PRIMARY_CONTAINER))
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
        painter.fillRect(event.rect(), QColor(MD3.SURFACE_CONTAINER))

        block = self.firstVisibleBlock()
        block_number = block.blockNumber()
        top = round(self.blockBoundingGeometry(block).translated(self.contentOffset()).top())
        bottom = top + round(self.blockBoundingRect(block).height())

        current_line = self.textCursor().blockNumber()

        while block.isValid() and top <= event.rect().bottom():
            if block.isVisible() and bottom >= event.rect().top():
                number = str(block_number + 1)
                if block_number == current_line:
                    painter.setPen(QColor(MD3.ON_SURFACE))
                    font = painter.font()
                    font.setBold(True)
                    painter.setFont(font)
                else:
                    painter.setPen(QColor(MD3.ON_SURFACE_VARIANT))
                    font = painter.font()
                    font.setBold(False)
                    painter.setFont(font)

                painter.drawText(
                    0, top,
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
            sel.format.setBackground(QColor(MD3.SURFACE_CONTAINER_HIGH))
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

            indent = ""
            for ch in block_text:
                if ch in (" ", "\t"):
                    indent += ch
                else:
                    break

            stripped = block_text.rstrip()
            if stripped.endswith("{"):
                indent += "    "

            super().keyPressEvent(event)
            self.insertPlainText(indent)
            return

        if event.text() == "}":
            cursor = self.textCursor()
            block_text = cursor.block().text()
            leading = ""
            for ch in block_text:
                if ch in (" ", "\t"):
                    leading += ch
                else:
                    break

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
# Mini-C syntax highlighter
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
        kw_format      = self._make_format(MD3.SYN_KEYWORD, bold=True)
        type_format     = self._make_format(MD3.SYN_TYPE, bold=True)
        func_format     = self._make_format(MD3.SYN_FUNCTION)
        string_format   = self._make_format(MD3.SYN_STRING)
        number_format   = self._make_format(MD3.SYN_NUMBER)
        comment_format  = self._make_format(MD3.SYN_COMMENT, italic=True)
        operator_format = self._make_format(MD3.SYN_OPERATOR)

        keywords = r"\b(if|else|while|for|return|break|continue|print|input)\b"
        self._rules.append((QRegularExpression(keywords), kw_format, 0))

        types = r"\b(int|float|void)\b"
        self._rules.append((QRegularExpression(types), type_format, 0))

        self._rules.append((QRegularExpression(r"\b([a-zA-Z_]\w*)\s*(?=\()"), func_format, 0))
        self._rules.append((QRegularExpression(r"\b[0-9]+\b"), number_format, 0))
        self._rules.append((QRegularExpression(r"\b[0-9]*\.[0-9]+\b"), number_format, 0))
        self._rules.append((QRegularExpression(r"[+\-*/%=<>!&|]+"), operator_format, 0))
        self._rules.append((QRegularExpression(r'"[^"]*"'), string_format, 0))
        self._rules.append((QRegularExpression(r"//[^\n]*"), comment_format, 0))

        self._comment_start = QRegularExpression(r"/\*")
        self._comment_end = QRegularExpression(r"\*/")
        self._comment_format = comment_format

    def highlightBlock(self, text: str):
        for pattern, fmt, group in self._rules:
            it = pattern.globalMatch(text)
            while it.hasNext():
                match = it.next()
                start = match.capturedStart(group)
                length = match.capturedLength(group)
                self.setFormat(start, length, fmt)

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
            next_match = self._comment_start.match(text, start_index + length)
            start_index = next_match.capturedStart() if next_match.hasMatch() else -1


# ---------------------------------------------------------------------------
# IR (three-address code) syntax highlighter
# ---------------------------------------------------------------------------
class IRHighlighter(QSyntaxHighlighter):
    """Syntax highlighter for three-address code / IR."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._current_line = -1

    def set_current_line(self, line: int):
        self._current_line = line
        self.rehighlight()

    def highlightBlock(self, text: str):
        # Line number prefix
        num_match = QRegularExpression(r"^\d+:").match(text)
        if num_match.hasMatch():
            fmt = QTextCharFormat()
            fmt.setForeground(QColor(MD3.ON_SURFACE_VARIANT))
            self.setFormat(0, num_match.capturedLength(), fmt)

        # Labels
        label_match = QRegularExpression(r"\b(LABEL \w+|L\d+:)").globalMatch(text)
        while label_match.hasNext():
            m = label_match.next()
            fmt = QTextCharFormat()
            fmt.setForeground(QColor(MD3.SYN_TYPE))
            fmt.setFontWeight(QFont.Weight.Bold)
            self.setFormat(m.capturedStart(), m.capturedLength(), fmt)

        # Keywords
        kw_match = QRegularExpression(
            r"\b(function|end|param|return|goto|if|call|print|LABEL)\b"
        ).globalMatch(text)
        while kw_match.hasNext():
            m = kw_match.next()
            fmt = QTextCharFormat()
            fmt.setForeground(QColor(MD3.SYN_KEYWORD))
            fmt.setFontWeight(QFont.Weight.Bold)
            self.setFormat(m.capturedStart(), m.capturedLength(), fmt)

        # Temporaries
        tmp_match = QRegularExpression(r"\bt\d+\b").globalMatch(text)
        while tmp_match.hasNext():
            m = tmp_match.next()
            fmt = QTextCharFormat()
            fmt.setForeground(QColor(MD3.TERTIARY))
            self.setFormat(m.capturedStart(), m.capturedLength(), fmt)

        # Current line highlight
        if self.currentBlock().blockNumber() == self._current_line:
            fmt = QTextCharFormat()
            fmt.setBackground(QColor(MD3.PRIMARY_CONTAINER))
            self.setFormat(0, len(text), fmt)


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

        header = QFrame()
        header.setFixedHeight(32)
        header.setStyleSheet(f"background: {MD3.SURFACE_CONTAINER}; border-bottom: 1px solid {MD3.OUTLINE_VARIANT};")
        h_layout = QHBoxLayout(header)
        h_layout.setContentsMargins(12, 0, 12, 0)
        title = QLabel("Output")
        title.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 11px; font-weight: 700;")
        h_layout.addWidget(title)
        h_layout.addStretch()
        layout.addWidget(header)

        self._text = QTextEdit()
        self._text.setReadOnly(True)
        self._text.setFont(QFont("Cascadia Code, JetBrains Mono, Consolas, monospace", 11))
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
# Problem panel (errors / warnings)
# ---------------------------------------------------------------------------
class ProblemPanel(QWidget):
    """Bottom panel that shows compiler errors and warnings."""

    error_selected = Signal(int)

    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)

        header = QFrame()
        header.setFixedHeight(32)
        header.setStyleSheet(f"background: {MD3.SURFACE_CONTAINER}; border-bottom: 1px solid {MD3.OUTLINE_VARIANT};")
        h_layout = QHBoxLayout(header)
        h_layout.setContentsMargins(12, 0, 12, 0)

        self._title_label = QLabel("Problems")
        self._title_label.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 11px; font-weight: 700;")
        h_layout.addWidget(self._title_label)
        h_layout.addStretch()

        self._count_label = QLabel("")
        self._count_label.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 11px;")
        h_layout.addWidget(self._count_label)
        layout.addWidget(header)

        self._list = QTextEdit()
        self._list.setReadOnly(True)
        self._list.setFont(QFont("Cascadia Code, JetBrains Mono, Consolas, monospace", 10))
        layout.addWidget(self._list)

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
                f'<div style="color:{MD3.ON_SURFACE_VARIANT}; padding:12px;">No problems detected.</div>'
            )
            self._count_label.setText("")
            return

        parts = []
        for err in self._errors:
            if "Lexical error" in err or "Lex error" in err:
                icon_color = MD3.ERROR
                icon = "&#x2716;"
            elif "Parse error" in err:
                icon_color = MD3.WARNING
                icon = "&#x26A0;"
            elif "Semantic error" in err:
                icon_color = MD3.ERROR
                icon = "&#x2716;"
            elif "Runtime error" in err:
                icon_color = MD3.ERROR
                icon = "&#x2716;"
            else:
                icon_color = MD3.ON_SURFACE_VARIANT
                icon = "&#x25CF;"

            escaped = err.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            parts.append(
                f'<div style="padding:3px 4px;">'
                f'<span style="color:{icon_color};">{icon}</span> '
                f'<span style="color:{MD3.ON_SURFACE};">{escaped}</span>'
                f'</div>'
            )

        self._list.setHtml(
            f'<div style="background:{MD3.SURFACE_CONTAINER_LOWEST};">{"".join(parts)}</div>'
        )
        err_count = sum(1 for e in self._errors if "error" in e.lower())
        warn_count = len(self._errors) - err_count
        counts = []
        if err_count:
            counts.append(f'<span style="color:{MD3.ERROR};">{err_count} error(s)</span>')
        if warn_count:
            counts.append(f'<span style="color:{MD3.WARNING};">{warn_count} warning(s)</span>')
        self._count_label.setText(" | ".join(counts))
        self._count_label.setTextFormat(Qt.TextFormat.RichText)
