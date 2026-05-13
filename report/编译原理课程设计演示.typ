// Mini-C 编译器课程设计演示文稿
// Typst 格式 - 改进版

#set page(paper: "presentation-16-9", numbering: "1", number-align: center)
#set text(font: "Noto Sans CJK SC", size: 18pt, lang: "zh")
#set heading(numbering: none)

// 自定义slide函数
#let slide(title: none, body) = {
  pagebreak()
  if title != none {
    block(
      width: 100%,
      height: 1.2cm,
      fill: rgb("#2196F3"),
      radius: 4pt,
      inset: 8pt,
    )[
      #text(fill: white, size: 20pt, weight: "bold")[#title]
    ]
    v(0.3cm)
  }
  body
}

// 封面
#align(center + horizon)[
  #v(2cm)
  #text(size: 30pt, weight: "bold")[编译原理课程设计报告]
  #v(1cm)
  #text(size: 22pt)[Mini-C 编译器设计与实现]
  #v(2cm)
  #text(size: 16pt)[2023级编译原理课程设计]
  #v(0.5cm)
  #text(size: 14pt)[2026年5月]
]

// 目录
#slide(title: "目录")[
  #set text(size: 16pt)
  + 项目概述
  + Mini-C语言规范
  + 编译器架构设计
  + 词法分析器
  + 语法分析器
  + 语义分析器
  + 中间代码生成与优化
  + 解释器设计
  + 扩展功能（日志扫描器、IR转换器、IDE）
  + 测试与验证
  + 总结与展望
]

// 项目概述
#slide(title: "项目概述")[
  #set text(size: 15pt)
  == 任务要求

  实现一个类C语言的编译器，包括：

  #grid(columns: 2, column-gutter: 1cm,
    [
      + 词法分析器：源代码 → 记号流
      + 语法分析器：记号流 → AST
      + 语义分析器：类型检查
    ],
    [
      + 中间代码生成：AST → 三地址码
      + 编译后端：解释器执行
      + 扩展功能：日志扫描器、IR转换器、IDE
    ],
  )

  == 技术选型

  - *实现语言*：Rust（内存安全、强类型、高性能）
  - *桌面应用*：Tauri框架（前端Web + 后端Rust，跨平台）
]

// Mini-C语言规范
#slide(title: "Mini-C语言规范")[
  #set text(size: 14pt)
  == 数据类型

  #grid(columns: 2, column-gutter: 1cm,
    [
      - `int`：64位有符号整数
      - `float`：64位双精度浮点
      - `char`：单字符，支持转义
    ],
    [
      - `"..."`：字面量字符串
      - `void`：无返回值函数
    ],
  )

  == 控制结构

  ```c
  if (x > 0) { print(x); } else { print(-x); }
  while (i < 10) { i = i + 1; }
  do { i = i + 1; } while (i < 10);
  for (int i = 0; i < 10; i = i + 1) { print(i); }
  break; continue; return 0;
  ```
]

// 编译器架构
#slide(title: "编译器架构设计")[
  #set text(size: 14pt)
  ```
  源代码 → [词法分析] → 记号流 → [语法分析] → AST
      → [语义分析] → 带标注AST → [IR生成] → 三地址码
      → [优化] → 优化后IR → [解释执行] → 输出结果
  ```

  #align(center)[
    #image("figures/compiler_pipeline.svg", width: 85%)
  ]
]

// 词法分析器
#slide(title: "词法分析器")[
  #set text(size: 14pt)
  == 设计原理

  - *最长匹配原则*：DFA实现，从左到右扫描
  - 支持 *15个关键字*：int, float, char, void, if, else, while, for, do, return, break, continue, const, print, input
  - 支持 *16个运算符*、*8个分隔符*、*4种字面量*
  - 错误检测：5种词法错误

  == DFA状态图

  #grid(columns: 2, column-gutter: 0.5cm,
    [
      #image("figures/identifier_dfa.svg", width: 100%)
      #align(center)[标识符DFA]
    ],
    [
      #image("figures/integer_dfa.svg", width: 100%)
      #align(center)[整数DFA]
    ],
  )
]

// 语法分析器
#slide(title: "语法分析器")[
  #set text(size: 14pt)
  == 设计原理

  - *递归下降分析法*：自顶向下
  - *运算符优先级爬升*：处理表达式
  - *LL(1)文法*：预测分析

  == 支持的语法结构

  函数定义/调用、变量/常量声明、if/else、while/do-while/for、break/continue、表达式和赋值

  == 错误检测：9种语法错误

  #table(
    columns: 2,
    table.header[类型][说明],
    [缺少标识符/分号/括号], [预期特定token],
    [缺少花括号], [函数体或代码块],
    [缺少while], [do-while循环],
    [无效表达式], [非法token],
  )
]

