"""
Mini-C Compiler Suite — Main Application.
Single-window app with MD3 navigation rail sidebar.
"""

import sys
import os

from PySide6.QtWidgets import (
    QApplication, QMainWindow, QWidget, QVBoxLayout, QHBoxLayout,
    QStackedWidget, QPushButton, QLabel, QFrame, QSizePolicy,
)
from PySide6.QtCore import Qt, QSize
from PySide6.QtGui import QFont, QPalette, QColor, QIcon

from .theme import MD3, md3_palette, md3_stylesheet
from .ide_page import IDEPage
from .log_page import LogScannerPage
from .ir_page import IRConverterPage


# ---------------------------------------------------------------------------
# Navigation Rail (MD3 style sidebar)
# ---------------------------------------------------------------------------
class NavRail(QFrame):
    """Vertical navigation rail with icon-like buttons."""

    page_changed = Signal = None  # set dynamically

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setObjectName("NavRail")
        self.setFixedWidth(80)

        layout = QVBoxLayout(self)
        layout.setContentsMargins(4, 12, 4, 12)
        layout.setSpacing(4)

        # App icon/title
        title = QLabel("MC")
        title.setAlignment(Qt.AlignmentFlag.AlignCenter)
        title.setStyleSheet(f"""
            font-size: 22px;
            font-weight: 900;
            color: {MD3.PRIMARY};
            padding: 8px 0 16px 0;
        """)
        layout.addWidget(title)

        # Nav buttons
        self._buttons: list[QPushButton] = []
        self._current = 0

        items = [
            ("IDE", "Editor &\nVisualizer"),
            ("4.1", "Log\nScanner"),
            ("4.2", "IR\nConverter"),
        ]

        for i, (icon_text, label_text) in enumerate(items):
            btn = QPushButton()
            btn.setObjectName("NavButton")
            btn.setCheckable(True)
            btn.setFixedSize(64, 64)

            btn_layout = QVBoxLayout(btn)
            btn_layout.setContentsMargins(0, 6, 0, 6)
            btn_layout.setSpacing(2)
            btn_layout.setAlignment(Qt.AlignmentFlag.AlignCenter)

            icon_label = QLabel(icon_text)
            icon_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
            icon_label.setStyleSheet(f"font-size: 16px; font-weight: 900; background: transparent;")
            btn_layout.addWidget(icon_label)

            sub_label = QLabel(label_text)
            sub_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
            sub_label.setStyleSheet(f"font-size: 9px; background: transparent;")
            btn_layout.addWidget(sub_label)

            btn.clicked.connect(lambda checked, idx=i: self._select(idx))
            layout.addWidget(btn)
            self._buttons.append(btn)

        layout.addStretch()

        # Version label
        ver = QLabel("v1.0")
        ver.setAlignment(Qt.AlignmentFlag.AlignCenter)
        ver.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; font-size: 9px; padding: 8px 0;")
        layout.addWidget(ver)

        self._select(0)

    def _select(self, idx: int):
        self._current = idx
        for i, btn in enumerate(self._buttons):
            btn.setChecked(i == idx)
        # Notify parent via property change
        if hasattr(self, '_callback') and self._callback:
            self._callback(idx)

    def set_callback(self, callback):
        self._callback = callback


# ---------------------------------------------------------------------------
# Main Window
# ---------------------------------------------------------------------------
class MainWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("Mini-C Compiler Suite")
        self.setMinimumSize(1200, 800)
        self.resize(1400, 900)

        central = QWidget()
        self.setCentralWidget(central)
        main_layout = QHBoxLayout(central)
        main_layout.setContentsMargins(0, 0, 0, 0)
        main_layout.setSpacing(0)

        # Navigation rail
        self._nav = NavRail()
        main_layout.addWidget(self._nav)

        # Content area
        content = QWidget()
        content_layout = QVBoxLayout(content)
        content_layout.setContentsMargins(0, 0, 0, 0)
        content_layout.setSpacing(0)

        # Top bar
        topbar = QFrame()
        topbar.setObjectName("TopBar")
        topbar.setFixedHeight(48)
        tb_layout = QHBoxLayout(topbar)
        tb_layout.setContentsMargins(16, 0, 16, 0)

        self._page_title = QLabel("IDE & Visualizer")
        self._page_title.setObjectName("TopBarTitle")
        tb_layout.addWidget(self._page_title)
        tb_layout.addStretch()

        content_layout.addWidget(topbar)

        # Stacked pages
        self._stack = QStackedWidget()

        self._ide_page = IDEPage()
        self._log_page = LogScannerPage()
        self._ir_page = IRConverterPage()

        self._stack.addWidget(self._ide_page)
        self._stack.addWidget(self._log_page)
        self._stack.addWidget(self._ir_page)

        content_layout.addWidget(self._stack)
        main_layout.addWidget(content)

        # Status bar
        self._statusbar = self.statusBar()
        self._statusbar.showMessage("Ready")

        self._pos_label = QLabel("")
        self._pos_label.setStyleSheet(f"color: {MD3.ON_SURFACE_VARIANT}; padding-right: 12px;")
        self._statusbar.addPermanentWidget(self._pos_label)

        # Connect navigation
        self._nav.set_callback(self._switch_page)

        # Track editor cursor position
        self._ide_page._editor.cursorPositionChanged.connect(self._update_cursor_pos)

    def _switch_page(self, idx: int):
        self._stack.setCurrentIndex(idx)
        titles = ["IDE & Visualizer", "4.1 Log Scanner", "4.2 IR Converter"]
        self._page_title.setText(titles[idx] if idx < len(titles) else "")

    def _update_cursor_pos(self):
        cursor = self._ide_page._editor.textCursor()
        line = cursor.blockNumber() + 1
        col = cursor.columnNumber() + 1
        self._pos_label.setText(f"Ln {line}, Col {col}")

    def closeEvent(self, event):
        self._ide_page.shutdown_lsp()
        super().closeEvent(event)


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------
def main():
    os.environ.setdefault("QT_ENABLE_HIGHDPI_SCALING", "1")

    app = QApplication(sys.argv)
    app.setApplicationName("Mini-C Compiler Suite")
    app.setStyle("Fusion")
    app.setPalette(md3_palette())
    app.setStyleSheet(md3_stylesheet())

    window = MainWindow()
    window.show()
    sys.exit(app.exec())
