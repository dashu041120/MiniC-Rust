// 《编译原理》课程设计报告
// Typst 格式 — 严格按照23级报告格式要求

#import "@preview/cetz:0.4.2": canvas, draw
#import draw: line, rect, circle, content, bezier, arc

// ===== 页面与字体设置 =====
#set document(title: "《编译原理》课程设计报告", author: "2023级编译原理课程设计")
#set page(
  paper: "a4",
  margin: (top: 2.5cm, bottom: 2.5cm, left: 2.5cm, right: 2.5cm),
)
#set text(font: ("Times New Roman", "Source Han Serif SC"), size: 10.5pt, lang: "zh")
#set par(leading: 0.65em, justify: true, first-line-indent: 2em)

// 标题样式
#show heading.where(level: 1): it => {
  set text(font: ("Times New Roman", "Noto Sans CJK SC"), size: 14pt, weight: "bold")
  set block(above: 1.2em, below: 1.4em)
  it
}
#show heading.where(level: 2): it => {
  set text(font: ("Times New Roman", "Noto Sans CJK SC"), size: 12pt, weight: "bold")
  set block(above: 1em, below: 1.2em)
  it
}
#show heading.where(level: 3): it => {
  set text(font: ("Times New Roman", "Source Han Serif SC"), size: 10.5pt, weight: "bold")
  set block(above: 1em, below: 1em)
  it
}

// 图表标题格式定制：均用小五号宋体
#show figure.caption: it => {
  set text(size: 9pt, font: ("Times New Roman", "Source Han Serif SC"))
  let kind = if it.kind == table { "表" } else { "图" }
  let num = it.counter.display(it.numbering)
  [#kind#num#h(1em)#it.body]
}

// 代码块样式
#show raw.where(block: true): it => {
  set text(font: ("Courier New", "Noto Sans Mono CJK SC"), size: 9pt)
  set block(inset: 8pt, radius: 3pt, stroke: 0.5pt + luma(180), fill: white)
  it
}

// 允许包含表格的图表跨页，并且保持表头
#show figure: set block(breakable: true)

// 表格标题位于上方
#show figure.where(kind: table): set figure.caption(position: top)

// 章节自动编号
#set heading(numbering: "1.1")

// ===== 封面 =====
#page(margin: 0pt)[
  #image("封面.pdf", width: 100%, height: 100%)
]
#outline(title: "目录", depth: 3, indent: auto)
#pagebreak()
#set page(numbering: "1", number-align: center)
#counter(page).update(1)

// ===== 第一章 课程设计目的 =====
= 课程设计目的

#linebreak()

（1）利用离散数学和形式语言的基本知识，对给定的简单语言设计其上下文无关文法和属性文法，对该语言的编译器进行分析，确定所设计的编译器的功能和应用环境，设计可行的设计方案。

（2）选择合适的开发工具实现编译器的功能，并进行验证。

（3）选择合适的测试工具，设计多组测试数据测试所实现编译器的功能，评价所选工具和所实现编译器的局限性。


#linebreak()
#linebreak()

// ===== 第二章 课程设计内容 =====
= 课程设计内容

本次课程设计完成了以下题目：

== 题目1：Mini-C编译器与可视化（任务3.1 + 3.2）

实现了一个Mini-C语言的完整编译器，包含以下核心模块：

- 词法分析器：手写DFA扫描器，定义了45个TokenKind变体，分为字面量（4种）、标识符（1种）、关键字（15个）、运算符（16个）、分隔符（9个）和特殊符号（1种）6个类别
- 语法分析器：采用递归下降分析法结合运算符优先级爬升技术，支持7个优先级层次的表达式解析
- 语义分析器：基于栈式符号表的作用域管理和类型检查，能够检测10种语义错误
- 中间代码生成器：支持25种IrOp操作，生成三地址码和四元式两种格式
- 中间代码优化器：实现常量折叠、代数化简、公共子表达式消除（CSE）和活跃变量分析
- 解释执行器：基于程序计数器的栈式解释器，支持执行跟踪，能够检测5种运行时错误
- 集成开发环境：基于Tauri框架的跨平台桌面IDE，支持语法高亮、实时错误检查和9种分析视图（Token流、AST、IR、四元式、优化前CFG、DAG、优化后CFG、数据流与循环、执行轨迹）

== 题目2：四元式到LLVM IR转换器（任务4.2）

实现了一个独立的四元式到LLVM IR转换器，能够解析四元式文本输入，构建基本块，生成符合LLVM规范的IR代码。转换器采用alloca/store/load模式管理局部变量，支持SSA形式的临时变量、条件分支（br指令）和函数调用（call指令）。生成的LLVM IR可以通过clang编译为可执行程序。

#pagebreak()

// ===== 第三章 方案设计 =====
= 方案设计

== 编译器总体架构设计

=== 总体架构

Mini-C编译器采用经典的多阶段编译架构，遵循"自顶向下、逐层分解"的设计原则。编译过程分为六个阶段：词法分析、语法分析、语义分析、中间代码生成、中间代码优化和解释执行。各阶段之间通过明定义的数据结构传递信息，每个阶段的输出即为下一阶段的输入。

各阶段的核心算法如@tbl:stage-algo 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[阶段][核心算法][输出数据结构],
    [词法分析], [手写DFA扫描], [`Vec<Token>`],
    [语法分析], [递归下降 + 优先级爬升], [`Program`（AST）],
    [语义分析], [栈式符号表 + 类型推导], [`Program`（带语义检查）],
    [IR生成], [AST遍历 + 模式匹配], [`IrProgram`（三地址码）],
    [优化], [CFG + DAG + 数据流分析], [`IrProgram`（优化后）],
    [解释执行], [PC驱动 + 栈帧管理], [执行结果],
  ),
  caption: text(size: 9pt)[编译器各阶段核心算法与输出],
) <tbl:stage-algo>
]

从源代码到最终执行结果的完整流程如@fig:pipeline 所示。源代码首先经过词法分析器，被分割为Token序列；然后由语法分析器构建抽象语法树（AST）；语义分析器对AST进行类型检查和作用域验证；中间代码生成器将AST转换为三地址码；优化器对中间代码进行常量折叠、代数化简等优化；最后由解释器执行优化后的代码并输出结果。

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      let box-w = 2.4
      let box-h = 0.55
      let gap = 0.45
      let stages = ("源代码", "词法分析", "语法分析", "语义分析", "IR生成", "优化", "解释执行", "输出结果")
      for (i, s) in stages.enumerate() {
        let y = -i * (box-h + gap)
        if i == 0 or i == stages.len() - 1 {
          circle((0, y), radius: (box-w / 2, box-h / 2), stroke: 0.8pt + black, name: "s" + str(i))
          content(("s" + str(i)), text(size: 9pt)[#s])
        } else {
          rect((0 - box-w / 2, y - box-h / 2), (0 + box-w / 2, y + box-h / 2), stroke: 0.8pt + black, name: "s" + str(i))
          content(("s" + str(i)), text(size: 9pt)[#s])
        }
        if i > 0 {
          line(("s" + str(i - 1)), ("s" + str(i)), mark: (end: ">"), stroke: 0.7pt)
        }
      }
    })
  },
  caption: text(size: 9pt)[编译器总体架构流程图],
) <fig:pipeline>
]

如图所示，编译器采用流水线式的处理架构，每个阶段独立完成特定的分析或转换任务。这种模块化设计使得各阶段可以独立测试和优化，也便于扩展新的功能。实现语言选用Rust，主要考虑以下因素：Rust具有内存安全保证，无需垃圾回收；类型系统强大，枚举和模式匹配特性使得Token和AST的定义清晰简洁；性能接近C/C++，适合系统级编程。

=== 端到端编译示例

以一条简单的赋值语句`int a = 3 + 4 * 2;`为例，展示其经过各阶段的处理过程：

*词法分析*：将源代码分割为Token序列`[Int, Ident("a"), Assign, IntLit(3), Plus, IntLit(4), Star, IntLit(2), Semi]`。

*语法分析*：构建AST，其中乘法节点（4 \* 2）作为加法节点的右子节点，体现了运算符优先级。

*语义分析*：验证变量`a`的类型为`int`，表达式`3 + 4 * 2`的结果类型也是`int`，类型兼容。

*IR生成*：生成三地址码`t0 = 4 * 2`、`t1 = 3 + t0`、`a = t1`。

*优化*：常量折叠将`t0 = 4 * 2`优化为`t0 = 8`，将`t1 = 3 + t0`优化为`t1 = 11`，最终`a = 11`。

== 词法分析器设计与实现

=== 设计原理

词法分析器（Lexer）的任务是将源代码字符流转换为Token流。采用最长匹配原则，从左到右扫描源代码，识别出各类词法单元。词法分析器的核心是有限自动机（DFA），对于Mini-C语言中的各类词法单元，分别构造对应的DFA。当多个规则都能匹配时，选择匹配长度最长的规则；当长度相同时，优先匹配关键字。

=== Token数据结构设计

Token采用两层结构设计，外层Token包含类型信息和位置信息，内层TokenKind通过枚举定义所有可能的Token类型：