// 语义分析器
#slide(title: "语义分析器")[
  #set text(size: 14pt)
  == 设计原理

  - *符号表*：栈式作用域管理
  - *类型检查*：类型推导和兼容性
  - *作用域规则*：嵌套作用域

  #align(center)[
    #image("figures/scope_stack.svg", width: 55%)
  ]

  == 错误检测：10种语义错误

  重复声明、未声明使用、函数重复/未声明、参数个数/类型不匹配、返回值不匹配、break/continue错误、改变常量、运算类型不匹配
]

// 中间代码生成
#slide(title: "中间代码生成")[
  #set text(size: 14pt)
  == 三地址码

  - 形式：`x = y op z`，简单易于优化
  - 支持算术、比较、逻辑、控制流

  == 四元式

  - 格式：`(op, arg1, arg2, result)`
  - 示例：`(Add, x, y, t0)` 表示 `t0 = x + y`

  == 控制流IR示例

  #grid(columns: 2, column-gutter: 0.5cm,
    [
      *if-else*：
      ```
      CJump(cond, fall, else_label)
      then_body
      Jump(end_label)
      Label(else_label)
      else_body
      Label(end_label)
      ```
    ],
    [
      *while循环*：
      ```
      Jump(cond_label)
      Label(loop_label)
      body
      Label(cond_label)
      CJump(cond, loop_label, fall)
      Label(end_label)
      ```
    ],
  )
]

// 中间代码优化
#slide(title: "中间代码优化")[
  #set text(size: 14pt)
  == 优化策略

  #grid(columns: 2, column-gutter: 0.5cm,
    [
      + *常量折叠*：`3+4 → 7`
      + *代数化简*：`x+0→x`, `x*1→x`, `x*0→0`
      + *公共子表达式消除*：DAG识别重复计算
    ],
    [
      + *活跃变量分析*：DEF和USE集
      + *循环检测*：支配关系和回边
    ],
  )

  == CFG与DAG可视化

  #grid(columns: 2, column-gutter: 0.5cm,
    [
      #image("figures/cfg_example.svg", width: 100%)
      #align(center)[控制流图(CFG)]
    ],
    [
      #image("figures/dag_example.svg", width: 100%)
      #align(center)[DAG优化]
    ],
  )
]

// 解释器设计
#slide(title: "解释器设计")[
  #set text(size: 14pt)
  == 执行模型

  - *程序计数器(PC)*：当前执行指令
  - *变量环境*：存储变量值
  - *调用栈*：保存函数调用帧

  #align(center)[
    #image("figures/call_stack.svg", width: 60%)
  ]

  == 支持功能

  算术运算、比较运算、逻辑运算、条件/无条件跳转、递归调用、执行追踪

  == 运行时错误检测：5种

  除以零、类型不匹配、未定义函数、未定义标签、最大步数限制
]

// 扩展功能 - 日志扫描器
#slide(title: "扩展任务4.1：日志扫描器")[
  #set text(size: 14pt)
  == 设计原理

  - *正则表达式 → NFA → DFA → 最小化DFA*
  - Thompson构造法 → 子集构造法 → 等价类划分

  #grid(columns: 3, column-gutter: 0.3cm,
    [
      #image("figures/nfa_construction.svg", width: 95%)
      #align(center)[NFA构造]
    ],
    [
      #image("figures/subset_construction.svg", width: 95%)
      #align(center)[子集构造]
    ],
    [
      #image("figures/dfa_minimization.svg", width: 95%)
      #align(center)[DFA最小化]
    ],
  )

  == 性能指标
  NFA 156状态 → DFA 42状态 → 最小DFA 28状态 | ~10,000 lines/sec
]

// 扩展功能 - IR转换器
#slide(title: "扩展任务4.2：IR转换器")[
  #set text(size: 14pt)
  == 四元式 → LLVM IR

  - SSA形式，类型化，alloca/store/load模式

  #table(
    columns: 2,
    table.header[四元式][LLVM IR],
    [变量声明], [`%name = alloca i32`],
    [变量赋值], [`store i32 %val, i32* %name`],
    [算术运算], [`%t = add i32 %a, %b`],
    [比较运算], [`%t = icmp sle i32 %a, %b`],
    [条件跳转], [`br i1 %cond, label %then, label %else`],
    [函数调用], [`%t = call i32 @func(i32 %arg)`],
  )
]

