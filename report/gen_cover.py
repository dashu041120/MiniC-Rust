import re

with open("编译原理课程设计报告.typ", "r", encoding="utf-8") as f:
    lines = f.readlines()

new_cover = """// ===== 封面 =====
#align(center)[
  #v(1cm)
  #text(font: ("Noto Sans CJK SC", "Times New Roman"), size: 32pt)[
    #underline(offset: 4pt)[《编译原理》] #underline(offset: 4pt)[课程设计报] \\
    #underline(offset: 4pt)[告]
  ]
  #v(0.5cm)
  #text(size: 16pt)[
    25—26学年 #h(1em) #underline(offset: 4pt)[第二学期]
  ]
  
  #v(2cm)
  
  #grid(
    columns: (120pt, 250pt),
    row-gutter: 18pt,
    align: (right, center),
    text(size: 14pt)[学#h(0.5em)院（系）：], text(size: 14pt)[#underline(offset: 4pt)[#h(1em)计算机科学与工程学院#h(1em)]],
    text(size: 14pt)[班#h(2em)级：], text(size: 14pt, fill: red)[#underline(offset: 4pt, stroke: black)[#h(4em)写全称#h(4em)]],
    text(size: 14pt)[学#h(2em)号：], text(size: 14pt, fill: red)[#underline(offset: 4pt, stroke: black)[#h(4em)写全称#h(4em)]],
    text(size: 14pt)[姓#h(2em)名：], text(size: 14pt)[#underline(offset: 4pt)[#h(11em)]],
    text(size: 14pt)[指 导 教 师：], text(size: 14pt)[#underline(offset: 4pt)[#h(11em)]],
  )
  #v(1.5cm)
  #text(size: 14pt)[时#h(2em)间：#h(2em) 2026 年#h(1em)5 月]
]

#v(1cm)

#set table(stroke: 0.5pt + black)
#table(
  columns: (1fr, 60pt),
  align: (left + horizon, center + horizon),
  table.cell(align: center)[评分依据], table.cell(align: center)[成绩],
  [评分点1：能够对给定的简单语言设计其上下文无关文法和属性文法，对该语言的编译器进行分析，确定所设计的编译器的功能和应用环境，设计可行的设计方案。], [],
  [评分点2：能够选择合适的测试工具，设计多组测试数据测试所实现编译器的功能，并能正确评价所选工具和所实现的编译器的局限性], []
)

// ===== 第一章 课程设计目的 =====
= 课程设计目的

（1）利用离散数学和形式语言的基本知识，对给定的简单语言设计其上下文无关文法和属性文法，对该语言的编译器进行分析，确定所设计的编译器的功能和应用环境，设计可行的设计方案。

（2）选择合适的开发工具实现编译器的功能，并进行验证。

（3）选择合适的测试工具，设计多组测试数据测试所实现编译器的功能，评价所选工具和所实现编译器的局限性。

"""

# Find the indices to replace. Lines 51 to 88 inclusive.
start_idx = 0
for i, line in enumerate(lines):
    if line.startswith("// ===== 封面 ====="):
        start_idx = i
        break

end_idx = 0
for i, line in enumerate(lines):
    if line.startswith("// ===== 第二章 课程设计内容 ====="):
        end_idx = i
        break

lines = lines[:start_idx] + [new_cover] + lines[end_idx:]

with open("编译原理课程设计报告.typ", "w", encoding="utf-8") as f:
    f.writelines(lines)