```rust
pub struct Token {
    pub kind: TokenKind,  // Token类型
    pub span: Span,       // 源码位置
}

pub struct Span {
    pub line: usize,      // 行号
    pub col: usize,       // 列号
}
```

`TokenKind`枚举共定义了45个变体，分为6个类别，如@tbl:token-kind 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[类别][变体示例][数量],
    [字面量], [`IntLit(i64)`, `FloatLit(f64)`, `StringLit(String)`, `CharLit(char)`], [4],
    [标识符], [`Ident(String)`], [1],
    [关键字], [`Int`, `Float`, `Void`, `Char`, `If`, `Else`, `While`, `For`, `Do`, `Return`, `Break`, `Continue`, `Const`, `Print`, `Input`], [15],
    [运算符], [`Plus`, `Minus`, `Star`, `Slash`, `Percent`, `Assign`, `Eq`, `Ne`, `Lt`, `Gt`, `Le`, `Ge`, `And`, `Or`, `Not`, `Amp`], [16],
    [分隔符], [`LParen`, `RParen`, `LBrace`, `RBrace`, `LBracket`, `RBracket`, `Semicolon`, `Comma`, `Dot`], [9],
    [特殊], [`Eof`], [1],
  ),
  caption: text(size: 9pt)[TokenKind分类统计],
) <tbl:token-kind>
]

Token数据结构的设计有以下几个关键决策：关键字采用无数据变体（如`Int`、`If`），标识符携带字符串数据（`Ident(String)`），词法分析器在读取标识符后通过查关键字表来判断是否为关键字；字面量直接携带解析后的值（如`IntLit(42)`直接存储数值42），后续阶段无需再进行字符串到数值的转换；运算符全部使用独立变体，不做复合存储（没有`Op(OperatorKind)`嵌套），方便Parser中直接模式匹配；`TokenKind`和`Token`均派生`Serialize`/`Deserialize`，支持JSON序列化，供IDE通过Tauri Bridge传输给前端。

=== 标识符与关键字DFA

标识符和关键字共用一个DFA进行识别。初始状态为S0，当读取到字母或下划线时进入接受状态S1；在S1状态下继续读取字母、数字或下划线时保持在S1；当读取到其他字符时，识别过程结束，返回当前已读取的字符串。关键字的识别通过在读取完成后查预定义关键字表实现。DFA状态转换如@fig:ident-dfa 所示。

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      circle((0, 0), radius: 0.4, name: "s0")
      content("s0", text(size: 9pt)[S0])
      circle((3, 0), radius: 0.4, name: "s1")
      content("s1", text(size: 9pt)[S1])
      circle((3, 0), radius: 0.5, stroke: 0.8pt)
      line((-1, 0), (-0.4, 0), mark: (end: ">"), stroke: 0.8pt)
      line((0.4, 0), (2.6, 0), mark: (end: ">"), stroke: 0.8pt)
      content((1.5, 0.35), text(size: 8pt)[letter / \_])
      bezier((3.4, 0.15), (3.4, -0.15), (4.3, 0.4), (4.3, -0.4), mark: (end: ">"), stroke: 0.8pt)
      content((4.1, 0), text(size: 8pt)[letter / digit / \_])
    })
  },
  caption: text(size: 9pt)[标识符/关键字识别DFA],
) <fig:ident-dfa>
]

如图所示，DFA包含两个状态：S0为初始状态，S1为接受状态（双圈表示）。从S0到S1的转移条件是读取到字母或下划线，S1上的自环转移条件是读取到字母、数字或下划线。当在S1状态下读取到其他字符时，识别过程结束，当前积累的字符串即为一个标识符或关键字。

关键字识别采用预定义关键字表匹配的方式：

```rust
fn read_ident_or_keyword(&mut self) -> Token {
    let start = self.pos;
    while self.pos < self.source.len()
        && (self.source[self.pos].is_alphanumeric()
            || self.source[self.pos] == '_') {
        self.advance();
    }
    let text: String = self.source[start..self.pos].iter().collect();
    let kind = match text.as_str() {
        "int" => TokenKind::Int,
        "float" => TokenKind::Float,
        "void" => TokenKind::Void,
        "if" => TokenKind::If,
        "else" => TokenKind::Else,
        "while" => TokenKind::While,
        "for" => TokenKind::For,
        "return" => TokenKind::Return,
        "break" => TokenKind::Break,
        "continue" => TokenKind::Continue,
        "print" => TokenKind::Print,
        "const" => TokenKind::Const,
        "do" => TokenKind::Do,
        _ => TokenKind::Ident(text),
    };
    Token::new(kind, self.line, start_col)
}
```

=== 整数字面量DFA

整数字面量的识别DFA如@fig:int-dfa 所示。初始状态S0在读取到数字（0-9）时进入接受状态S1，S1状态可继续读取数字保持在S1。

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      circle((0, 0), radius: 0.4, name: "s0")
      content("s0", text(size: 9pt)[S0])
      circle((3, 0), radius: 0.4, name: "s1")
      content("s1", text(size: 9pt)[S1])
      circle((3, 0), radius: 0.5, stroke: 0.8pt)
      line((-1, 0), (-0.4, 0), mark: (end: ">"), stroke: 0.8pt)
      line((0.4, 0), (2.6, 0), mark: (end: ">"), stroke: 0.8pt)
      content((1.5, 0.35), text(size: 8pt)[0-9])
      bezier((3.4, 0.15), (3.4, -0.15), (4.3, 0.4), (4.3, -0.4), mark: (end: ">"), stroke: 0.8pt)
      content((4.1, 0), text(size: 8pt)[0-9])
    })
  },
  caption: text(size: 9pt)[整数字面量识别DFA],
) <fig:int-dfa>
]

该DFA结构简单，仅需两个状态即可完成整数的识别。S0为初始状态，读取任意数字字符后进入S1（接受状态），此后继续读取数字保持在S1，读取非数字字符时识别结束。

=== 浮点数字面量DFA

浮点数字面量的识别DFA如@fig:float-dfa 所示，需要识别含小数点的数字。与整数DFA相比，浮点数DFA增加了小数点后的数字识别状态。

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      circle((0, 0), radius: 0.4, name: "s0")
      content("s0", text(size: 9pt)[S0])
      circle((3, 0), radius: 0.4, name: "s1")
      content("s1", text(size: 9pt)[S1])
      circle((6, 0), radius: 0.4, name: "s2")
      content("s2", text(size: 9pt)[S2])
      circle((6, 0), radius: 0.5, stroke: 0.8pt)
      line((-1, 0), (-0.4, 0), mark: (end: ">"), stroke: 0.8pt)
      line((0.4, 0), (2.6, 0), mark: (end: ">"), stroke: 0.8pt)
      content((1.5, 0.35), text(size: 8pt)[0-9])
      bezier((3.4, 0.15), (3.4, -0.15), (4.3, 0.4), (4.3, -0.4), mark: (end: ">"), stroke: 0.8pt)
      content((4.1, 0), text(size: 8pt)[0-9])
      line((3.4, 0), (5.6, 0), mark: (end: ">"), stroke: 0.8pt)
      content((4.5, 0.35), text(size: 8pt)[ . ])
      bezier((6.4, 0.15), (6.4, -0.15), (7.3, 0.4), (7.3, -0.4), mark: (end: ">"), stroke: 0.8pt)
      content((7.1, 0), text(size: 8pt)[0-9])
    })
  },
  caption: text(size: 9pt)[浮点数字面量识别DFA],
) <fig:float-dfa>
]

如图所示，浮点数DFA包含三个状态。S0读取数字进入S1（整数部分），S1可继续读取数字保持在S1，也可读取小数点进入S2（小数部分），S2为接受状态，可继续读取数字保持在S2。这样可以识别`3.14`、`0.5`、`42.0`等浮点数字面量。

=== Lexer核心结构与方法

词法分析器的核心结构体维护了源代码字符数组、当前位置和行列信息：

```rust
pub struct Lexer {
    source: Vec<char>,  // 源代码字符数组
    pos: usize,         // 当前位置
    line: usize,        // 当前行号
    col: usize,         // 当前列号
}
```

核心方法包括：`peek()`查看当前字符（不消耗）、`advance()`消耗当前字符并前进、`skip_whitespace()`跳过空白字符、`skip_line_comment()`跳过`//`行注释、`skip_block_comment()`跳过`/* */`块注释、`read_number()`读取数字字面量（整数或浮点数）、`read_string()`读取字符串字面量、`read_char()`读取字符字面量、`read_ident_or_keyword()`读取标识符或关键字。

以`int x = 42;`为例，词法分析的处理过程如下：首先读取`int`，查关键字表匹配为`TokenKind::Int`；然后跳过空格，读取`x`，查表未命中关键字，返回`TokenKind::Ident("x")`；接着读取`=`，返回`TokenKind::Assign`；读取`42`，返回`TokenKind::IntLit(42)`；读取`;`，返回`TokenKind::Semi`；最后返回`TokenKind::Eof`。

=== 词法错误检测