// 扩展功能 - IDE
#slide(title: "扩展任务4.3：集成开发环境")[
  #set text(size: 13pt)
  #grid(columns: 2, column-gutter: 0.5cm,
    [
      == Tauri桌面应用
      - 前端HTML/CSS/JS + 后端Rust
      - CodeMirror编辑器 + 语法高亮
      - 实时错误检查 + SVG可视化

      == PySide6 IDE
      - Python Qt绑定 + LSP集成
      - 语法高亮 + 自动缩进

      == 功能特性
      语法高亮、自动缩进、实时错误检查、代码执行、多种分析视图(词法/AST/IR/CFG/DAG)、SVG可视化
    ],
    [
      #image("figures/ide_overview.svg", width: 100%)
    ],
  )
]

// 测试与验证
#slide(title: "测试与验证")[
  #set text(size: 14pt)
  == 测试用例（13个示例文件，全部通过）

  #grid(columns: 2, column-gutter: 1cm,
    [
      - 算术运算：基本运算和优先级 ✓
      - 阶乘：递归函数 ✓
      - 斐波那契：循环和变量 ✓
      - 控制流：if/else/for/while ✓
      - 最大公约数：循环和取模 ✓
      - do-while：do-while循环 ✓
    ],
    [
      - 常量声明：const关键字 ✓
      - 选择排序：复杂逻辑 ✓
      - 嵌套调用：多层函数调用 ✓
      - 嵌套循环：多重循环 ✓
      - 作用域测试：嵌套作用域 ✓
      - 一元逻辑：逻辑非运算 ✓
      - 比较运算：关系运算符 ✓
    ],
  )

  == 错误检测能力（共29种）

  #table(
    columns: 3,
    table.header[类别][数量][示例],
    [词法错误], [5种], [非法字符、未闭合字符串],
    [语法错误], [9种], [缺少分号、缺少括号],
    [语义错误], [10种], [类型不匹配、未声明],
    [运行时错误], [5种], [除以零、未定义函数],
  )

  总计支持 *29种* 不同类型的错误检测。
]

// 结果分析
#slide(title: "结果分析")[
  #set text(size: 14pt)
  == 编译器功能完整性

  #grid(columns: 2, column-gutter: 1cm,
    [
      - 词法分析：15关键字 + 16运算符 + 8分隔符
      - 语法分析：递归下降 + 优先级爬升
      - 语义分析：10种语义错误检测
    ],
    [
      - 中间代码：三地址码/四元式
      - 优化：常量折叠、代数化简、CSE
      - 解释执行：5种运行时错误检测
    ],
  )

  == 创新点

  Rust内存安全 | 执行跟踪 | Tauri IDE可视化 | 多格式输出 | LSP集成 | 优化框架

  == 局限性

  类型系统简单(int/float/void) | 无深度优化 | 错误恢复简单 | 不支持数组/结构体/指针
]

// 总结与展望
#slide(title: "总结与展望")[
  #set text(size: 14pt)
  == 学习收获

  + 编译器架构：各阶段职责和协作
  + 形式语言理论：正则表达式、CFG
  + 自动机理论：NFA、DFA、最小化
  + 中间表示：三地址码、SSA形式
  + 运行时环境：栈式函数调用
  + 优化技术：常量折叠、代数化简、CSE

  == 改进方向

  - 扩展类型系统（数组、结构体、指针）
  - 添加更多优化遍
  - 实现错误恢复策略
  - 添加x86/ARM后端
  - 实现标准库
]

#slide(title: "参考文献")[
  #set text(size: 14pt)
  + Aho, A. V., et al. (2006). *Compilers: Principles, Techniques, and Tools* (2nd ed.). Pearson.

  + Cooper, K. D., & Torczon, L. (2011). *Engineering a Compiler* (2nd ed.). Morgan Kaufmann.

  + Muchnick, S. S. (1997). *Advanced Compiler Design and Implementation*. Morgan Kaufmann.

  + The Rust Programming Language. (2024). https://doc.rust-lang.org/book/

  + LLVM Project. (2024). https://llvm.org/docs/

  + Tauri Framework. (2024). https://tauri.app/
]

// 结束页
#align(center + horizon)[
  #v(3cm)
  #text(size: 30pt, weight: "bold")[谢谢！]
  #v(1cm)
  #text(size: 18pt)[Q & A]
]
