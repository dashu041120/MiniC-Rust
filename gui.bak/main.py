#!/usr/bin/env python3
"""Mini-C Compiler Suite — Entry point."""

import sys
import os


def main():
    os.environ.setdefault("QT_ENABLE_HIGHDPI_SCALING", "1")

    # Import here to allow standalone usage of this file
    from PySide6.QtWidgets import QApplication
    from gui.theme import md3_palette, md3_stylesheet
    from gui.app import MainWindow

    app = QApplication(sys.argv)
    app.setApplicationName("Mini-C Compiler Suite")
    app.setStyle("Fusion")
    app.setPalette(md3_palette())
    app.setStyleSheet(md3_stylesheet())

    window = MainWindow()
    window.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