词法分析器能够检测以下5种词法错误，如@tbl:lex-errors 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[错误代码][错误类型][说明],
    [101], [非法字符], [源代码中包含无法识别的字符（如`@`、`#`等）],
    [102], [未闭合的字符串], [字符串字面量缺少结束引号],
    [103], [未闭合的字符], [字符字面量缺少结束引号],
    [104], [未闭合的块注释], [块注释缺少结束标记`*/`],
    [105], [无效的数字格式], [数字字面量格式错误],
  ),
  caption: text(size: 9pt)[词法错误类型],
) <tbl:lex-errors>
]

=== 词法分析结果示例

对斐波那契数列程序进行词法分析，结果如@fig:token-seq 所示。该截图展示了编译器对fibonacci函数源代码进行词法分析后输出的Token序列，其中每个Token包含类型和位置信息。

#align(center)[
#figure(
  image("screenshot/token序列.png", width: 90%),
  caption: text(size: 9pt)[斐波那契程序的Token序列输出],
) <fig:token-seq>
]

如图所示，词法分析器正确识别了所有Token：关键字（`int`、`if`、`while`、`return`等）被识别为对应的TokenKind变体；标识符（`fibonacci`、`n`、`a`、`b`等）被识别为`Ident`类型并携带名称字符串；整数字面量（`1`、`2`、`0`等）被识别为`IntLit`类型并携带数值；运算符（`<=`、`=`、`+`等）和分隔符（`(`、`)`、`{`、`}`、`;`等）均被正确分类。

== 语法分析器设计与实现

=== 设计原理

语法分析器（Parser）采用递归下降分析法，结合运算符优先级爬升技术处理表达式。递归下降是一种自顶向下的语法分析方法，每个非终结符对应一个解析函数。函数根据当前输入的Token决定采用哪个产生式进行推导。该方法实现直观，每个非终结符对应一个解析函数，代码结构与BNF文法直接对应，易于理解和调试。

=== 语法规则（BNF文法）

Mini-C语言的BNF文法定义如下，涵盖了程序、函数、语句和表达式的完整语法：

```bnf
<program>     ::= <function>*
<function>    ::= <type> <ident> "(" <params>? ")" "{" <stmt>* "}"
<params>      ::= <param> ("," <param>)*
<param>       ::= <type> <ident>
<type>        ::= "int" | "float" | "void"
<stmt>        ::= <var_decl> | <const_decl> | <expr_stmt> | <return_stmt> |
                  <if_stmt> | <while_stmt> | <do_while_stmt> | <for_stmt> |
                  <block> | "break" ";" | "continue" ";"
<var_decl>    ::= <type> <ident> ("=" <expr>)? ";"
<const_decl>  ::= "const" <type> <ident> "=" <expr> ";"
<expr_stmt>   ::= <expr> ";"
<return_stmt> ::= "return" <expr>? ";"
<if_stmt>     ::= "if" "(" <expr> ")" <stmt> ("else" <stmt>)?
<while_stmt>  ::= "while" "(" <expr> ")" <stmt>
<do_while_stmt> ::= "do" <stmt> "while" "(" <expr> ")" ";"
<for_stmt>    ::= "for" "(" <for_init>? ";" <expr>? ";" <for_update>? ")" <stmt>
<expr>        ::= <assign_expr>
<assign_expr> ::= <ident> "=" <assign_expr> | <logic_or>
<logic_or>    ::= <logic_and> ("||" <logic_and>)*
<logic_and>   ::= <equality> ("&&" <equality>)*
<equality>    ::= <comparison> (("==" | "!=") <comparison>)*
<comparison>  ::= <additive> (("<" | ">" | "<=" | ">=") <additive>)*
<additive>    ::= <multiplicative> (("+" | "-") <multiplicative>)*
<multiplicative> ::= <unary> (("*" | "/" | "%") <unary>)*
<unary>       ::= ("-" | "!") <unary> | <primary>
<primary>     ::= <int_lit> | <float_lit> | <ident> | <call> | "(" <expr> ")"
```

该文法支持变量/常量声明、赋值、if/else条件分支、while/do-while/for循环、break/continue控制流、函数定义与调用、递归等Mini-C语言的全部语法特性。

=== 运算符优先级

Mini-C语言的运算符优先级（从低到高）如@tbl:precedence 所示。表达式解析采用优先级爬升算法，为每个优先级层次定义一个解析函数，低优先级函数调用高优先级函数。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[优先级][运算符][结合性],
    [1], [`||`], [左结合],
    [2], [`&&`], [左结合],
    [3], [`==` `!=`], [左结合],
    [4], [`<` `>` `<=` `>=`], [左结合],
    [5], [`+` `-`], [左结合],
    [6], [`*` `/` `%`], [左结合],
    [7], [`-` `!`（一元）], [右结合],
  ),
  caption: text(size: 9pt)[运算符优先级],
) <tbl:precedence>
]

表达式解析的函数调用链为：`parse_expr → parse_logic_or(||) → parse_logic_and(&&) → parse_equality(== !=) → parse_comparison(< > <= >=) → parse_additive(+ -) → parse_multiplicative(* / %) → parse_unary(- !) → parse_primary(字面量/变量/函数调用/括号)`。每个函数内部采用while循环处理左结合运算符，实现了正确的优先级和结合性。

=== 语句解析

`parse_stmt`是语法分析的核心分派函数，它通过模式匹配当前lookahead Token的类型，决定调用哪个具体的子解析函数：

```rust
fn parse_stmt(&mut self) -> Result<Stmt> {
    match &self.peek().kind {
        TokenKind::Int | TokenKind::Float | TokenKind::Void => self.parse_var_decl(),
        TokenKind::Const => self.parse_const_decl(),
        TokenKind::If => self.parse_if(),
        TokenKind::While => self.parse_while(),
        TokenKind::Do => self.parse_do_while(),
        TokenKind::For => self.parse_for(),
        TokenKind::Return => self.parse_return(),
        TokenKind::Break => { self.advance(); self.expect_semi()?; Ok(Stmt::Break) }
        TokenKind::Continue => { self.advance(); self.expect_semi()?; Ok(Stmt::Continue) }
        TokenKind::LBrace => self.parse_block(),
        _ => self.parse_expr_stmt(),
    }
}
```

各控制结构的解析逻辑如下：if语句先解析条件表达式，再解析then分支（支持块体和单语句），最后处理可选的else分支；while循环先解析条件，再解析循环体；do-while循环与while相反，先解析循环体，再解析条件，以分号结尾；for循环的三部分（init、cond、update）均可省略，通过lookahead判断。

=== AST节点定义

表达式节点和语句节点的定义如下，覆盖了Mini-C语言的所有语法结构：

```rust
pub enum Expr {
    IntLit(i64),                          // 整数字面量
    FloatLit(f64),                        // 浮点数字面量
    StringLit(String),                    // 字符串字面量
    CharLit(char),                        // 字符字面量
    Ident(String),                        // 标识符
    BinOp { op: BinOp, left: Box<Expr>, right: Box<Expr> },  // 二元运算
    UnaryOp { op: UnaryOp, operand: Box<Expr> },              // 一元运算
    Call { name: String, args: Vec<Expr> },                    // 函数调用
    Assign { name: String, value: Box<Expr> },                 // 赋值
}
pub enum Stmt {
    VarDecl { typ: Type, name: String, init: Option<Expr> },  // 变量声明
    ConstDecl { typ: Type, name: String, init: Expr },         // 常量声明
    ExprStmt(Expr),                                              // 表达式语句
    Return(Option<Expr>),                                        // 返回语句
    If { cond: Expr, then_body: Vec<Stmt>, else_body: Option<Vec<Stmt>> },
    While { cond: Expr, body: Vec<Stmt> },
    DoWhile { body: Vec<Stmt>, cond: Expr },
    For { init: Option<Box<Stmt>>, cond: Option<Expr>,
          update: Option<Expr>, body: Vec<Stmt> },
    Block(Vec<Stmt>), Break, Continue,
    Print(Expr),
}
```

=== 语法错误检测

语法分析器能够检测以下9种语法错误，如@tbl:parse-errors 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[错误代码][错误类型][说明],
    [201], [缺少标识符], [预期标识符但遇到其他Token],
    [202], [缺少分号], [语句末尾缺少分号],
    [203], [缺少右括号], [表达式或参数列表缺少右括号],
    [204], [缺少左花括号], [函数体或代码块缺少左花括号],
    [205], [缺少右花括号], [函数体或代码块缺少右花括号],
    [206], [缺少左括号], [条件表达式缺少左括号],
    [207], [缺少右括号], [条件表达式缺少右括号],
    [208], [缺少while关键字], [do-while循环缺少while关键字],
    [209], [无效的表达式], [预期表达式但遇到非法Token],
  ),
  caption: text(size: 9pt)[语法错误类型],
) <tbl:parse-errors>
]

== 语义分析器设计与实现

=== 设计原理

语义分析器在语法分析的基础上进行类型检查和作用域管理，确保程序的语义正确性。语义分析的核心任务包括：验证变量和函数的声明与使用是否一致、检查表达式的类型是否兼容、确认函数调用的参数是否匹配、确保break/continue出现在循环体内、防止对常量进行赋值等。

