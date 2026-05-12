"""
Material Design 3 Expressive — Dark Theme for Mini-C Compiler Suite.

Color tokens based on M3 dark color scheme with purple primary.
"""


class MD3:
    """MD3 design tokens."""

    # --- Surfaces ---
    BG              = "#1C1B1F"
    SURFACE         = "#1C1B1F"
    SURFACE_DIM     = "#141218"
    SURFACE_BRIGHT  = "#3B383E"
    SURFACE_CONTAINER_LOWEST  = "#0F0D13"
    SURFACE_CONTAINER_LOW     = "#1D1B20"
    SURFACE_CONTAINER         = "#211F26"
    SURFACE_CONTAINER_HIGH    = "#2B2930"
    SURFACE_CONTAINER_HIGHEST = "#36343B"
    SURFACE_VARIANT  = "#49454F"
    ON_SURFACE       = "#E6E0E9"
    ON_SURFACE_VARIANT = "#CAC4D0"

    # --- Primary ---
    PRIMARY          = "#D0BCFF"
    PRIMARY_CONTAINER = "#4F378B"
    ON_PRIMARY       = "#381E72"
    ON_PRIMARY_CONTAINER = "#EADDFF"

    # --- Secondary ---
    SECONDARY        = "#CCC2DC"
    SECONDARY_CONTAINER = "#4A4458"
    ON_SECONDARY     = "#332D41"
    ON_SECONDARY_CONTAINER = "#E8DEF8"

    # --- Tertiary ---
    TERTIARY         = "#EFB8C8"
    TERTIARY_CONTAINER = "#633B48"
    ON_TERTIARY      = "#492532"
    ON_TERTIARY_CONTAINER = "#FFD8E4"

    # --- Error ---
    ERROR            = "#F2B8B5"
    ERROR_CONTAINER  = "#8C1D18"
    ON_ERROR         = "#601410"
    ON_ERROR_CONTAINER = "#F9DEDC"

    # --- Outline ---
    OUTLINE          = "#938F99"
    OUTLINE_VARIANT  = "#49454F"

    # --- Inverse ---
    INVERSE_SURFACE  = "#E6E0E9"
    INVERSE_ON_SURFACE = "#322F35"
    INVERSE_PRIMARY  = "#6750A4"

    # --- Scrim / Shadow ---
    SCRIM            = "#000000"
    SHADOW           = "#000000"

    # --- Syntax highlighting (for code editors) ---
    SYN_KEYWORD      = "#D0BCFF"     # primary
    SYN_TYPE         = "#89B4FA"     # blue
    SYN_FUNCTION     = "#A6E3A1"     # green
    SYN_STRING       = "#F9E2AF"     # yellow
    SYN_NUMBER       = "#FAB387"     # peach
    SYN_COMMENT      = "#6C7086"     # overlay0
    SYN_OPERATOR     = "#89DCEB"     # sky
    SYN_PREPROCESSOR = "#F38BA8"     # red

    # --- Semantic colors ---
    SUCCESS          = "#A6E3A1"
    WARNING          = "#F9E2AF"

    # --- Geometry ---
    RADIUS_SMALL     = 8
    RADIUS_MEDIUM    = 12
    RADIUS_LARGE     = 16
    RADIUS_XLARGE    = 28
    RADIUS_FULL      = 9999

    SPACING_XS       = 4
    SPACING_SM       = 8
    SPACING_MD       = 12
    SPACING_LG       = 16
    SPACING_XL       = 24


