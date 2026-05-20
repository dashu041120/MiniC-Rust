import re

with open("编译原理课程设计报告.typ", "r", encoding="utf-8") as f:
    content = f.read()

# Remove the hardcoded "图 X  " and "表 Y  " from captions
# The regex looks for `caption: text(size: 9pt)[表 1  XXX]` and replaces it with `caption: text(size: 9pt)[XXX]`
content = re.sub(r'caption: text\(size: 9pt\)\[(表|图)\s*\d+\s*(.*?)\]', r'caption: text(size: 9pt)[\2]', content)

# To configure tables to have captions on top, we need to add a global setting.
# The user wants heading numbering: `#set heading(numbering: "1.1")`
# And table caption position: `#show figure.where(kind: table): set figure.caption(position: top)`

# Add the new settings below the existing `#show figure: set block(breakable: true)`
settings_addition = """
// 允许包含表格的图表跨页，并且保持表头
#show figure: set block(breakable: true)

// 表格标题位于上方
#show figure.where(kind: table): set figure.caption(position: top)

// 章节自动编号
#set heading(numbering: "1.1")
"""

content = content.replace("// 允许包含表格的图表跨页，并且保持表头\n#show figure: set block(breakable: true)", settings_addition.strip())

with open("编译原理课程设计报告.typ", "w", encoding="utf-8") as f:
    f.write(content)