=== 符号表设计

符号表采用栈式作用域管理，每个作用域维护一个从变量名到符号信息的映射。符号信息包含名称、类型、是否为函数、是否为常量以及函数参数列表等属性：

```rust
pub struct Symbol {
    pub name: String,          // 名称
    pub typ: Type,             // 类型
    pub is_function: bool,     // 是否为函数
    pub is_const: bool,        // 是否为常量
    pub params: Vec<Type>,     // 函数参数类型列表
}
pub struct SymbolTable {
    scopes: Vec<HashMap<String, Symbol>>,  // 作用域栈
}
```

作用域栈的工作方式如@fig:scope-stack 所示。进入函数体或代码块时压入新的作用域，退出时弹出作用域。查找变量时从栈顶向下搜索，实现词法作用域（lexical scoping）语义。

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      let w = 5.5
      let h = 0.65
      // 全局作用域
      rect((-w / 2, 0), (w / 2, h), stroke: 0.8pt + black, fill: rgb("#E8F0FE"), name: "g")
      content("g", text(size: 8.5pt)[全局作用域: `fibonacci`, `main`, `print`, `input`])
      // main函数作用域
      rect((-w / 2, h + 0.12), (w / 2, 2 * h + 0.12), stroke: 0.8pt + black, fill: rgb("#FFF3E0"), name: "m")
      content("m", text(size: 8.5pt)[main函数作用域: `n`, `result`])
      // 块作用域
      rect((-w / 2, 2 * (h + 0.12)), (w / 2, 3 * h + 2 * 0.12), stroke: 0.8pt + black, fill: rgb("#E8F5E9"), name: "b")
      content("b", text(size: 8.5pt)[块作用域: `i`, `temp`])
      // 标注
      line((w / 2 + 0.25, 0), (w / 2 + 0.25, h), mark: (start: "<", end: ">"), stroke: 0.5pt)
      content((w / 2 + 0.7, h / 2), text(size: 7.5pt)[push / pop])
      content((w / 2 + 0.7, 3 * h + 2 * 0.12), text(size: 7.5pt)[栈顶])
    })
  },
  caption: text(size: 9pt)[符号表作用域栈示意图],
) <fig:scope-stack>
]

如图所示，符号表采用三层栈结构：全局作用域包含所有顶层函数定义（如`fibonacci`、`main`）和内置函数（`print`、`input`）；进入main函数时压入新的作用域，包含函数参数和局部变量；进入代码块时再压入一层作用域。变量查找从栈顶开始向下搜索，内层作用域的变量可以遮蔽外层同名变量。

=== 类型检查规则

二元运算的类型推导规则：若两个操作数均为`int`，结果为`int`；若任一操作数为`float`，结果为`float`；否则报告类型不匹配错误。赋值兼容性规则：类型相同的赋值总是合法的；`int`类型的值可以隐式转换为`float`类型进行赋值；但`float`类型的值不能赋值给`int`类型的变量。函数调用检查包括：参数个数必须与定义一致，每个参数的类型必须与对应形参类型兼容。

=== 内置函数

编译器预定义了两个内置函数：`print`函数接受任意类型的参数，无返回值，用于输出；`input`函数无参数，返回整数值，用于输入。

=== 语义错误检测

编译器可以检测以下10种语义错误，如@tbl:sem-errors 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[错误代码][错误类型][说明],
    [301], [名字重复声明], [变量/常量在当前作用域下重复定义],
    [302], [名字未声明使用], [变量/常量使用前未定义],
    [303], [函数重复声明], [函数名重复定义],
    [304], [函数未声明调用], [调用未定义的函数],
    [305], [函数参数个数不匹配], [调用参数个数与定义不一致],
    [306], [函数参数类型不匹配], [调用参数类型与定义不一致],
    [307], [返回值不匹配], [void函数包含return值/非void函数缺少return],
    [308], [break/continue使用有误], [break/continue不在循环体内],
    [309], [改变了常量的值], [对const声明的常量进行赋值],
    [310], [运算对象类型不匹配], [二元运算的操作数类型不兼容],
  ),
  caption: text(size: 9pt)[语义错误类型],
) <tbl:sem-errors>
]

== 中间代码生成设计与实现

=== 设计原理

中间代码采用三地址码（Three-Address Code）表示，每条指令最多包含三个操作数。三地址码的一般形式为`x = y op z`，其中x、y、z可以是变量、临时变量或常量。四元式是三地址码的一种具体表示形式，将指令表示为四元组`(op, arg1, arg2, result)`，便于后续的优化和目标代码生成。

=== IR数据结构

IR的核心数据结构包括Value枚举（表示操作数）、IrOp枚举（表示操作符）和Instruction结构体（表示一条指令）：

```rust
pub enum Value {
    Var(String),           // 变量
    Temp(usize),           // 临时变量
    IntConst(i64),         // 整数常量
    FloatConst(f64),       // 浮点常量
    StringConst(String),   // 字符串常量
    Label(String),         // 标签
}
pub enum IrOp {
    Add, Sub, Mul, Div, Mod, Neg,          // 算术运算（6种）
    Eq, Ne, Lt, Gt, Le, Ge,                // 比较运算（6种）
    And, Or, Not,                           // 逻辑运算（3种）
    Label, Jump, CJump,                     // 控制流（3种）
    Assign, Load, Store,                    // 数据流（3种）
    Call, Return, Param, FuncBegin, FuncEnd,// 函数相关（5种）
    Print, Input,                           // I/O（2种）
}
```

IrOp枚举共定义了25种操作，分为7个类别，覆盖了Mini-C语言的所有运算和控制流需求。

=== 控制流IR生成

各控制结构的IR生成策略采用标准的标签跳转模式。

*if-else语句*的IR模式：先对条件表达式求值，使用CJump指令在条件为假时跳转到else标签；then分支执行完毕后使用Jump指令跳转到endif标签；else分支从else标签开始，endif标签结束整个if-else结构。

*while循环*的IR模式：先使用Jump指令跳转到条件判断标签；循环体从loop标签开始；条件为真时使用CJump跳转回loop标签；条件为假时跳转到end标签。

*for循环*的IR模式：先执行初始化部分；然后跳转到条件判断标签；循环体从loop标签开始，执行完更新表达式后回到条件判断；条件为假时跳转到end标签。

*do-while循环*的IR模式：循环体从loop标签开始执行，条件为真时跳转回loop标签，条件为假时跳转到end标签。

break和continue的实现通过维护标签栈：进入循环时将结束标签压入`break_labels`栈，将条件标签压入`continue_labels`栈；break语句生成跳转到`break_labels`栈顶标签的指令；continue语句生成跳转到`continue_labels`栈顶标签的指令；退出循环时弹出标签。

=== 中间代码输出示例

对斐波那契程序生成的三地址码如@fig:ir-output 所示。该截图展示了fibonacci函数的三地址码输出，包括函数入口标记、参数声明、条件判断、循环体和返回语句。

#align(center)[
#figure(
  image("screenshot/IR.png", width: 65%),
  caption: text(size: 9pt)[斐波那契程序的三地址码输出],
) <fig:ir-output>
]

如图所示，三地址码清晰地展示了程序的控制流结构：fibonacci函数使用while循环实现，循环体内进行变量更新（temp = a + b, a = b, b = temp），循环条件为i <= n。每条指令最多包含三个操作数，形式简洁，便于后续优化。

四元式输出如@fig:quad-output 所示，以表格形式展示每条指令的操作符、操作数和结果。

#align(center)[
#figure(
  image("screenshot/四元式.png", width: 65%),
  caption: text(size: 9pt)[斐波那契程序的四元式输出],
) <fig:quad-output>
]

如图所示，四元式将每条指令表示为四元组`(op, arg1, arg2, result)`，其中不需要的操作数用`-`填充。四元式格式与三地址码等价，但更便于程序处理和优化分析。

== 中间代码优化设计与实现

=== 优化策略

编译器实现了多种优化策略，按优化范围可分为局部优化和全局优化两类。优化器以流水线方式依次执行各优化Pass，每个Pass接受一个`IrProgram`并返回优化后的`IrProgram`。各Pass之间相互独立，可以灵活组合和调整执行顺序。

*常量折叠*（Constant Folding）：在编译时计算常量表达式。当一条指令的两个操作数都是`IntConst`或`FloatConst`时，直接在编译期计算结果，将指令的`op`替换为`Assign`，`arg1`替换为计算结果常量，`arg2`置为`None`。例如`t0 = 3 + 4`优化为`t0 = 7`。常量折叠对算术运算（Add、Sub、Mul、Div、Mod）和比较运算（Eq、Ne、Lt、Gt、Le、Ge）均有效。实现中采用迭代策略：反复扫描指令序列直到没有新的常量折叠发生，确保级联常量表达式（如`a = 3 + 4; b = a * 2`）也能被完全折叠。