def md3_palette():
    """Return a QPalette configured with MD3 dark colors."""
    from PySide6.QtGui import QPalette, QColor
    p = QPalette()
    p.setColor(QPalette.ColorRole.Window,           QColor(MD3.BG))
    p.setColor(QPalette.ColorRole.WindowText,       QColor(MD3.ON_SURFACE))
    p.setColor(QPalette.ColorRole.Base,             QColor(MD3.SURFACE_CONTAINER_LOW))
    p.setColor(QPalette.ColorRole.AlternateBase,    QColor(MD3.SURFACE_CONTAINER))
    p.setColor(QPalette.ColorRole.ToolTipBase,      QColor(MD3.SURFACE_CONTAINER_HIGH))
    p.setColor(QPalette.ColorRole.ToolTipText,      QColor(MD3.ON_SURFACE))
    p.setColor(QPalette.ColorRole.Text,             QColor(MD3.ON_SURFACE))
    p.setColor(QPalette.ColorRole.Button,           QColor(MD3.SURFACE_CONTAINER))
    p.setColor(QPalette.ColorRole.ButtonText,       QColor(MD3.ON_SURFACE))
    p.setColor(QPalette.ColorRole.BrightText,       QColor(MD3.ERROR))
    p.setColor(QPalette.ColorRole.Link,             QColor(MD3.PRIMARY))
    p.setColor(QPalette.ColorRole.Highlight,        QColor(MD3.PRIMARY_CONTAINER))
    p.setColor(QPalette.ColorRole.HighlightedText,  QColor(MD3.ON_PRIMARY_CONTAINER))
    return p