*代数化简*（Algebraic Simplification）：利用代数恒等式简化表达式。实现的化简规则包括：`x + 0 → x`（加法恒等元）、`x * 1 → x`（乘法恒等元）、`x * 0 → 0`（乘法零元）、`x - 0 → x`（减法零元）、`x / 1 → x`（除法恒等元）。这些化简减少了不必要的运算指令，将算术指令降级为赋值指令。代数化简在常量传播之后执行，因为常量传播可能将变量替换为0或1，从而为代数化简创造条件。

*常量传播*（Constant Propagation）：当一个变量被赋值为常量后，在该变量被重新赋值之前，其值是已知的。常量传播扫描指令序列，建立变量到常量值的映射表（仅记录只被赋值一次的变量，避免对循环变量误传播），然后将后续指令中对这些变量的引用替换为对应的常量值。例如`t0 = 3; t1 = t0 + 5`中，t0被替换为3，变为`t1 = 3 + 5`，为后续的常量折叠创造条件。实现中还排除了函数参数（通过PARAM指令识别），因为参数值在编译时未知。

*分支折叠*（Branch Folding）：当条件跳转（CJump）的条件为常量时，可以直接确定跳转方向。如果条件值非零，将CJump替换为指向true标签的无条件跳转J；如果条件值为零，替换为指向false标签的无条件跳转J。分支折叠与常量传播配合工作：常量传播可能将条件表达式替换为常量，从而触发分支折叠。

*死基本块消除*（Dead Block Elimination）：删除不可达的基本块。算法从函数入口块开始进行广度优先搜索（BFS），标记所有可达的基本块，然后删除未被标记的块。同时清理存活块的前驱和后继列表中对已删除块的引用。死基本块消除在其他优化Pass之后执行，因为分支折叠可能产生新的不可达块。

=== 控制流图（CFG）

基本块（Basic Block）是指令序列的一个最大子序列，满足控制流只能从第一条指令进入、只能从最后一条指令离开。在编译器的优化阶段，基本块是进行局部优化的基本单元——块内的指令序列具有顺序执行的性质，不存在分支或跳转（除了最后一条指令），因此可以安全地进行指令重排、公共子表达式消除等优化操作。


*优化前的控制流图*如@fig:cfg-pre 所示。图中每个方框代表一个基本块，框内列出该块包含的全部四元式，采用标准四元式格式 (op, arg1, arg2, result)。跳转指令使用简写形式：J表示无条件跳转，J\<表示条件为真的跳转，J=表示条件为假的跳转。

#let cfg-node(nm, label, code, cx, y, bh) = {
  let bw = 6.4
  let x = cx - bw / 2.0
  rect((x, y), (x + bw, y - bh), stroke: 0.8pt + black, fill: white, name: nm, radius: 2pt)
  content(nm, block(width: 180pt, inset: 4pt)[
    #set text(size: 6.5pt, font: ("Courier New", "Noto Sans Mono CJK SC"))
    #set par(leading: 0.35em)
    #align(center)[#text(weight: "bold", size: 8pt)[#label]]
    #code
  ])
}

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      let g = 0.25

      let cx_mid = 0
      let cx_left = -3.8
      let cx_right = 3.8

      // Row 0: b1
      let y0 = 0
      cfg-node("b1", [b1], [0\~49: (=, 0, \_, a[0]\~a[49]) \
        50: (PARAM, \_p0, \_, \_) \
        51: (CALL, read, 0, t0) \
        52: (=, t0, \_, n) \
        53: ([]=, 0, 0, a) \
        54: ([]=, 1, 1, a) \
        55: (=, 2, \_, i) \
        56: (J, b2, \_, \_)], cx_mid, y0, 2.6)

      // Row 1: b2
      let y1 = -4.0
      cfg-node("b2", [b2], [57: (<=, i, n, t7) \
        58: (J<, t7, b3, b4)], cx_mid, y1, 1.2)

      // Row 2: b3 (left), b4 (right)
      let y2 = -6.0
      cfg-node("b3", [b3], [59: (-, i, 1, t1) \
        60: (=[] , a, t1, t2) \
        61: (-, i, 2, t3) \
        62: (=[] , a, t3, t4) \
        63: (+, t2, t4, t5) \
        64: ([]= , t5, i, a) \
        65: (+, i, 1, t6) \
        66: (=, t6, \_, i) \
        67: (J, b2, \_, \_)], cx_left, y2, 3.0)
      cfg-node("b4", [b4], [68: (=, 1, \_, i) \
        69: (J, b5, \_, \_)], cx_right, y2, 1.2)

      // Row 3: b5
      let y3 = -10.4
      cfg-node("b5", [b5], [70: (<=, i, n, t11) \
        71: (J<, t11, b6, b7)], cx_mid, y3, 1.2)

      // Row 4: b6 (left), b7 (right)
      let y4 = -12.4
      cfg-node("b6", [b6], [72: (=[] , a, i, t8) \
        73: (PARAM, t8, \_, \_) \
        74: (CALL, write, 1, t9) \
        75: (+, i, 1, t10) \
        76: (=, t10, \_, i) \
        77: (J, b5, \_, \_)], cx_left, y4, 2.2)
      cfg-node("b7", [b7], [78: (RETURN, 0, \_, \_)], cx_right, y4, 1.0)

      // Forward edges
      line("b1", "b2", mark: (end: ">"), stroke: 0.8pt)
      line("b2", "b3", mark: (end: ">"), stroke: 0.8pt)
      line("b2", "b4", mark: (end: ">"), stroke: 0.8pt)
      line("b4", "b5", mark: (end: ">"), stroke: 0.8pt)
      line("b5", "b6", mark: (end: ">"), stroke: 0.8pt)
      line("b5", "b7", mark: (end: ">"), stroke: 0.8pt)

      // Back edges (orthogonal routing on the left)
      line("b3.west", (-7.5, -7.8), (-7.5, -4.6), "b2.west", mark: (end: ">"), stroke: 0.8pt)
      line("b6.west", (-7.5, -13.7), (-7.5, -11.0), "b5.west", mark: (end: ">"), stroke: 0.8pt)
    })
  },
  caption: text(size: 9pt)[优化前斐波那契程序的控制流图（含各基本块四元式）],
) <fig:cfg-pre>
]

如@fig:cfg-pre 所示，优化前的CFG共包含7个基本块。b1是入口块，负责全局数组a[50]的初始化（将50个元素赋值为0）、调用read读取输入n、通过数组存储指令设置a[0]=0和a[1]=1、初始化循环变量i=2，最后通过无条件跳转J转入b2。b2是第一个while循环的条件判断块，执行`i <= n`的比较运算，将结果存入临时变量t7，然后根据t7的值进行条件跳转：t7为真则跳转到b3执行斐波那契数列计算，为假则跳转到b4进入下一阶段。b3是整个程序的核心计算块，执行`a[i] = a[i-1] + a[i-2]`的递推公式，该块包含两条数组加载指令（=[]取出a[i-1]和a[i-2]的值）、一条加法指令和一条数组存储指令（[]=写回结果），最后将i加1并通过J跳回b2继续循环。b4在第一个while循环结束后将i重置为1，为输出循环做准备，然后跳转到b5。b5是第二个while循环的条件判断块，功能与b2类似。b6是输出循环体，通过=[]加载a[i]的值，调用write函数输出，将i加1，然后跳回b5。b7是出口块，执行return 0结束main函数。整个控制流呈现两个独立的循环结构，通过b4串联，体现了斐波那契数列程序"先计算、后输出"的两阶段设计。



=== DAG优化与公共子表达式消除

通过构建DAG（有向无环图）识别基本块内的重复计算，共享计算结果。DAG中的每个节点表示一个操作，节点的子节点表示操作数。如果两个操作的操作符和操作数完全相同，则共享同一个节点，避免重复计算。

```rust
pub struct DagNode {
    pub op: IrOp,              // 操作符
    pub left: Option<usize>,   // 左操作数节点索引
    pub right: Option<usize>,  // 右操作数节点索引
    pub value: Option<Value>,  // 关联的值
    pub users: Vec<usize>,     // 使用该节点的指令列表
}
```

斐波那契程序的DAG可视化如@fig:dag-output 所示。该截图展示了编译器对基本块构建的DAG图，节点之间的边表示数据依赖关系。

#align(center)[
#figure(
  image("screenshot/DAG.png", width: 90%),
  caption: text(size: 9pt)[斐波那契程序的DAG可视化],
) <fig:dag-output>
]

如图所示，DAG将基本块内的操作组织为有向无环图结构。通过DAG可以直观地识别公共子表达式：如果两个节点的操作符和操作数完全相同，则它们是公共子表达式，可以共享计算结果，从而消除冗余计算。

=== 活跃变量分析与循环检测

活跃变量分析计算每个基本块的定值集（DEF）和引用集（USE），并根据数据流方程迭代计算每个基本块入口和出口处的活跃变量集合。这些信息可用于指导寄存器分配和死代码消除。

```rust
pub struct LivenessInfo {
    pub def: HashSet<String>,       // 定值集
    pub use_: HashSet<String>,      // 引用集
    pub live_in: HashSet<String>,   // 入口活跃变量
    pub live_out: HashSet<String>,  // 出口活跃变量
}
```

循环检测基于支配关系和回边识别自然循环。回边是指从一个节点指向其支配节点的边。找到回边后，可以确定循环体中的所有节点。

== 解释器设计与实现

=== 设计原理

解释器直接执行三地址码，通过模拟程序计数器（PC）和内存环境来运行程序。执行模型包含四个核心组件，如@fig:exec-model 所示。

#align(center)[
#figure(
  {
    canvas({
      import draw: *
      let w = 4.5
      let h = 0.55
      let items = (
        ("程序计数器 PC", rgb("#E3F2FD")),
        ("变量环境 variables", rgb("#FFF3E0")),
        ("临时变量 temps", rgb("#E8F5E9")),
        ("调用栈 frames", rgb("#FCE4EC")),
      )
      for (i, (label, color)) in items.enumerate() {
        let y = -i * (h + 0.12)
        rect((-w / 2, y), (w / 2, y + h), stroke: 0.8pt + black, fill: color, name: "b" + str(i))
        content(("b" + str(i)), text(size: 9pt)[#label])
      }
    })
  },
  caption: text(size: 9pt)[解释器执行模型],
) <fig:exec-model>
]

如图所示，解释器的执行模型由四个核心组件构成：程序计数器（PC）指向当前正在执行的指令；变量环境存储全局和局部变量的当前值；临时变量存储中间计算结果；调用栈保存函数调用时的上下文信息。解释器的核心执行循环采用`while pc < instructions.len()`驱动，每轮循环取出PC指向的指令，根据操作符类型分派到对应的处理逻辑，然后递增PC（跳转指令除外）。这种PC驱动的解释模型简洁直观，与三地址码的线性执行模型天然匹配。

对于算术和比较指令，解释器从指令中取出两个操作数，通过`eval_value`函数将Value枚举解析为运行时数值（从变量环境或临时变量中查找），执行运算后将结果存入临时变量。对于赋值指令，直接将源值写入目标变量或临时变量。对于控制流指令，J指令直接修改PC为目标标签对应的指令索引；J\<指令先求值条件，为真时修改PC，否则递增PC继续执行。对于函数调用，CALL指令触发栈帧的压栈和切换。

=== 调用栈帧设计

每个函数调用创建一个栈帧（Frame），保存调用者的上下文信息，确保函数返回后能够正确恢复执行状态。栈帧的设计直接影响递归调用的正确性——每次递归调用都需要保存独立的变量环境，否则内层调用会覆盖外层调用的局部变量。

函数调用的完整流程分为四步：(1)解释器遇到CALL指令时，首先收集前面连续PARAM指令累积的参数值；(2)将当前执行状态（PC、变量环境、临时变量）打包为Frame压入调用栈；(3)查找目标函数的入口地址（通过FUNC_BEGIN标签），将PC跳转到该地址；(4)将参数值绑定到函数的形参名，建立新的变量环境。

函数返回的流程为：(1)遇到RETURN指令时，从调用栈弹出最近的Frame；(2)将返回值（如果有的话）写入调用者指定的目标变量；(3)恢复调用者的变量环境和临时变量；(4)将PC设置为返回地址（调用点的下一条指令）。这种栈帧管理机制确保了递归调用时每层调用都有独立的变量空间，例如阶乘函数`factorial(5)`会创建5个栈帧，每个栈帧保存不同的参数值n。

```rust
pub struct Frame {
    pub return_pc: usize,                          // 返回地址
    pub variables: HashMap<String, RuntimeValue>,   // 调用者的变量环境
    pub temps: HashMap<usize, RuntimeValue>,        // 调用者的临时变量
    pub return_target: Option<Value>,               // 返回值目标
    pub was_in_function: bool,                      // 函数状态标志
}
```

内置函数`print`和`input`由解释器直接处理，不经过栈帧管理。`print`将参数值转换为字符串输出到标准输出；`input`从标准输入读取整数值。这两个内置函数为Mini-C程序提供了基本的I/O能力，满足课程设计的测试需求。

=== 执行跟踪

解释器支持执行跟踪功能，记录每一步的PC、指令和变量状态，便于调试和教学演示。斐波那契程序的执行轨迹如@fig:trace-output 所示。该截图展示了编译器对fibonacci函数逐步执行的跟踪记录，每一步显示当前PC值、正在执行的指令和所有变量的当前值。

#align(center)[
#figure(
  image("screenshot/执行轨迹.png", width: 90%),
  caption: text(size: 9pt)[斐波那契程序的执行轨迹],
) <fig:trace-output>
]

如图所示，执行轨迹详细记录了程序的每一步执行过程。通过观察变量值的变化，可以清晰地理解fibonacci函数的while循环执行逻辑：变量a和b在每次迭代中更新为前两个斐波那契数，变量i作为循环计数器递增。

=== 运行时错误检测

解释器能够检测以下5种运行时错误，如@tbl:runtime-errors 所示。

#align(center)[
#figure(
  table(
    columns: 2,
    table.header[错误类型][说明],
    [除以零], [检测除法和取模运算中的除数为零],
    [类型不匹配], [检测运算中的类型不兼容],
    [未定义函数调用], [检测调用未定义的函数],
    [未定义标签跳转], [检测跳转到不存在的标签],
    [最大步数限制], [防止无限循环，限制最大执行步数],
  ),
  caption: text(size: 9pt)[运行时错误类型],
) <tbl:runtime-errors>
]

== 扩展任务：四元式到LLVM IR转换器

=== 设计原理

四元式是一种与机器无关的中间表示，而LLVM IR是一种低级的、类型化的中间表示语言。转换器的任务是将四元式映射到LLVM IR的等价表示。LLVM IR具有以下特点：静态单赋值（SSA）形式，每个变量只赋值一次；所有值都有明确的类型；基本块以标签开始，以终结指令结束；局部变量使用alloca/store/load模式管理。

=== 映射策略

四元式到LLVM IR的映射关系如@tbl:llvm-map 所示。

#align(center)[
#figure(
  table(
    columns: 2,
    table.header[四元式操作][对应LLVM IR],
    [变量声明], [`%name = alloca i32`],
    [变量赋值], [`store i32 %val, i32* %name`],
    [变量读取], [`%t = load i32, i32* %name`],
    [算术运算], [`%t = add i32 %a, %b`],
    [比较运算], [`%t = icmp sle i32 %a, %b`],
    [条件跳转], [`br i1 %cond, label %then, label %else`],
    [无条件跳转], [`br label %target`],
    [函数调用], [`%t = call i32 @func(i32 %arg)`],
    [返回], [`ret i32 %val`],
  ),
  caption: text(size: 9pt)[四元式到LLVM IR映射关系],
) <tbl:llvm-map>
]

转换器的实现分为三个阶段：首先解析四元式文本，提取操作符和操作数；然后根据跳转指令和标签构建基本块；最后为每个四元式生成对应的LLVM IR指令。变量处理采用alloca模式：在函数开头为每个变量生成alloca指令，读取变量时生成load指令，写入变量时生成store指令。临时变量直接映射为SSA虚拟寄存器。

== 扩展任务：集成开发环境（IDE）

=== 设计原理

基于Tauri框架实现了一个跨平台桌面IDE，将编译器的所有功能集成到可视化界面中。Tauri的前端使用Web技术（HTML/CSS/JavaScript），后端使用Rust，通过Bridge进行通信。这种架构充分利用了Web技术的界面表现力和Rust的执行性能。

=== Tauri架构

IDE采用三层架构设计：前端层基于HTML + CSS + JavaScript实现，使用CodeMirror作为代码编辑器，提供语法高亮和自动缩进功能；桥接层通过Tauri Bridge连接前后端，定义了`compile_run`、`compile_tokens`、`compile_ir`、`compile_quads`、`compile_cfg`、`analyze_all`等命令接口；后端层直接调用minic编译器的各个模块，返回分析结果。

=== 核心功能

IDE提供以下核心功能：语法高亮基于正则表达式的多规则匹配，支持关键字、类型名、函数名、字符串、数字、注释等的着色；自动缩进根据代码结构（`{`和`}`）自动调整缩进级别；实时错误检查集成LSP服务器，在用户输入时实时显示编译错误和警告。

IDE提供9种分析视图，如@tbl:ide-views 所示。

#align(center)[
#figure(
  table(
    columns: 2,
    table.header[视图名称][显示内容],
    [词法流（Tokens）], [词法分析结果，显示每个Token的类型和位置],
    [语法树（AST）], [JSON格式的抽象语法树],
    [中间代码（IR）], [三地址码文本],
    [四元式（Quads）], [四元式表格],
    [优化前流图], [原始CFG的SVG可视化],
    [基本块DAG], [各基本块的DAG可视化],
    [优化后流图], [优化后CFG的SVG可视化],
    [数据流与循环], [活跃变量分析 + 循环检测报告],
    [执行轨迹], [解释器逐步执行记录],
  ),
  caption: text(size: 9pt)[IDE分析视图],
) <tbl:ide-views>
]

=== IDE界面

IDE的主界面如@fig:ide-main 所示。该截图展示了IDE的完整界面布局，左侧为代码编辑区（带语法高亮），右侧为多标签分析面板，可以切换查看不同的分析结果。