def md3_stylesheet() -> str:
    """Return a complete MD3 dark-mode QSS stylesheet."""
    S = MD3
    return f"""
    /* ── Global ── */
    * {{
        font-family: "Cascadia Code", "JetBrains Mono", "Fira Code", "Noto Sans SC",
                     "Noto Sans", "Segoe UI", "Roboto", sans-serif;
        font-size: 13px;
    }}

    QMainWindow {{
        background: {S.BG};
    }}

    QWidget {{
        background: transparent;
        color: {S.ON_SURFACE};
    }}

    /* ── Navigation Rail (sidebar) ── */
    QFrame#NavRail {{
        background: {S.SURFACE_CONTAINER_LOW};
        border-right: 1px solid {S.OUTLINE_VARIANT};
    }}

    QPushButton#NavButton {{
        background: transparent;
        border: none;
        border-radius: {S.RADIUS_LARGE}px;
        padding: 14px 8px;
        color: {S.ON_SURFACE_VARIANT};
        font-size: 11px;
        font-weight: 500;
        min-width: 56px;
    }}
    QPushButton#NavButton:hover {{
        background: {S.SURFACE_CONTAINER_HIGH};
    }}
    QPushButton#NavButton:checked {{
        background: {S.SECONDARY_CONTAINER};
        color: {S.ON_SECONDARY_CONTAINER};
        font-weight: 700;
    }}

    /* ── Top App Bar ── */
    QFrame#TopBar {{
        background: {S.SURFACE_CONTAINER};
        border-bottom: 1px solid {S.OUTLINE_VARIANT};
    }}
    QLabel#TopBarTitle {{
        font-size: 18px;
        font-weight: 700;
        color: {S.ON_SURFACE};
    }}

    /* ── Buttons ── */
    QPushButton {{
        background: {S.SURFACE_CONTAINER_HIGH};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_FULL}px;
        padding: 6px 16px;
        font-weight: 600;
        font-size: 12px;
    }}
    QPushButton:hover {{
        background: {S.SURFACE_VARIANT};
        border-color: {S.OUTLINE};
    }}
    QPushButton:pressed {{
        background: {S.SURFACE_CONTAINER_HIGHEST};
    }}
    QPushButton:disabled {{
        color: {S.ON_SURFACE_VARIANT};
        background: {S.SURFACE_CONTAINER};
        border-color: {S.SURFACE_VARIANT};
    }}

    /* Filled / Primary button */
    QPushButton#PrimaryButton,
    QPushButton[primary="true"] {{
        background: {S.PRIMARY_CONTAINER};
        color: {S.ON_PRIMARY_CONTAINER};
        border: none;
    }}
    QPushButton#PrimaryButton:hover,
    QPushButton[primary="true"]:hover {{
        background: {S.PRIMARY};
        color: {S.ON_PRIMARY};
    }}

    /* Tonal button */
    QPushButton#TonalButton {{
        background: {S.SECONDARY_CONTAINER};
        color: {S.ON_SECONDARY_CONTAINER};
        border: none;
    }}
    QPushButton#TonalButton:hover {{
        background: {S.SECONDARY};
        color: {S.ON_SECONDARY};
    }}

    /* Error / Danger button */
    QPushButton#ErrorButton {{
        background: {S.ERROR_CONTAINER};
        color: {S.ON_ERROR_CONTAINER};
        border: none;
    }}

    /* ── Tab Bar ── */
    QTabWidget::pane {{
        border: 1px solid {S.OUTLINE_VARIANT};
        background: {S.SURFACE};
        border-radius: {S.RADIUS_MEDIUM}px;
    }}
    QTabBar {{
        background: transparent;
    }}
    QTabBar::tab {{
        background: transparent;
        color: {S.ON_SURFACE_VARIANT};
        padding: 8px 16px;
        margin: 2px;
        border: none;
        border-radius: {S.RADIUS_FULL}px;
        font-weight: 600;
        font-size: 12px;
    }}
    QTabBar::tab:hover {{
        background: {S.SURFACE_CONTAINER_HIGH};
        color: {S.ON_SURFACE};
    }}
    QTabBar::tab:selected {{
        background: {S.SECONDARY_CONTAINER};
        color: {S.ON_SECONDARY_CONTAINER};
    }}

    /* ── Text Edit / Plain Text Edit ── */
    QTextEdit, QPlainTextEdit {{
        background: {S.SURFACE_CONTAINER_LOWEST};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_MEDIUM}px;
        padding: 4px;
        selection-background-color: {S.PRIMARY_CONTAINER};
        selection-color: {S.ON_PRIMARY_CONTAINER};
    }}
    QTextEdit:focus, QPlainTextEdit:focus {{
        border-color: {S.PRIMARY};
    }}

    /* ── Line Edit ── */
    QLineEdit {{
        background: {S.SURFACE_CONTAINER_LOW};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_SMALL}px;
        padding: 6px 12px;
    }}
    QLineEdit:focus {{
        border-color: {S.PRIMARY};
    }}

    /* ── Combo Box ── */
    QComboBox {{
        background: {S.SURFACE_CONTAINER};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_SMALL}px;
        padding: 6px 12px;
        font-weight: 500;
    }}
    QComboBox:hover {{
        border-color: {S.OUTLINE};
    }}
    QComboBox::drop-down {{
        border: none;
        width: 24px;
    }}
    QComboBox QAbstractItemView {{
        background: {S.SURFACE_CONTAINER_HIGH};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_SMALL}px;
        selection-background-color: {S.SECONDARY_CONTAINER};
        selection-color: {S.ON_SECONDARY_CONTAINER};
    }}

    /* ── Table ── */
    QTableWidget, QTableView {{
        background: {S.SURFACE_CONTAINER_LOWEST};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_MEDIUM}px;
        gridline-color: {S.SURFACE_VARIANT};
        selection-background-color: {S.SECONDARY_CONTAINER};
        selection-color: {S.ON_SECONDARY_CONTAINER};
    }}
    QHeaderView::section {{
        background: {S.SURFACE_CONTAINER_HIGH};
        color: {S.PRIMARY};
        border: none;
        border-bottom: 1px solid {S.OUTLINE_VARIANT};
        padding: 6px 8px;
        font-weight: 700;
        font-size: 11px;
    }}

    /* ── Tree View ── */
    QTreeWidget, QTreeView {{
        background: {S.SURFACE_CONTAINER_LOWEST};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_MEDIUM}px;
        selection-background-color: {S.SECONDARY_CONTAINER};
        selection-color: {S.ON_SECONDARY_CONTAINER};
    }}

    /* ── Scroll Bar ── */
    QScrollBar:vertical {{
        background: transparent;
        width: 10px;
        border: none;
    }}
    QScrollBar::handle:vertical {{
        background: {S.SURFACE_VARIANT};
        min-height: 32px;
        border-radius: 5px;
        margin: 2px;
    }}
    QScrollBar::handle:vertical:hover {{
        background: {S.OUTLINE};
    }}
    QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{
        height: 0;
    }}
    QScrollBar:horizontal {{
        background: transparent;
        height: 10px;
        border: none;
    }}
    QScrollBar::handle:horizontal {{
        background: {S.SURFACE_VARIANT};
        min-width: 32px;
        border-radius: 5px;
        margin: 2px;
    }}
    QScrollBar::handle:horizontal:hover {{
        background: {S.OUTLINE};
    }}
    QScrollBar::add-line:horizontal, QScrollBar::sub-line:horizontal {{
        width: 0;
    }}

    /* ── Splitter ── */
    QSplitter::handle {{
        background: {S.SURFACE_VARIANT};
    }}
    QSplitter::handle:horizontal {{
        width: 2px;
    }}
    QSplitter::handle:vertical {{
        height: 2px;
    }}

    /* ── Status Bar ── */
    QStatusBar {{
        background: {S.SURFACE_CONTAINER_LOW};
        color: {S.ON_SURFACE_VARIANT};
        border-top: 1px solid {S.OUTLINE_VARIANT};
        font-size: 11px;
    }}

    /* ── Menu ── */
    QMenuBar {{
        background: {S.SURFACE_CONTAINER};
        color: {S.ON_SURFACE};
        border-bottom: 1px solid {S.OUTLINE_VARIANT};
    }}
    QMenuBar::item:selected {{
        background: {S.SURFACE_CONTAINER_HIGH};
    }}
    QMenu {{
        background: {S.SURFACE_CONTAINER_HIGH};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_SMALL}px;
        padding: 4px;
    }}
    QMenu::item {{
        padding: 6px 24px;
        border-radius: {S.RADIUS_SMALL}px;
    }}
    QMenu::item:selected {{
        background: {S.SECONDARY_CONTAINER};
        color: {S.ON_SECONDARY_CONTAINER};
    }}

    /* ── Tool Tip ── */
    QToolTip {{
        background: {S.SURFACE_CONTAINER_HIGHEST};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_SMALL}px;
        padding: 4px 8px;
    }}

    /* ── Group Box ── */
    QGroupBox {{
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_MEDIUM}px;
        margin-top: 12px;
        padding-top: 16px;
        font-weight: 600;
    }}
    QGroupBox::title {{
        subcontrol-origin: margin;
        left: 12px;
        padding: 0 6px;
        color: {S.PRIMARY};
    }}

    /* ── Spin Box ── */
    QSpinBox {{
        background: {S.SURFACE_CONTAINER_LOW};
        color: {S.ON_SURFACE};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_SMALL}px;
        padding: 4px;
    }}

    /* ── Check Box ── */
    QCheckBox {{
        color: {S.ON_SURFACE};
        spacing: 8px;
    }}
    QCheckBox::indicator {{
        width: 18px;
        height: 18px;
        border: 2px solid {S.OUTLINE};
        border-radius: 4px;
        background: transparent;
    }}
    QCheckBox::indicator:checked {{
        background: {S.PRIMARY};
        border-color: {S.PRIMARY};
    }}

    /* ── Radio Button ── */
    QRadioButton {{
        color: {S.ON_SURFACE};
        spacing: 8px;
    }}
    QRadioButton::indicator {{
        width: 18px;
        height: 18px;
        border: 2px solid {S.OUTLINE};
        border-radius: 10px;
        background: transparent;
    }}
    QRadioButton::indicator:checked {{
        background: {S.PRIMARY};
        border-color: {S.PRIMARY};
    }}

    /* ── Progress Bar ── */
    QProgressBar {{
        background: {S.SURFACE_VARIANT};
        border-radius: {S.RADIUS_FULL}px;
        text-align: center;
        color: {S.ON_SURFACE};
        height: 8px;
    }}
    QProgressBar::chunk {{
        background: {S.PRIMARY};
        border-radius: {S.RADIUS_FULL}px;
    }}

    /* ── Graphics View (for CFG) ── */
    QGraphicsView {{
        background: {S.SURFACE_CONTAINER_LOWEST};
        border: 1px solid {S.OUTLINE_VARIANT};
        border-radius: {S.RADIUS_MEDIUM}px;
    }}

    /* ── Toolbar ── */
    QToolBar {{
        background: {S.SURFACE_CONTAINER};
        border: none;
        spacing: 4px;
        padding: 4px;
    }}
    QToolBar::separator {{
        width: 1px;
        background: {S.OUTLINE_VARIANT};
        margin: 4px 6px;
    }}
    """