#align(center)[
#figure(
  image("screenshot/ide主页.png", width: 90%),
  caption: text(size: 9pt)[IDE主界面],
) <fig:ide-main>
]

如图所示，IDE界面分为两个主要区域：左侧是代码编辑区，支持Mini-C语言的语法高亮，关键字、类型名、函数名等使用不同颜色显示；右侧是分析面板，包含多个标签页，可以查看Token流、三地址码、四元式、CFG、DAG、执行轨迹等分析结果。用户在编辑区输入代码后，点击相应按钮即可触发编译和分析，结果实时显示在对应的标签页中。

#pagebreak()

// ===== 第四章 测试及分析 =====
= 测试及分析

== 测试数据

测试用例设计遵循覆盖性原则，从基本运算到复杂控制流、从简单函数到递归调用，逐步验证编译器的各项功能。共设计了39个测试文件，分为6个类别。测试用例如@tbl:test-cases 所示。

#align(center)[
#figure(
  table(
    columns: 4,
    table.header[序号][测试用例][用例说明][设计目的],
    [1], [算术运算], [四则运算、取模、优先级], [验证词法分析和表达式解析],
    [2], [布尔表达式], [`&&`、`||`逻辑运算], [验证逻辑运算IR生成],
    [3], [关系表达式], [`==`、`!=`、`<`、`>`等], [验证比较运算],
    [4], [全局变量], [全局变量声明与使用], [验证作用域管理],
    [5], [if/else], [条件分支语句], [验证条件跳转IR],
    [6], [while循环], [while循环结构], [验证循环IR生成],
    [7], [do-while循环], [do-while循环结构], [验证后测试循环],
    [8], [for循环], [for循环结构], [验证三段式循环],
    [9], [递归阶乘], [factorial递归函数], [验证递归调用和栈帧],
    [10], [斐波那契], [fibonacci循环实现], [验证变量和循环],
    [11], [最大公约数], [gcd循环+取模], [验证循环和取模运算],
    [12], [选择排序], [嵌套循环+条件交换], [验证复杂控制流],
    [13], [嵌套函数调用], [多层函数嵌套], [验证函数调用机制],
  ),
  caption: text(size: 9pt)[测试用例列表],
) <tbl:test-cases>
]

测试用例的设计考虑了以下维度：基本数据类型（int、float）的运算和转换；各种控制结构（if/else、while、do-while、for）的正确性；break和continue在嵌套循环中的行为；函数定义、调用和递归的正确性；常量声明和作用域管理；运算符优先级和结合性。

== 运行结果

所有13个测试用例均通过测试，编译器能够正确处理各种语言特性。测试结果如@tbl:test-results 所示。

#align(center)[
#figure(
  table(
    columns: 4,
    table.header[序号][测试用例][功能覆盖][结果],
    [1], [算术运算], [\+, \-, \*, /, %, 优先级], [通过],
    [2], [布尔表达式], [&&, \|\|], [通过],
    [3], [关系表达式], [==, !=, <, >, <=, >=], [通过],
    [4], [全局变量], [全局作用域], [通过],
    [5], [if/else], [条件分支], [通过],
    [6], [while循环], [while循环], [通过],
    [7], [do-while循环], [do-while循环], [通过],
    [8], [for循环], [for循环], [通过],
    [9], [递归阶乘], [递归函数调用], [通过],
    [10], [斐波那契], [循环+变量], [通过],
    [11], [最大公约数], [循环+取模], [通过],
    [12], [选择排序], [嵌套循环+条件], [通过],
    [13], [嵌套函数调用], [多层函数嵌套], [通过],
  ),
  caption: text(size: 9pt)[测试运行结果],
) <tbl:test-results>
]

编译器的错误检测能力覆盖了29种错误类型，如@tbl:error-summary 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[错误类别][错误数量][示例],
    [词法错误], [5种], [非法字符、未闭合字符串等],
    [语法错误], [9种], [缺少分号、缺少括号等],
    [语义错误], [10种], [类型不匹配、未声明变量等],
    [运行时错误], [5种], [除以零、未定义函数等],
  ),
  caption: text(size: 9pt)[错误检测能力统计],
) <tbl:error-summary>
]

== 结果分析

测试结果表明，Mini-C编译器的功能完整性良好，具体分析如下：

（一）词法分析器能够正确识别所有Token类型，包括关键字、标识符、字面量、运算符和分隔符，并能检测非法字符、未闭合字符串等词法错误。最长匹配原则的实现确保了`<=`不会被错误地识别为`<`和`=`两个Token。关键字识别通过查表实现，避免了为每个关键字构造独立DFA的复杂性。

（二）语法分析器能够正确解析Mini-C语言的所有语法结构，包括变量声明、控制结构（if/else、while、do-while、for）、函数定义和调用等。递归下降分析法的实现与BNF文法直接对应，代码结构清晰。运算符优先级爬升算法确保了表达式解析的正确性，支持7个优先级层次的运算符，包括赋值、逻辑或、逻辑与、比较、加减、乘除和一元运算。

（三）语义分析器能够正确进行类型检查和作用域管理，检测重复声明、未声明使用、类型不匹配、常量修改等语义错误。栈式作用域管理实现了正确的词法作用域语义——内层作用域可以访问外层变量，但外层不能访问内层变量。

（四）中间代码生成和优化模块能够正确生成三地址码和四元式，并通过常量折叠、代数化简等优化手段减少冗余计算。CFG构建和DAG分析为更高级的优化提供了基础。优化效果在包含常量表达式的测试用例中尤为明显。

（五）解释器能够正确执行编译后的中间代码，支持递归函数调用和执行跟踪。栈帧管理机制确保了函数调用和返回时上下文的正确保存和恢复。

（六）四元式到LLVM IR转换器能够正确地将四元式映射为LLVM IR，生成的IR可以通过clang编译为可执行程序。

（七）集成开发环境提供了完整的开发和分析工具，语法高亮、实时错误检查和多种分析视图功能正常。

程序的局限性包括：类型系统简单（仅支持int、float、void），不支持数组、结构体和指针等复合类型；语法分析遇到错误即停止，没有实现错误恢复机制；不支持多文件编译和标准库；优化程度有限，仅实现了基本的局部优化。

#pagebreak()

// ===== 第五章 特色与拓展 =====
= 特色与拓展

== 项目特色

本项目具有以下特色：

（一）*Rust语言实现，内存安全*。编译器完全使用Rust语言实现，充分利用了Rust的类型系统和所有权机制。TokenKind枚举的45个变体和AST节点的定义均通过Rust枚举和模式匹配实现，编译器在编译期就能检查所有可能的Token类型和AST节点类型是否被正确处理，避免了C/C++中常见的switch-case遗漏问题。Rust的所有权系统确保了字符串和数据结构在传递过程中不会出现悬垂引用或数据竞争，这对于编译器中频繁的AST节点创建和传递尤为重要。

（二）*完整的执行跟踪机制*。解释器支持逐步执行跟踪（run_with_trace），记录每一步的PC、指令和变量状态。TraceStep结构体包含pc、instruction、variables、temps和output五个字段，完整记录了执行过程中的所有状态变化。执行跟踪功能不仅便于调试（可以精确定位到哪一步出现了错误），也为教学演示提供了直观的可视化工具——学生可以通过观察变量值的变化来理解程序的执行过程。

（三）*可视化IDE与9种分析视图*。基于Tauri 2.x框架的跨平台桌面IDE，前端使用HTML + CSS + JavaScript + CodeMirror实现代码编辑器，后端通过Tauri Bridge与Rust编译器核心通信。IDE提供9种分析视图：Token流（展示词法分析结果）、AST（展示语法树结构）、IR（展示三地址码）、四元式（展示四元组表示）、优化前CFG（展示基本块划分）、DAG（展示数据流图）、优化后CFG（展示优化效果）、数据流与循环（展示活跃变量和循环信息）、执行轨迹（展示逐步执行过程）。CFG和DAG使用Graphviz DOT格式生成SVG进行可视化渲染。

（四）*LLVM IR支持*。编译器能够生成LLVM IR格式的输出，采用alloca/store/load模式管理局部变量，支持SSA形式的临时变量、条件分支（br指令）和函数调用（call指令）。生成的LLVM IR可以通过clang编译为可执行程序，实现了从Mini-C源代码到机器码的完整编译路径。这一功能展示了编译器前端与LLVM后端的对接方式，体现了编译器模块化设计的优势。

（五）*多格式输出*。支持三地址码、四元式、CFG DOT图、DAG DOT图、LLVM IR、JSON等多种输出格式，满足不同的分析和调试需求。每种格式都有对应的命令行接口（ir、quads、cfg、cfg-post、dag、json、llvm等），方便用户根据需要选择合适的输出格式。

（六）*完整的错误检测系统*。覆盖词法（5种）、语法（9种）、语义（10种）和运行时（5种）共29种错误类型，每种错误都有明确的错误代码、类型描述和源码位置信息。错误信息采用结构化的Error类型，包含error_code、message和span三个字段，便于IDE进行错误高亮和定位。

#linebreak()


== 拓展：与毕昇编译器的对比

课堂上学习的编译器流程与工业级编译器存在显著差异。以华为毕昇编译器为例，对比两者的设计理念和实现方式。

=== 毕昇编译器的基本结构

毕昇编译器是华为基于开源LLVM项目开发的高性能编译器，面向鲲鹏（Kunpeng）ARM处理器进行深度优化。毕昇编译器采用LLVM的三段式架构：前端（Frontend）负责C/C++语言的词法分析、语法分析和语义分析，将源代码转换为LLVM IR；中端（Middle-end）进行与目标无关的优化，包括数百个优化Pass；后端（Backend）进行目标相关的优化和ARM机器码生成。

=== 课堂编译器与毕昇编译器的对应关系

课堂编译器各阶段与毕昇编译器的对应关系如@tbl:bisheng-compare 所示。

#align(center)[
#figure(
  table(
    columns: 3,
    table.header[课堂编译器阶段][毕昇编译器对应][差异说明],
    [词法分析], [Clang前端Lexer], [工业编译器支持更多语言特性和预处理],
    [语法分析], [Clang前端Parser], [工业编译器使用更复杂的错误恢复技术],
    [语义分析], [Clang前端Sema], [工业编译器有更完善的类型系统和模板机制],
    [IR生成], [Clang → LLVM IR], [工业编译器使用SSA形式的LLVM IR],
    [中间优化], [LLVM opt], [工业编译器有数百个优化Pass],
    [解释执行], [无直接对应], [工业编译器直接生成机器码],
    [无], [后端代码生成], [指令选择、寄存器分配、指令调度],
  ),
  caption: text(size: 9pt)[课堂编译器与毕昇编译器的对比],
) <tbl:bisheng-compare>
]

毕昇编译器在课堂编译器的基础上增加了大量高级优化技术：自动向量化（利用NEON/SVE指令集）；循环优化（循环展开、循环融合、循环交换）；过程间优化（函数内联、逃逸分析）；鲲鹏微架构特定的指令调度优化。

=== 个人理解

通过本次课程设计与工业编译器的对比，深刻认识到编译原理的实践意义。课堂编译器覆盖了编译器的核心流程——从源代码到可执行代码的完整转换路径，但工业编译器在每个阶段都进行了深度优化。例如，毕昇编译器针对鲲鹏处理器的微架构特性进行指令调度和向量化优化，这些优化技术的基础正是课堂上学到的数据流分析、循环变换等理论。

编译原理不仅是理论知识，更是连接高级语言和硬件执行的桥梁。毕昇编译器的成功表明，深入理解编译原理对于开发高性能、高可靠性的编译工具链具有重要意义，也是国产编译器发展的理论基础。

#pagebreak()

// ===== 第六章 总结及心得体会 =====
= 总结及心得体会

== 完成任务总结

本次课程设计完成了以下工作：

（一）实现了一个Mini-C语言的完整编译器，包含词法分析、语法分析、语义分析、中间代码生成、中间代码优化和解释执行六个核心阶段，能够检测29种错误类型（词法5种、语法9种、语义10种、运行时5种）。

（二）实现了四元式到LLVM IR的转换器，支持alloca/store/load模式，生成的LLVM IR可以通过clang编译为可执行程序。

（三）基于Tauri框架实现了跨平台桌面IDE，提供语法高亮、实时错误检查和9种分析视图（Token流、AST、IR、四元式、优化前CFG、DAG、优化后CFG、数据流与循环、执行轨迹）。

（四）设计了39个测试文件，覆盖基本运算、声明语句、控制流、函数调用、递归和高级特性6个类别，所有测试均通过。

（五）通过与华为毕昇编译器的对比分析，加深了对工业级编译器的理解。

通过本次设计，深入理解了以下编译原理知识：有限自动机理论（DFA的构造与应用）；上下文无关文法（BNF文法设计、递归下降分析、运算符优先级爬升）；属性文法与语义分析（类型检查、作用域管理、符号表设计）；中间代码表示（三地址码、四元式的设计原理）；代码优化（常量折叠、代数化简、公共子表达式消除、活跃变量分析）；运行时环境（栈式函数调用、活动记录、参数传递）。

== 运行环境

- 操作系统：Linux (CachyOS 7.0.9)
- 开发工具：VS Code / RustRover
- 编程语言：Rust 2021 Edition
- 依赖库：thiserror, serde, serde_json, lsp-server, lsp-types
- 桌面框架：Tauri 2.x
- 前端技术：HTML + CSS + JavaScript + CodeMirror
- 报告工具：Typst 0.14.2

== 程序局限性

本程序存在以下局限性：

（一）类型系统简单，仅支持int、float、void三种基本类型，不支持数组、结构体、指针等复合类型。

（二）标识符和关键字区分大小写，不支持嵌套块注释。

（三）不支持指针操作和内存管理，没有实现垃圾回收机制。

（四）仅支持单文件编译，不支持多文件项目和标准库。

（五）仅提供`print`和`input`两个内置函数，I/O功能有限。

（六）语法分析器遇到错误即停止，没有实现错误恢复机制（如panic-mode或phrase-level恢复），无法一次性报告多个错误。

（七）数组支持有限，不支持多维数组。

== 心得体会

通过本次编译原理课程设计，收获颇丰：

（一）对编译器架构有了系统性的理解。编译器不是单一的程序，而是由多个相对独立的阶段组成的流水线，每个阶段有明确的输入输出接口。这种"自顶向下、逐层分解"的模块化设计思想不仅适用于编译器，也适用于其他复杂系统的构建。在实际开发中，这种模块化设计使得每个阶段可以独立测试——例如可以单独测试Lexer而不依赖Parser，单独测试Parser而不依赖语义分析，大大提高了开发效率。

（二）深刻体会到形式语言理论的实际应用价值。正则表达式对应词法分析、上下文无关文法对应语法分析、属性文法对应语义分析——这些看似抽象的理论在编译器中都有直接的体现。特别是Thompson构造法、子集构造法和DFA最小化的实现，让我对自动机理论有了更深入的理解。在实现递归下降Parser时，BNF文法的直接翻译让我真正理解了为什么课本上要花大量篇幅讲解文法设计——好的文法设计直接决定了Parser的代码结构和错误处理能力。

（三）认识到测试在编译器开发中的重要性。编译器的正确性直接影响生成代码的行为，因此需要设计覆盖各种语言特性和边界情况的测试用例。在测试过程中发现了递归调用时栈帧保存不完整、break/continue标签栈管理错误等问题，这些在单元测试中难以发现的bug通过集成测试暴露了出来。39个测试文件覆盖了6个类别，每个测试用例都有明确的设计目的，这种系统化的测试方法是保证编译器质量的关键。

（四）理解了数据结构选择对编译器实现的影响。Token采用枚举类型可以直接在Parser中模式匹配；符号表采用栈式作用域可以自然地支持嵌套作用域；IR采用三地址码便于后续优化；DAG结构可以直观地识别公共子表达式。在开发过程中，多次因为数据结构设计不当而导致后续阶段难以实现，例如最初IR的Value枚举没有区分变量和临时变量，导致优化阶段的变量分析出现错误。这些教训让我认识到，编译器开发中数据结构的设计比算法的选择更为重要。

（五）通过Rust语言的实践，体会到其类型系统和所有权机制对编译器开发的帮助。Rust的枚举和模式匹配使得AST节点和Token类型的定义清晰且安全，编译期的类型检查可以在开发阶段就发现大量错误。例如，当新增一种IR操作时，Rust编译器会强制要求在所有match分支中处理该操作，避免了遗漏。Rust的Result类型和?运算符使得错误处理简洁而安全，避免了异常传播的复杂性。

（六）通过与工业编译器（毕昇编译器）的对比，认识到理论学习与工程实践之间的差距。工业编译器在每个阶段都进行了深度优化，但其核心原理与课堂所学一致。编译原理是现代软件工具链的基础设施，深入理解编译原理对于开发高性能、高可靠性的系统软件具有重要意义。本次课程设计让我从"使用者"转变为"实现者"，对编译器的工作原理有了从理论到实践的全面认识。

#pagebreak()

// ===== 参考文献 =====
= 参考文献
#set enum(numbering: "[1]")

+ Aho A V, Lam M S, Sethi R, et al. Compilers: Principles, Techniques, and Tools[M]. 2nd ed. Pearson, 2006.

+ Cooper K D, Torczon L. Engineering a Compiler[M]. 2nd ed. Morgan Kaufmann, 2011.

+ Muchnick S S. Advanced Compiler Design and Implementation[M]. Morgan Kaufmann, 1997.

+ 陈火旺, 刘春林, 谭庆平, 等. 程序设计语言编译原理[M]. 3版. 北京: 国防工业出版社, 2010.

+ The Rust Programming Language[EB/OL]. https://doc.rust-lang.org/book/, 2024.

+ LLVM Project Documentation[EB/OL]. https://llvm.org/docs/, 2024.

+ Tauri Framework Documentation[EB/OL]. https://tauri.app/, 2024.

+ 华为技术有限公司. 毕昇编译器[EB/OL]. https://www.hikunpeng.com/developer/devkit/compiler, 2024.
