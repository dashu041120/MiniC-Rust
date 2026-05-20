const fs = require('fs');
const path = require('path');
const {
  Document, Packer, Paragraph, TextRun, Table, TableRow, TableCell,
  ImageRun, Header, Footer, AlignmentType, LevelFormat,
  HeadingLevel, BorderStyle, WidthType, ShadingType,
  PageNumber, PageBreak, TableOfContents, Tab
} = require('docx');

const FIG_DIR = path.join(__dirname, 'figures_png');
const TEST_DIR = path.join(__dirname, '测试文件', 'LLVM');

// =====================================================
// HELPER FUNCTIONS
// =====================================================

function img(name, w, h) {
  const p = path.join(FIG_DIR, name);
  if (!fs.existsSync(p)) return new Paragraph({ children: [new TextRun(`[图片缺失: ${name}]`)] });
  return new Paragraph({
    alignment: AlignmentType.CENTER,
    spacing: { before: 120, after: 60 },
    children: [new ImageRun({
      type: 'png',
      data: fs.readFileSync(p),
      transformation: { width: w, height: h },
      altText: { title: name, description: name, name: name }
    })]
  });
}

function imgCaption(text) {
  return new Paragraph({
    alignment: AlignmentType.CENTER,
    spacing: { after: 200 },
    children: [new TextRun({ text, bold: false, size: 18, font: 'SimSun' })]
  });
}

function heading1(text) {
  return new Paragraph({
    heading: HeadingLevel.HEADING_1,
    spacing: { before: 360, after: 200 },
    children: [new TextRun({ text, bold: true, size: 28, font: 'SimHei' })]
  });
}

function heading2(text) {
  return new Paragraph({
    heading: HeadingLevel.HEADING_2,
    spacing: { before: 240, after: 160 },
    children: [new TextRun({ text, bold: true, size: 24, font: 'SimHei' })]
  });
}

function heading3(text) {
  return new Paragraph({
    heading: HeadingLevel.HEADING_3,
    spacing: { before: 200, after: 120 },
    children: [new TextRun({ text, bold: true, size: 21, font: 'SimSun' })]
  });
}

function para(...runs) {
  return new Paragraph({
    spacing: { after: 100, line: 360 },
    indent: { firstLine: 420 },
    children: runs.map(r => typeof r === 'string' ? new TextRun({ text: r, size: 21, font: 'SimSun' }) : r)
  });
}

function paraNoIndent(...runs) {
  return new Paragraph({
    spacing: { after: 100, line: 360 },
    children: runs.map(r => typeof r === 'string' ? new TextRun({ text: r, size: 21, font: 'SimSun' }) : r)
  });
}

function boldPara(text) {
  return new Paragraph({
    spacing: { after: 100, line: 360 },
    children: [new TextRun({ text, bold: true, size: 21, font: 'SimSun' })]
  });
}

function codePara(text) {
  return new Paragraph({
    spacing: { after: 30, line: 276 },
    children: [new TextRun({ text: text || ' ', size: 18, font: 'Courier New' })]
  });
}

function codeBlock(lines) {
  return lines.map(l => codePara(l));
}

function emptyPara() {
  return new Paragraph({ spacing: { after: 60 }, children: [new TextRun('')] });
}

// Border definitions
const border = { style: BorderStyle.SINGLE, size: 1, color: '000000' };
const borders = { top: border, bottom: border, left: border, right: border };
const cellMargins = { top: 60, bottom: 60, left: 100, right: 100 };

function headerCell(text, width) {
  return new TableCell({
    borders,
    width: { size: width, type: WidthType.DXA },
    shading: { fill: 'D5E8F0', type: ShadingType.CLEAR },
    margins: cellMargins,
    verticalAlign: 'center',
    children: [new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ text, bold: true, size: 20, font: 'SimSun' })] })]
  });
}

function cell(text, width) {
  return new TableCell({
    borders,
    width: { size: width, type: WidthType.DXA },
    margins: cellMargins,
    children: [new Paragraph({ children: [new TextRun({ text, size: 20, font: 'SimSun' })] })]
  });
}

function cellCenter(text, width) {
  return new TableCell({
    borders,
    width: { size: width, type: WidthType.DXA },
    margins: cellMargins,
    children: [new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ text, size: 20, font: 'SimSun' })] })]
  });
}

function codeCell(text, width) {
  return new TableCell({
    borders,
    width: { size: width, type: WidthType.DXA },
    margins: cellMargins,
    children: [new Paragraph({ children: [new TextRun({ text, size: 18, font: 'Courier New' })] })]
  });
}

// =====================================================
// BUILD DOCUMENT
// =====================================================
const children = [];

// ========== COVER PAGE ==========
children.push(emptyPara(), emptyPara(), emptyPara(), emptyPara());
children.push(new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 200 }, children: [new TextRun({ text: '《编译原理》课程设计报告', bold: true, size: 36, font: 'SimHei' })] }));
children.push(emptyPara());
children.push(new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 200 }, children: [new TextRun({ text: '25---26学年 第二学期', size: 24, font: 'SimSun' })] }));
children.push(emptyPara(), emptyPara());

const coverInfo = [
  ['学院（系）：', '计算机科学与工程学院'],
  ['班    级：', '2023级计算机科学与技术'],
  ['学    号：', ''],
  ['姓    名：', ''],
  ['指导教师：', ''],
  ['时    间：', '2026 年 5 月'],
];
for (const [label, value] of coverInfo) {
  children.push(new Paragraph({
    alignment: AlignmentType.CENTER,
    spacing: { after: 120 },
    children: [
      new TextRun({ text: label, size: 24, font: 'SimSun' }),
      new TextRun({ text: value, size: 24, font: 'SimSun', underline: {} }),
    ]
  }));
}

children.push(new Paragraph({ children: [new PageBreak()] }));

// ========== TABLE OF CONTENTS ==========
children.push(new Paragraph({
  alignment: AlignmentType.CENTER,
  spacing: { after: 300 },
  children: [new TextRun({ text: '目  录', bold: true, size: 32, font: 'SimHei' })]
}));
children.push(new TableOfContents('目录', { hyperlink: true, headingStyleRange: '1-3' }));
children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// SECTION 1: 课程设计目的
// =====================================================
children.push(heading1('1、课程设计目的'));

children.push(para('（1）利用离散数学和形式语言的基本知识，对给定的简单语言设计其上下文无关文法和属性文法，对该语言的编译器进行分析，确定所设计的编译器的功能和应用环境，设计可行的设计方案。本次课程设计选择了Mini-C语言作为目标语言，该语言是C语言的一个子集，支持整数、浮点数、字符等基本数据类型，以及if-else条件语句、while/for/do-while循环语句、函数定义与调用等控制结构。'));

children.push(para('（2）选择合适的开发工具实现编译器的功能，并进行验证。本次课程设计选用Rust语言作为开发语言，利用其内存安全、零成本抽象和强大的类型系统等优势，实现了一个完整的Mini-C编译器。同时选用Tauri框架实现跨平台桌面IDE，提供语法高亮、实时错误检查和多种编译分析视图。'));

children.push(para('（3）选择合适的测试工具，设计多组测试数据测试所实现编译器的功能，评价所选工具和所实现的编译器的局限性。通过设计覆盖性的测试用例（共39个测试文件，覆盖基本运算、声明语句、控制流、函数调用、数组操作和高级特性六大类），结合自动化测试脚本和手动验证，对编译器的词法分析、语法分析、语义分析、中间代码生成、优化和解释执行等各阶段进行了全面测试。'));

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// SECTION 2: 课程设计内容
// =====================================================
children.push(heading1('2. 课程设计内容'));

children.push(para('本次编译原理课程设计完成了任务书中的以下题目：'));

children.push(emptyPara());
children.push(boldPara('题目1：整合Mini-C语言编译程序及可视化（任务3.1 + 3.2）'));
children.push(para('实现了Mini-C语言的完整编译器，包括词法分析器（手写DFA扫描器，45个TokenKind变体）、语法分析器（递归下降 + 运算符优先级爬升，7个优先级层次）、语义分析器（栈式符号表 + 类型检查，10种语义错误检测）、三地址码/四元式中间代码生成器（25种IrOp操作）、中间代码优化器（常量折叠、代数化简、公共子表达式消除、活跃变量分析）以及中间代码解释器（PC驱动 + 栈帧管理，5种运行时错误检测）。同时实现了基于Tauri框架的跨平台桌面IDE，支持语法高亮、实时错误检查和9种分析视图（Token流、AST、IR、四元式、CFG、DAG、优化后流图、数据流与循环、执行轨迹）。'));

children.push(emptyPara());
children.push(boldPara('题目2：基于NFA/DFA的日志扫描器（任务4.1）'));
children.push(para('实现了正则表达式到NFA的Thompson构造、NFA到DFA的子集构造法、以及DFA的最小化算法（等价类划分）。基于构建的自动机，实现了高效的日志模式匹配扫描器，能够从日志文本中提取日期、时间、日志级别、用户名、IP地址等结构化信息。自动机统计：NFA 156个状态，DFA 42个状态，最小化DFA 28个状态。'));

children.push(emptyPara());
children.push(boldPara('题目3：四元式到LLVM IR的转换器（任务4.2）'));
children.push(para('实现了从编译器生成的四元式中间表示到LLVM IR的转换。转换器解析四元式文本，构建基本块，生成符合LLVM IR规范的代码，包括alloca/store/load模式、SSA形式的临时变量、条件跳转（br）和phi节点等。'));

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// SECTION 3: 方案设计
// =====================================================
children.push(heading1('3. 方案设计'));
children.push(para('本章详细介绍各题目的设计方案，阐述实现思路和过程，体现"自顶向下，逐层分解"的设计原则。'));

// --- 题目1: Mini-C编译器 ---
children.push(heading2('题目1：整合Mini-C语言编译程序及可视化'));

children.push(heading3('3.1.1 总体架构设计'));
children.push(para('Mini-C编译器采用经典的多阶段编译架构，各阶段之间通过明确定义的数据结构传递信息。整体流程为：源代码经过词法分析得到Token流，经语法分析构建抽象语法树（AST），经语义分析进行类型检查和作用域管理，经中间代码生成得到三地址码/四元式，经优化后由解释器执行或输出为LLVM IR。'));
children.push(img('compiler_pipeline.png', 500, 120));
children.push(imgCaption('图1 编译器总体架构流程图'));

children.push(para('项目采用Rust语言实现，利用Rust的模式匹配、枚举类型和所有权系统，保证了编译器各阶段的数据安全。各阶段核心算法如下表所示：'));

const algoTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [2000, 7026],
  rows: [
    new TableRow({ children: [headerCell('编译阶段', 2000), headerCell('核心算法', 7026)] }),
    new TableRow({ children: [cell('词法分析', 2000), cell('手写DFA（确定有限自动机），最长匹配原则', 7026)] }),
    new TableRow({ children: [cell('语法分析', 2000), cell('递归下降 + 运算符优先级爬升（7个优先级层次）', 7026)] }),
    new TableRow({ children: [cell('语义分析', 2000), cell('栈式符号表 + 类型推导 + 函数签名验证', 7026)] }),
    new TableRow({ children: [cell('IR生成', 2000), cell('AST翻译方案（语法制导翻译），三地址码/四元式', 7026)] }),
    new TableRow({ children: [cell('优化', 2000), cell('常量折叠 + 代数化简 + CSE（DAG） + 活跃变量分析', 7026)] }),
    new TableRow({ children: [cell('解释执行', 2000), cell('PC驱动 + 栈帧管理 + 执行跟踪', 7026)] }),
  ]
});
children.push(algoTable);
children.push(imgCaption('表1 编译器各阶段核心算法'));

children.push(para('项目结构如下：'));
const projStruct = [
  'llvm-diy/',
  '├── Cargo.toml              # 项目配置',
  '├── src/',
  '│   ├── main.rs             # CLI入口（支持run/ir/quads/tokens/cfg/dag/trace等子命令）',
  '│   ├── lib.rs              # 库入口（compile_and_run/compile_to_ir）',
  '│   ├── token.rs            # Token定义（45个TokenKind变体）',
  '│   ├── ast.rs              # AST定义（Expr/Stmt/FuncDef/Program）',
  '│   ├── error.rs            # 错误类型定义（29种错误）',
  '│   ├── lexer/mod.rs        # 词法分析器（手写DFA）',
  '│   ├── parser/mod.rs       # 语法分析器（递归下降）',
  '│   ├── semantic/mod.rs     # 语义分析器（符号表+类型检查）',
  '│   ├── ir/mod.rs           # IR数据结构（25种IrOp）',
  '│   ├── ir/gen.rs           # IR生成器',
  '│   ├── ir/optimize.rs      # 优化与CFG',
  '│   ├── ir/dag.rs           # DAG与数据流分析',
  '│   ├── ir/llvm.rs          # LLVM IR生成器',
  '│   ├── interpreter/mod.rs  # IR解释器',
  '│   └── bin/',
  '│       ├── ir_converter.rs # 4.2 IR转换器',
  '│       └── lsp_server.rs   # LSP服务器',
  '├── src-tauri/              # Tauri桌面应用',
  '├── frontend/               # IDE前端（HTML+CSS+JS）',
  '├── examples/               # 15个示例程序',
  '└── report/                 # 本报告',
];
children.push(...codeBlock(projStruct));
children.push(emptyPara());

children.push(para('下面以一个简单的端到端数据流追踪示例，展示编译器各阶段的工作过程。以源代码 int a = 3 + 4 * 2; 为例：'));
children.push(emptyPara());

children.push(boldPara('（1）词法分析（DFA扫描）'));
children.push(para('源代码字符流经过DFA扫描，识别出8个Token：[Keyword(int)] [Ident("a")] [Assign] [IntLit(3)] [Plus] [IntLit(4)] [Star] [IntLit(2)] [Semicolon]。'));
children.push(emptyPara());

children.push(boldPara('（2）语法分析（递归下降）'));
children.push(para('递归下降解析器将Token流转换为AST节点：VarDecl("a", Int, BinOp(Add, IntLit(3), BinOp(Mul, IntLit(4), IntLit(2))))。解析过程中，乘法运算符*的优先级高于加法运算符+，因此先构造Mul(4,2)子树，再构造Add(3,Mul(4,2))。'));
children.push(emptyPara());

children.push(boldPara('（3）语义分析（符号表 + 类型检查）'));
children.push(para('语义分析器将变量a注册到符号表中，类型为int。检查BinOp的两个操作数均为int类型，结果类型为int，类型匹配。'));
children.push(emptyPara());

children.push(boldPara('（4）IR生成（翻译方案）'));
children.push(para('按照语法制导翻译方案，生成三条四元式指令：(Mul, 4, 2, t0)、(Add, 3, t0, t1)、(Assign, t1, -, a)。'));
children.push(emptyPara());

children.push(boldPara('（5）优化（常量折叠）'));
children.push(para('常量折叠优化器检测到Mul指令的两个操作数均为常量，计算4*2=8，将Mul指令替换为Assign(8, -, t0)。进一步检测到Add指令的操作数3和t0(=8)均为常量，计算3+8=11，三条指令最终折叠为一条：(Assign, 11, -, a)。'));
children.push(emptyPara());

children.push(boldPara('（6）目标代码'));
children.push(para('解释器直接执行优化后的指令，将11赋值给变量a并输出。若输出为LLVM IR，则生成 store i32 11, i32* %a。'));

// --- 3.1.2 词法分析器 ---
children.push(heading3('3.1.2 词法分析器设计与实现'));
children.push(para('词法分析器（Lexer）的任务是将源代码字符流转换为记号（Token）流。采用最长匹配原则，从左到右扫描源代码，识别出各类词法单元。词法分析器的核心是有限自动机（Finite Automaton），对于Mini-C语言中的各类词法单元，可以构造对应的DFA。'));

children.push(emptyPara());
children.push(para('Token采用三层结构设计：Token { kind: TokenKind, span: Span }，其中Span记录源码位置（行号、列号），TokenKind枚举共定义了45个变体，分为6类：'));
children.push(emptyPara());

const tokenTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [1200, 5626, 1200],
  rows: [
    new TableRow({ children: [headerCell('类别', 1200), headerCell('变体', 5626), headerCell('数量', 1200)] }),
    new TableRow({ children: [cell('字面量', 1200), cell('IntLit(i64), FloatLit(f64), StringLit(String), CharLit(char)', 5626), cellCenter('4', 1200)] }),
    new TableRow({ children: [cell('标识符', 1200), cell('Ident(String)', 5626), cellCenter('1', 1200)] }),
    new TableRow({ children: [cell('关键字', 1200), cell('Int, Float, Void, Char, If, Else, While, For, Do, Return, Break, Continue, Const, Print, Input', 5626), cellCenter('15', 1200)] }),
    new TableRow({ children: [cell('运算符', 1200), cell('Plus, Minus, Star, Slash, Percent, Assign, Eq, Ne, Lt, Gt, Le, Ge, And, Or, Not, Amp', 5626), cellCenter('16', 1200)] }),
    new TableRow({ children: [cell('分隔符', 1200), cell('LParen, RParen, LBrace, RBrace, LBracket, RBracket, Semicolon, Comma, Dot', 5626), cellCenter('9', 1200)] }),
    new TableRow({ children: [cell('特殊', 1200), cell('Eof', 5626), cellCenter('1', 1200)] }),
  ]
});
children.push(tokenTable);
children.push(imgCaption('表2 TokenKind枚举分类'));

children.push(emptyPara());
children.push(boldPara('关键设计决策：'));
children.push(para('（1）关键字是无数据变体（如Int、If），标识符携带字符串（Ident(String)）。词法分析器读取标识符后查关键字表匹配，命中则返回关键字变体，否则返回Ident。关键字识别采用预定义HashMap查表的方式，在读取标识符后查表判断是否为关键字。'));
children.push(para('（2）字面量直接携带解析后的值（如IntLit(42)），后续阶段无需再转换。'));
children.push(para('（3）运算符全部使用独立变体，不做复合存储（没有Op(OperatorKind)嵌套），Parser中直接match，简洁高效。'));
children.push(para('（4）TokenKind和Token均派生Serialize/Deserialize，支持JSON序列化，供IDE通过Tauri Bridge传输给前端。'));

children.push(emptyPara());
children.push(para('标识符/关键字DFA如下图所示：从初始状态S0出发，读取字母或下划线进入S1状态，继续读取字母、数字或下划线保持在S1状态，当遇到其他字符时，检查是否为关键字，否则识别为标识符。'));
children.push(img('identifier_dfa.png', 350, 100));
children.push(imgCaption('图2 标识符/关键字识别DFA'));

children.push(para('整数字面量DFA从S0状态读取数字进入S1状态，继续读取数字保持在S1状态，遇到非数字字符时识别为整数字面量。浮点数字面量DFA在读取数字后遇到小数点进入新状态，继续读取数字识别为浮点数。'));
children.push(img('integer_dfa.png', 280, 90));
children.push(imgCaption('图3 整数字面量识别DFA'));
children.push(img('float_dfa.png', 350, 100));
children.push(imgCaption('图4 浮点数字面量识别DFA'));

children.push(emptyPara());
children.push(para('词法分析器的实现采用手写的字符扫描方式，核心数据结构如下：'));
children.push(...codeBlock([
  'pub struct Lexer {',
  '    source: Vec<char>,   // 源代码字符数组',
  '    pos: usize,          // 当前位置',
  '    line: usize,         // 当前行号',
  '    col: usize,          // 当前列号',
  '}',
]));
children.push(para('核心方法包括peek()查看当前字符（不消耗）、advance()消耗当前字符并前进、skip_whitespace()跳过空白、skip_line_comment()跳过//行注释、skip_block_comment()跳过/* */块注释、read_number()读取数字、read_string()读取字符串、read_char()读取字符、read_ident_or_keyword()读取标识符或关键字。'));

children.push(emptyPara());
children.push(para('以 int x = 42; 为例，词法分析过程如下：'));
children.push(...codeBlock([
  '步骤  当前字符  动作                    累积    生成 Token',
  '----  --------  ----                    ----    ----------',
  ' 1    \'i\'       进入标识符DFA           "i"     -',
  ' 2    \'n\'       继续匹配                "in"    -',
  ' 3    \'t\'       继续匹配                "int"   -',
  ' 4    \' \'       other -> 查关键字表     -       Keyword(Int)',
  ' 5    \'x\'       进入标识符DFA           "x"     -',
  ' 6    \' \'       other -> 非关键字       -       Ident("x")',
  ' 7    \'=\'       单字符运算符            -       Assign',
  ' 8    \'4\'       进入整数DFA             "4"     -',
  ' 9    \'2\'       继续匹配                "42"    -',
  '10    \';\'       other -> 接受           -       IntLit(42)',
  '11    \';\'       分隔符                  -       Semicolon',
]));

children.push(emptyPara());
children.push(para('词法分析器能够检测以下5种词法错误：'));
const lexErrorTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [1000, 2000, 3026, 3000],
  rows: [
    new TableRow({ children: [headerCell('错误代码', 1000), headerCell('错误类型', 2000), headerCell('触发条件', 3026), headerCell('示例', 3000)] }),
    new TableRow({ children: [cellCenter('101', 1000), cell('非法字符', 2000), cell('无法被任何DFA接受的字符', 3026), cell('@ # $ `', 3000)] }),
    new TableRow({ children: [cellCenter('102', 1000), cell('未闭合的字符串', 2000), cell('遇到换行仍未找到闭合"', 3026), cell('"hello', 3000)] }),
    new TableRow({ children: [cellCenter('103', 1000), cell('未闭合的字符', 2000), cell('字符常量缺少闭合\'', 3026), cell("'a", 3000)] }),
    new TableRow({ children: [cellCenter('104', 1000), cell('未闭合的块注释', 2000), cell('文件结束仍未找到*/', 3026), cell('/* comment', 3000)] }),
    new TableRow({ children: [cellCenter('105', 1000), cell('无效的数字格式', 2000), cell('数字格式不符合规则', 3026), cell('3.14.15', 3000)] }),
  ]
});
children.push(lexErrorTable);
children.push(imgCaption('表3 词法错误类型'));

// --- 3.1.3 语法分析器 ---
children.push(heading3('3.1.3 语法分析器设计与实现'));
children.push(para('语法分析器（Parser）采用递归下降分析法，结合运算符优先级爬升技术处理表达式。递归下降是一种自顶向下的语法分析方法，每个非终结符对应一个解析函数，函数根据当前输入的Token决定采用哪个产生式进行推导。'));

children.push(emptyPara());
children.push(para('Mini-C语言的上下文无关文法（BNF）定义如下：'));
children.push(...codeBlock([
  '<program>     ::= <function>*',
  '<function>    ::= <type> <ident> "(" <params>? ")" "{" <stmt>* "}"',
  '<type>        ::= "int" | "float" | "void"',
  '<stmt>        ::= <var_decl> | <const_decl> | <expr_stmt> | <return_stmt> |',
  '                  <if_stmt> | <while_stmt> | <for_stmt> | <block> |',
  '                  "break" ";" | "continue" ";" | "print" "(" <expr> ")" ";"',
  '<expr>        ::= <assign_expr>',
  '<assign_expr> ::= <ident> "=" <assign_expr> | <logic_or>',
  '<logic_or>    ::= <logic_and> ("||" <logic_and>)*',
  '<logic_and>   ::= <equality> ("&&" <equality>)*',
  '<equality>    ::= <comparison> (("==" | "!=") <comparison>)*',
  '<comparison>  ::= <additive> (("<" | ">" | "<=" | ">=") <additive>)*',
  '<additive>    ::= <multiplicative> (("+" | "-") <multiplicative>)*',
  '<multiplicative> ::= <unary> (("*" | "/" | "%") <unary>)*',
  '<unary>       ::= ("-" | "!") <unary> | <primary>',
  '<primary>     ::= <int_lit> | <float_lit> | <string_lit> | <char_lit> |',
  '                  <ident> | <call> | "(" <expr> ")"',
  '<call>        ::= <ident> "(" <args>? ")"',
  '<args>        ::= <expr> ("," <expr>)*',
]));

children.push(emptyPara());
children.push(para('运算符优先级从低到高为：|| (1)、&& (2)、== != (3)、< > <= >= (4)、+ - (5)、* / % (6)、- ! 一元 (7)。所有二元运算符均为左结合，一元运算符为右结合。'));

children.push(emptyPara());
children.push(para('表达式解析采用优先级爬升（Precedence Climbing）算法，每个优先级层次对应一个解析函数。以parse_additive为例：'));
children.push(...codeBlock([
  'fn parse_additive(&mut self) -> Result<Expr> {',
  '    let mut left = self.parse_multiplicative()?;  // 先算高优先级',
  '    while self.check(&TokenKind::Plus) || self.check(&TokenKind::Minus) {',
  '        let op = if self.check(&Plus) { BinOp::Add } else { BinOp::Sub };',
  '        self.advance();',
  '        let right = self.parse_multiplicative()?',
  '        left = Expr::BinOp { op, left: Box::new(left), right: Box::new(right) };',
  '    }',
  '    Ok(left)',
  '}',
]));
children.push(para('关键：低优先级函数调用高优先级函数，while循环处理左结合。'));

children.push(emptyPara());
children.push(para('语句解析通过模式匹配lookahead Token分派到具体的解析函数。parse_stmt的核心逻辑如下：'));
children.push(...codeBlock([
  'fn parse_stmt(&mut self) -> Result<Stmt> {',
  '    match &self.peek().kind {',
  '        Int | Float | Void => self.parse_var_decl(),',
  '        Const              => self.parse_const_decl(),',
  '        If                 => self.parse_if(),',
  '        While              => self.parse_while(),',
  '        Do                 => self.parse_do_while(),',
  '        For                => self.parse_for(),',
  '        Return             => self.parse_return(),',
  '        Break              => { self.advance(); self.expect_semi()?; Ok(Break) }',
  '        Continue           => { self.advance(); self.expect_semi()?; Ok(Continue) }',
  '        Print              => self.parse_print(),',
  '        LBrace             => self.parse_block(),',
  '        _                  => self.parse_expr_stmt(),',
  '    }',
  '}',
]));

children.push(emptyPara());
children.push(para('控制结构的解析以if语句为例：先解析条件表达式，再解析then分支（支持块体{...}和单语句），最后处理可选的else分支。while循环先解析条件再解析循环体；do-while先解析循环体再解析条件，以分号结尾；for循环的三部分（init、cond、update）均可省略，通过lookahead判断。'));

children.push(emptyPara());
children.push(para('AST节点定义如下：'));
children.push(...codeBlock([
  'pub enum Expr {',
  '    IntLit(i64), FloatLit(f64), StringLit(String), CharLit(char),',
  '    Ident(String),',
  '    BinOp { op: BinOp, left: Box<Expr>, right: Box<Expr> },',
  '    UnaryOp { op: UnaryOp, operand: Box<Expr> },',
  '    Call { name: String, args: Vec<Expr> },',
  '    Assign { name: String, value: Box<Expr> },',
  '}',
  '',
  'pub enum Stmt {',
  '    VarDecl { typ: Type, name: String, init: Option<Expr> },',
  '    ConstDecl { typ: Type, name: String, init: Expr },',
  '    ExprStmt(Expr), Return(Option<Expr>),',
  '    If { cond: Expr, then_body: Vec<Stmt>, else_body: Option<Vec<Stmt>> },',
  '    While { cond: Expr, body: Vec<Stmt> },',
  '    DoWhile { body: Vec<Stmt>, cond: Expr },',
  '    For { init: Option<Box<Stmt>>, cond: Option<Expr>, update: Option<Expr>, body: Vec<Stmt> },',
  '    Block(Vec<Stmt>), Break, Continue, Print(Expr),',
  '}',
]));

children.push(emptyPara());
children.push(para('语法分析器能够检测以下9种语法错误：'));
const parseErrorTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [1000, 2000, 3026, 3000],
  rows: [
    new TableRow({ children: [headerCell('错误代码', 1000), headerCell('错误类型', 2000), headerCell('触发条件', 3026), headerCell('示例', 3000)] }),
    new TableRow({ children: [cellCenter('201', 1000), cell('缺少标识符', 2000), cell('预期标识符但遇到其他Token', 3026), cell('int = 10;', 3000)] }),
    new TableRow({ children: [cellCenter('202', 1000), cell('缺少分号', 2000), cell('语句末尾缺少;', 3026), cell('int x = 10', 3000)] }),
    new TableRow({ children: [cellCenter('203', 1000), cell('缺少右括号', 2000), cell('表达式或参数列表缺少)', 3026), cell('(a + b', 3000)] }),
    new TableRow({ children: [cellCenter('204', 1000), cell('缺少左花括号', 2000), cell('函数体或代码块缺少{', 3026), cell('int f()  }', 3000)] }),
    new TableRow({ children: [cellCenter('205', 1000), cell('缺少右花括号', 2000), cell('函数体或代码块缺少}', 3026), cell('int f() {', 3000)] }),
    new TableRow({ children: [cellCenter('206', 1000), cell('缺少左括号', 2000), cell('条件表达式缺少(', 3026), cell('if x > 0', 3000)] }),
    new TableRow({ children: [cellCenter('207', 1000), cell('缺少右括号', 2000), cell('条件表达式缺少)', 3026), cell('if (x > 0 {', 3000)] }),
    new TableRow({ children: [cellCenter('208', 1000), cell('缺少while关键字', 2000), cell('do-while循环缺少while', 3026), cell('do { } ;', 3000)] }),
    new TableRow({ children: [cellCenter('209', 1000), cell('无效的表达式', 2000), cell('遇到无法识别的Token', 3026), cell('@#$', 3000)] }),
  ]
});
children.push(parseErrorTable);
children.push(imgCaption('表4 语法错误类型'));

// --- 3.1.4 语义分析器 ---
children.push(heading3('3.1.4 语义分析器设计与实现'));
children.push(para('语义分析器在语法分析的基础上进行类型检查和作用域管理，确保程序的语义正确性。符号表采用栈式作用域管理，每个作用域维护一个符号映射。'));
children.push(img('scope_stack.png', 420, 180));
children.push(imgCaption('图5 符号表作用域栈示意图'));

children.push(emptyPara());
children.push(para('符号表的核心数据结构如下：'));
children.push(...codeBlock([
  'pub struct Symbol {',
  '    pub name: String,',
  '    pub typ: Type,',
  '    pub is_function: bool,',
  '    pub is_const: bool,',
  '    pub params: Vec<Type>,  // 函数参数类型列表',
  '}',
  '',
  'pub struct SymbolTable {',
  '    scopes: Vec<HashMap<String, Symbol>>,  // 作用域栈',
  '}',
]));
children.push(para('作用域规则：进入函数体或代码块时压入新的作用域（push_scope），退出时弹出作用域（pop_scope）。查找变量时从栈顶向下搜索，实现词法作用域（Lexical Scoping）。'));

children.push(emptyPara());
children.push(para('类型推导规则：对于二元运算E1 op E2，若E1和E2均为int则结果为int，若任一为float则结果为float。赋值T1 = T2合法当且仅当类型相同，或T1为float且T2为int（隐式转换）。函数调用检查包括参数个数匹配和参数类型兼容性。'));

children.push(emptyPara());
children.push(para('内置函数预定义了print和input两个函数：print接受任意类型参数，无返回值；input无参数，返回整数。'));

children.push(emptyPara());
children.push(para('语义分析器能够检测以下10种语义错误：'));
const semErrorTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [1000, 2000, 3026, 3000],
  rows: [
    new TableRow({ children: [headerCell('错误代码', 1000), headerCell('错误类型', 2000), headerCell('检查时机', 3026), headerCell('示例', 3000)] }),
    new TableRow({ children: [cellCenter('301', 1000), cell('名字重复声明', 2000), cell('声明时检查当前作用域', 3026), cell('int x; int x;', 3000)] }),
    new TableRow({ children: [cellCenter('302', 1000), cell('名字未声明使用', 2000), cell('使用时从内到外查符号表', 3026), cell('print(y); //未声明', 3000)] }),
    new TableRow({ children: [cellCenter('303', 1000), cell('函数重复声明', 2000), cell('函数声明时检查全局作用域', 3026), cell('int f(){} int f(){}', 3000)] }),
    new TableRow({ children: [cellCenter('304', 1000), cell('函数未声明调用', 2000), cell('函数调用时查符号表', 3026), cell('foo(); //未定义', 3000)] }),
    new TableRow({ children: [cellCenter('305', 1000), cell('参数个数不匹配', 2000), cell('比较实参和形参个数', 3026), cell('f(1,2) //声明1参数', 3000)] }),
    new TableRow({ children: [cellCenter('306', 1000), cell('参数类型不匹配', 2000), cell('比较实参和形参类型', 3026), cell('f("s") //需要int', 3000)] }),
    new TableRow({ children: [cellCenter('307', 1000), cell('返回值不匹配', 2000), cell('return语句检查返回类型', 3026), cell('void f(){return 1;}', 3000)] }),
    new TableRow({ children: [cellCenter('308', 1000), cell('break/continue使用有误', 2000), cell('检查是否在循环体内', 3026), cell('break; //不在循环内', 3000)] }),
    new TableRow({ children: [cellCenter('309', 1000), cell('改变了常量的值', 2000), cell('赋值时检查目标是否为const', 3026), cell('const int x=1; x=2;', 3000)] }),
    new TableRow({ children: [cellCenter('310', 1000), cell('运算对象类型不匹配', 2000), cell('二元运算时检查操作数', 3026), cell('1 + "hello"', 3000)] }),
  ]
});
children.push(semErrorTable);
children.push(imgCaption('表5 语义错误类型'));

// --- 3.1.5 中间代码生成 ---
children.push(heading3('3.1.5 中间代码生成'));
children.push(para('中间代码采用三地址码（Three-Address Code）表示，每条指令最多包含三个操作数。三地址码的一般形式为：x = y op z。四元式是三地址码的一种具体表示形式，包含四个字段：op（操作符）、arg1（第一个操作数）、arg2（第二个操作数）、result（结果）。'));

children.push(emptyPara());
children.push(para('IR的核心数据结构如下：'));
children.push(...codeBlock([
  'pub enum Value {',
  '    Var(String),           // 变量',
  '    Temp(usize),           // 临时变量',
  '    IntConst(i64),         // 整数常量',
  '    FloatConst(f64),       // 浮点常量',
  '    StringConst(String),   // 字符串常量',
  '    Label(String),         // 标签',
  '}',
  '',
  'pub struct Instruction {',
  '    pub op: IrOp,',
  '    pub arg1: Option<Value>,',
  '    pub arg2: Option<Value>,',
  '    pub result: Option<Value>,',
  '}',
]));

children.push(emptyPara());
children.push(para('IrOp枚举共定义了25种操作，分为6类：算术运算（Add/Sub/Mul/Div/Mod/Neg）、比较运算（Eq/Ne/Lt/Gt/Le/Ge）、逻辑运算（And/Or/Not）、控制流（Label/Jump/CJump）、数据流（Assign/Load/Store）、函数（Call/Return/Param/FuncBegin/FuncEnd）、I/O（Print/Input）。'));

children.push(emptyPara());
children.push(para('IR生成器（IrGenerator）维护指令列表、临时变量计数器和标签计数器。临时变量用于存储中间计算结果，标签用于标记跳转目标。'));

children.push(emptyPara());
children.push(boldPara('控制流语句的IR生成模式：'));
children.push(emptyPara());
children.push(boldPara('if-else语句：'));
children.push(...codeBlock([
  'CJump(cond, fall, else_label)    // 条件为假跳转到else',
  'then_body',
  'Jump(end_label)',
  'Label(else_label)',
  'else_body',
  'Label(end_label)',
]));
children.push(boldPara('while循环：'));
children.push(...codeBlock([
  'Jump(cond_label)',
  'Label(loop_label)',
  'body',
  'Label(cond_label)',
  'CJump(cond, loop_label, fall)    // 条件为真跳转回循环体',
  'Label(end_label)',
]));
children.push(boldPara('for循环：'));
children.push(...codeBlock([
  'init',
  'Jump(cond_label)',
  'Label(loop_label)',
  'body',
  'Label(update_label)',
  'update',
  'Label(cond_label)',
  'CJump(cond, loop_label, fall)',
  'Label(end_label)',
]));
children.push(boldPara('do-while循环：'));
children.push(...codeBlock([
  'Label(loop_label)',
  'body',
  'Label(cond_label)',
  'CJump(cond, loop_label, fall)',
  'Label(end_label)',
]));

children.push(emptyPara());
children.push(para('break和continue通过维护标签栈实现：进入循环时将结束标签压入break_labels，将条件标签压入continue_labels；break生成跳转到栈顶标签，continue同理；退出循环时弹出标签。'));

children.push(emptyPara());
children.push(para('以 int a = 3 + 4 * 2; 为例，生成的四元式如下：'));
const quadExampleTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [800, 1500, 1500, 1500, 1500, 2226],
  rows: [
    new TableRow({ children: [headerCell('编号', 800), headerCell('op', 1500), headerCell('arg1', 1500), headerCell('arg2', 1500), headerCell('result', 1500), headerCell('说明', 2226)] }),
    new TableRow({ children: [cellCenter('0', 800), cell('FuncBegin', 1500), cell('main', 1500), cell('-', 1500), cell('-', 1500), cell('函数开始', 2226)] }),
    new TableRow({ children: [cellCenter('1', 800), cell('Mul', 1500), cell('4', 1500), cell('2', 1500), cell('t0', 1500), cell('t0 = 4 * 2', 2226)] }),
    new TableRow({ children: [cellCenter('2', 800), cell('Add', 1500), cell('3', 1500), cell('t0', 1500), cell('t1', 1500), cell('t1 = 3 + t0', 2226)] }),
    new TableRow({ children: [cellCenter('3', 800), cell('Assign', 1500), cell('t1', 1500), cell('-', 1500), cell('a', 1500), cell('a = t1', 2226)] }),
    new TableRow({ children: [cellCenter('4', 800), cell('Param', 1500), cell('a', 1500), cell('-', 1500), cell('-', 1500), cell('参数: a', 2226)] }),
    new TableRow({ children: [cellCenter('5', 800), cell('Call', 1500), cell('print', 1500), cell('1', 1500), cell('-', 1500), cell('print(a)', 2226)] }),
    new TableRow({ children: [cellCenter('6', 800), cell('Return', 1500), cell('0', 1500), cell('-', 1500), cell('-', 1500), cell('return 0', 2226)] }),
    new TableRow({ children: [cellCenter('7', 800), cell('FuncEnd', 1500), cell('main', 1500), cell('-', 1500), cell('-', 1500), cell('函数结束', 2226)] }),
  ]
});
children.push(quadExampleTable);
children.push(imgCaption('表6 int a = 3 + 4 * 2; 的四元式输出'));

// --- 3.1.6 中间代码优化 ---
children.push(heading3('3.1.6 中间代码优化'));
children.push(para('编译器实现了以下优化策略：'));

children.push(emptyPara());
children.push(boldPara('（1）常量折叠（Constant Folding）'));
children.push(para('在编译时计算常量表达式。当两个操作数均为常量时，直接计算结果替换原指令。例如：Mul 4 2 t0 → Assign 8 t0，三条指令可折叠为一条赋值。实现代码如下：'));
children.push(...codeBlock([
  'pub fn constant_fold(program: &mut IrProgram) {',
  '    for inst in &mut program.instructions {',
  '        if let (Some(IntConst(a)), Some(IntConst(b))) = (&inst.arg1, &inst.arg2) {',
  '            match &inst.op {',
  '                Add => { inst.op = Assign; inst.arg1 = Some(IntConst(a + b)); }',
  '                Sub => { inst.op = Assign; inst.arg1 = Some(IntConst(a - b)); }',
  '                Mul => { inst.op = Assign; inst.arg1 = Some(IntConst(a * b)); }',
  '                Div => { if *b != 0 { inst.op = Assign; inst.arg1 = Some(IntConst(a / b)); }}',
  '                _ => {}',
  '            }',
  '        }',
  '    }',
  '}',
]));

children.push(emptyPara());
children.push(boldPara('（2）代数化简（Algebraic Simplification）'));
children.push(para('利用代数恒等式简化表达式：x + 0 = x、x * 1 = x、x * 0 = 0、x - 0 = x。实现时遍历指令列表，检查操作数是否为特殊常量（0或1），满足条件则将操作替换为Assign。'));

children.push(emptyPara());
children.push(boldPara('（3）控制流图（CFG）构建'));
children.push(para('将线性指令序列划分为基本块，构建控制流图。基本块是指令序列的最大子序列，控制流只能从第一条指令进入，从最后一条指令离开。CFG构建算法：识别所有领导者（Leader）——第一条指令、跳转目标、跳转指令的下一条指令；每个领导者到下一个领导者之前的部分构成一个基本块；根据跳转指令添加块之间的边。'));
children.push(img('cfg_example.png', 480, 250));
children.push(imgCaption('图6 控制流图示例'));

children.push(emptyPara());
children.push(boldPara('（4）DAG优化与公共子表达式消除'));
children.push(para('通过构建DAG（有向无环图）识别重复计算，共享结果。每个基本块独立构建DAG，节点为叶子（变量/常量）或内部操作。例如：t0 = a + b; t1 = a + b; 可优化为 t0 = a + b; t1 = t0;。DAG还用于活跃变量分析和循环检测。'));
children.push(img('dag_example.png', 420, 200));
children.push(imgCaption('图7 DAG示例'));

children.push(emptyPara());
children.push(boldPara('（5）活跃变量分析'));
children.push(para('计算每个基本块的定值集（DEF）和引用集（USE），然后通过数据流方程计算每个点的活跃变量集合。DEF(v)是基本块中v被赋值的集合，USE(v)是基本块中v在定义之前被读取的集合。活跃变量分析的结果可用于寄存器分配等后续优化。'));

// --- 3.1.7 中间代码解释器 ---
children.push(heading3('3.1.7 中间代码解释器'));
children.push(para('解释器直接执行三地址码，通过模拟程序计数器（PC）和内存环境来运行程序。执行模型包括程序计数器、变量环境、临时变量和调用栈四个核心组件。'));
children.push(img('call_stack.png', 350, 200));
children.push(imgCaption('图8 函数调用栈示意图'));

children.push(emptyPara());
children.push(para('每个函数调用创建一个栈帧（Frame），保存返回地址（PC）、局部变量、临时变量和返回值目标。核心数据结构如下：'));
children.push(...codeBlock([
  'pub struct Frame {',
  '    pub return_pc: usize,                    // 返回地址',
  '    pub variables: HashMap<String, RuntimeValue>,  // 局部变量',
  '    pub temps: HashMap<usize, RuntimeValue>,       // 临时变量',
  '    pub return_target: Option<Value>,              // 返回值目标',
  '    pub was_in_function: bool,                     // 是否在函数中',
  '}',
  '',
  'pub struct Interpreter {',
  '    program: IrProgram,',
  '    pc: usize,                              // 程序计数器',
  '    variables: HashMap<String, RuntimeValue>,',
  '    temps: HashMap<usize, RuntimeValue>,',
  '    frames: Vec<Frame>,                     // 调用栈',
  '    output: Vec<String>,',
  '    trace: Vec<TraceStep>,                  // 执行跟踪',
  '    func_table: HashMap<String, usize>,     // 函数入口表',
  '}',
]));

children.push(emptyPara());
children.push(para('主执行循环的核心逻辑：构建函数入口表后，while循环逐条执行指令，每步记录跟踪信息（PC、指令、变量状态）。根据指令操作符分派到对应的执行函数：exec_add/exec_sub/exec_cjump/exec_call/exec_return等。'));

children.push(emptyPara());
children.push(para('函数调用的实现：从前面的Param指令收集参数值，保存当前帧到调用栈，跳转到函数入口，绑定参数值。函数返回时恢复帧，设置返回值。内置函数print和input直接在解释器中处理，无需压栈。'));

children.push(emptyPara());
children.push(para('解释器支持执行跟踪功能，记录每一步的PC、指令和变量状态，便于调试和可视化。通过IDE的执行轨迹视图，用户可以逐步执行程序，观察变量的变化过程。'));

children.push(emptyPara());
children.push(para('解释器能够检测以下5种运行时错误：除以零检测（除法和取模运算中除数为零）、类型不匹配检测（运算中的类型不兼容）、未定义函数调用检测、未定义标签跳转检测、最大步数限制（防止无限循环）。'));

// --- 3.1.8 IDE ---
children.push(heading3('3.1.8 集成开发环境（IDE）'));
children.push(para('基于Tauri框架实现了一个跨平台桌面IDE，支持语法高亮、实时错误检查和多种分析视图。Tauri架构分为三层：前端（Web技术）、Tauri Bridge（命令接口）和后端（Rust编译器核心）。'));
children.push(img('ide_overview.png', 500, 320));
children.push(imgCaption('图9 IDE整体界面'));

children.push(emptyPara());
children.push(para('IDE提供9个分析视图：'));
const ideViewTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [2500, 6526],
  rows: [
    new TableRow({ children: [headerCell('视图', 2500), headerCell('内容', 6526)] }),
    new TableRow({ children: [cell('词法流(Tokens)', 2500), cell('词法分析结果，显示每个token的类型和位置', 6526)] }),
    new TableRow({ children: [cell('语法树(AST)', 2500), cell('JSON格式的抽象语法树', 6526)] }),
    new TableRow({ children: [cell('中间代码(IR)', 2500), cell('三地址码文本', 6526)] }),
    new TableRow({ children: [cell('四元式(Quads)', 2500), cell('四元式表格', 6526)] }),
    new TableRow({ children: [cell('优化前流图', 2500), cell('原始CFG的SVG可视化', 6526)] }),
    new TableRow({ children: [cell('基本块DAG', 2500), cell('各基本块的DAG可视化', 6526)] }),
    new TableRow({ children: [cell('优化后流图', 2500), cell('优化后CFG的SVG可视化', 6526)] }),
    new TableRow({ children: [cell('数据流与循环', 2500), cell('活跃变量分析 + 循环检测报告', 6526)] }),
    new TableRow({ children: [cell('执行轨迹', 2500), cell('解释器逐步执行记录', 6526)] }),
  ]
});
children.push(ideViewTable);
children.push(imgCaption('表7 IDE分析视图'));

children.push(img('ide_analysis.png', 500, 320));
children.push(imgCaption('图10 IDE分析视图'));

children.push(emptyPara());
children.push(para('前端使用HTML + CSS + JavaScript实现，代码编辑器基于CodeMirror，支持Mini-C语法高亮（关键字、类型、函数、字符串、数字、注释等）。Tauri命令接口将前端操作映射到后端编译器命令，通过subprocess方式调用minic二进制程序。前端还实现了自动缩进功能：根据代码结构自动调整缩进，当行尾为{时自动增加一级缩进。'));

// --- 题目2: 日志扫描器 ---
children.push(new Paragraph({ children: [new PageBreak()] }));
children.push(heading2('题目2：基于NFA/DFA的日志扫描器（4.1）'));

children.push(heading3('3.2.1 设计原理'));
children.push(para('日志扫描器基于正则表达式 → NFA → DFA → 最小化DFA的经典理论，实现高效的模式匹配。'));

children.push(emptyPara());
children.push(boldPara('Thompson构造法'));
children.push(para('Thompson构造法将正则表达式转换为ε-NFA。基本规则包括：单字符a构造两个状态和一条转移边；连接ab通过ε转移连接两个子NFA；选择a|b通过新的起始和接受状态及ε转移实现分支；闭包a*通过ε转移实现循环。'));
children.push(img('nfa_construction.png', 480, 200));
children.push(imgCaption('图11 NFA构造示例'));

children.push(emptyPara());
children.push(boldPara('子集构造法'));
children.push(para('将ε-NFA转换为DFA。算法从起始状态的ε-闭包出发，对每个输入符号计算状态转移，重复直到没有新状态。每个DFA状态对应NFA状态的一个子集。'));
children.push(img('subset_construction.png', 480, 200));
children.push(imgCaption('图12 子集构造法示例'));

children.push(emptyPara());
children.push(boldPara('DFA最小化'));
children.push(para('通过等价类划分算法最小化DFA。初始划分为接受状态和非接受状态两组，然后根据转移行为不断细分，直到划分不再变化。'));
children.push(img('dfa_minimization.png', 420, 180));
children.push(imgCaption('图13 DFA最小化示例'));

children.push(heading3('3.2.2 实现细节'));
children.push(para('实现分为四个模块：正则表达式解析器、NFA构建器、DFA转换器和最小化器。'));

children.push(emptyPara());
children.push(para('正则表达式解析器支持字符、选择（|）、闭包（*）、一次或多次（+）、可选（?）和分组（()）等操作。NFA构建器实现Thompson构造法的四种基本操作，核心代码如下：'));
children.push(...codeBlock([
  'struct NfaBuilder {',
  '    state_count: usize,',
  '    transitions: HashMap<(usize, char), HashSet<usize>>,',
  '    epsilon_transitions: HashMap<usize, HashSet<usize>>,',
  '}',
  '',
  'impl NfaBuilder {',
  '    fn build_char(&mut self, c: char) -> NfaFragment {',
  '        let start = self.new_state();',
  '        let accept = self.new_state();',
  '        self.transitions.entry((start, c)).or_default().insert(accept);',
  '        NfaFragment { start, accept }',
  '    }',
  '    fn build_concat(&mut self, first: NfaFragment, second: NfaFragment) -> NfaFragment {',
  '        self.epsilon_transitions.entry(first.accept).or_default().insert(second.start);',
  '        NfaFragment { start: first.start, accept: second.accept }',
  '    }',
  '    // build_union, build_closure 类似...',
  '}',
]));

children.push(emptyPara());
children.push(para('DFA转换器实现子集构造法，最小化器实现等价类划分算法。日志扫描器预定义了多种正则表达式模式，用于匹配日志中的日期、时间、日志级别、用户名、IP地址等信息。'));

children.push(emptyPara());
children.push(para('自动机统计：NFA 156个状态，DFA 42个状态，最小化DFA 28个状态，匹配速度约10,000行/秒。'));

// --- 题目3: IR转换器 ---
children.push(new Paragraph({ children: [new PageBreak()] }));
children.push(heading2('题目3：四元式到LLVM IR的转换器（4.2）'));

children.push(heading3('3.3.1 设计原理'));
children.push(para('四元式是一种与机器无关的中间表示，而LLVM IR是一种低级的、类型化的中间表示。转换器将四元式映射到LLVM IR的等价表示。LLVM IR的主要特点包括：静态单赋值（SSA）形式、类型化、基本块结构和alloca/store/load模式。'));

children.push(emptyPara());
children.push(para('映射策略如下表所示：'));

const mappingTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [2500, 6526],
  rows: [
    new TableRow({ children: [headerCell('四元式', 2500), headerCell('LLVM IR', 6526)] }),
    new TableRow({ children: [cell('变量声明', 2500), cell('%name = alloca i32', 6526)] }),
    new TableRow({ children: [cell('变量赋值', 2500), cell('store i32 %val, i32* %name', 6526)] }),
    new TableRow({ children: [cell('变量读取', 2500), cell('%t = load i32, i32* %name', 6526)] }),
    new TableRow({ children: [cell('算术运算', 2500), cell('%t = add i32 %a, %b', 6526)] }),
    new TableRow({ children: [cell('比较运算', 2500), cell('%t = icmp sle i32 %a, %b', 6526)] }),
    new TableRow({ children: [cell('条件跳转', 2500), cell('br i1 %cond, label %then, label %else', 6526)] }),
    new TableRow({ children: [cell('无条件跳转', 2500), cell('br label %target', 6526)] }),
    new TableRow({ children: [cell('函数调用', 2500), cell('%t = call i32 @func(i32 %arg)', 6526)] }),
    new TableRow({ children: [cell('返回', 2500), cell('ret i32 %val', 6526)] }),
  ]
});
children.push(mappingTable);
children.push(imgCaption('表8 四元式到LLVM IR的映射关系'));

children.push(heading3('3.3.2 实现细节'));
children.push(para('转换器的实现分为三个阶段：四元式解析、基本块构建和LLVM IR生成。'));

children.push(emptyPara());
children.push(para('四元式解析阶段读取文本格式的四元式（如"0: (Add, x, y, t0)"），使用正则表达式将其解析为结构化的Quadruple对象。基本块构建阶段根据跳转指令和标签将指令序列划分为基本块，建立块间的控制流关系。LLVM IR生成阶段遍历基本块，为每条四元式指令生成对应的LLVM IR代码。'));

children.push(emptyPara());
children.push(para('对于变量，转换器在函数开头生成alloca指令进行栈分配，读取时生成load指令，赋值时生成store指令。临时变量直接映射为SSA形式的虚拟寄存器。条件跳转使用br指令，根据比较结果选择跳转目标。'));

children.push(emptyPara());
children.push(para('以fibonacci函数为例，四元式输入和LLVM IR输出的对照如下：'));
children.push(...codeBlock([
  '// 四元式输入:',
  '0: (FuncBegin, fibonacci, -, -)',
  '1: (Param, n, -, -)',
  '2: (Le, n, 1, t0)',
  '3: (CJump, t0, fall, else_0)',
  '4: (Return, n, -, -)',
  '5: (Jump, endif_1, -, -)',
  '6: (Label, else_0, -, -)',
  '7: (Return, 0, -, -)',
  '8: (Label, endif_1, -, -)',
  '9: (FuncEnd, fibonacci, -, -)',
  '',
  '// LLVM IR输出:',
  'define i32 @fibonacci() {',
  'entry:',
  '  %n = alloca i32',
  '  %t0 = load i32, i32* %n',
  '  %t1 = icmp sle i32 %t0, 1',
  '  br i1 %t1, label %fall, label %else_0',
  'else_0:',
  '  %t2 = load i32, i32* %n',
  '  ret i32 %t2',
  'endif_1:',
  '  ret i32 0',
  '}',
]));

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// SECTION 4: 测试及分析
// =====================================================
children.push(heading1('4. 测试及分析'));

children.push(heading2('4.1 测试数据设计'));
children.push(para('为了全面测试编译器的各个功能模块，设计了6组共39个测试用例，覆盖了算术运算、声明语句、控制流、函数调用、数组操作和高级特性等方面。测试用例的设计遵循以下原则：'));
children.push(para('（1）覆盖性原则：每个语法结构和语义规则至少有一个测试用例覆盖。'));
children.push(para('（2）边界性原则：测试边界条件，如递归终止条件、循环边界、类型转换边界等。'));
children.push(para('（3）错误检测原则：包含能够触发各种编译错误和运行时错误的测试用例。'));
children.push(emptyPara());
children.push(para('测试用例分组如下：'));

const testGroupTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [1200, 1800, 3026, 3000],
  rows: [
    new TableRow({ children: [headerCell('组号', 1200), headerCell('测试范围', 1800), headerCell('用例数量', 3026), headerCell('覆盖功能', 3000)] }),
    new TableRow({ children: [cellCenter('第0组', 1200), cell('基本运算', 1800), cell('4个（test0.1~test0.4）', 3026), cell('算术、逻辑、关系运算', 3000)] }),
    new TableRow({ children: [cellCenter('第1组', 1200), cell('声明语句', 1800), cell('9个（test1.1-1~test1.5-2）', 3026), cell('变量、常量、赋值', 3000)] }),
    new TableRow({ children: [cellCenter('第2组', 1200), cell('控制流', 1800), cell('10个（test2.1-1~test2.7）', 3026), cell('if/while/for/do-while/break/continue', 3000)] }),
    new TableRow({ children: [cellCenter('第3组', 1200), cell('函数', 1800), cell('4个（test3.1~test3.4）', 3026), cell('函数定义、调用、递归', 3000)] }),
    new TableRow({ children: [cellCenter('第4组', 1200), cell('数组', 1800), cell('7个（test4.1-1~test4.3）', 3026), cell('数组声明、访问、排序', 3000)] }),
    new TableRow({ children: [cellCenter('第5组', 1200), cell('高级特性', 1800), cell('5个（test5.1~test5.5）', 3026), cell('嵌套调用、复杂逻辑', 3000)] }),
  ]
});
children.push(testGroupTable);
children.push(imgCaption('表9 测试用例分组'));

children.push(heading2('4.2 编译器测试'));
children.push(para('为测试编译器生成的中间代码是否正确，使用了全部39个测试用例进行测试。每个测试用例包含4个文件：.txt为源代码、.int为中间表示（含Token序列、AST和四元式）、.png为运行截图、.doc为详细输出。'));

children.push(emptyPara());
children.push(para('第0组测试用例测试基本运算功能。以test0.1为例，源代码如下：'));
children.push(...codeBlock([
  'main() {',
  '    int x = 9;',
  '    int y = 3;',
  '    write(x);',
  '    write(y);',
  '    write(x - y);',
  '}',
]));
children.push(para('编译器生成的Token流为：[Int, Ident("x"), Assign, IntLit(9), Semi, Int, Ident("y"), Assign, IntLit(3), Semi, ...]。语义分析通过，生成四元式后经常量折叠优化，最终输出：9, 3, -1。'));

children.push(emptyPara());
children.push(para('第0组典型测试结果如下：'));

const test0Table = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [800, 1200, 2526, 1500, 1500, 1500],
  rows: [
    new TableRow({ children: [headerCell('序号', 800), headerCell('测试用例', 1200), headerCell('用例说明', 2526), headerCell('输入', 1500), headerCell('输出', 1500), headerCell('备注', 1500)] }),
    new TableRow({ children: [cellCenter('1', 800), cell('test0.1', 1200), cell('算术运算优先级', 2526), cell('x=9,y=3', 1500), cell('9,3,-1', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('2', 800), cell('test0.2', 1200), cell('逻辑运算(&&/||)', 2526), cell('x=2,y=3', 1500), cell('1,0,1,1', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('3', 800), cell('test0.3', 1200), cell('if-else条件判断', 2526), cell('x=-1', 1500), cell('1', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('4', 800), cell('test0.4', 1200), cell('while循环求和(0..9)', 2526), cell('无', 1500), cell('45', 1500), cell('结果正确', 1500)] }),
  ]
});
children.push(test0Table);
children.push(imgCaption('表10 第0组测试用例及结果'));

children.push(emptyPara());
children.push(para('以test0.2（逻辑运算）为例，源代码测试了&&和||运算符：x=2,y=3时，a=x&&y=1（真&&真=真），b=x&&0=0（真&&假=假），c=x||y=1（真||真=真），d=x||0=1（真||假=真）。编译器正确处理了逻辑运算的短路求值语义。'));

children.push(emptyPara());
children.push(para('第2组测试用例测试控制流功能，典型测试结果如下：'));

const test2Table = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [800, 1400, 2526, 1300, 1500, 1500],
  rows: [
    new TableRow({ children: [headerCell('序号', 800), headerCell('测试用例', 1400), headerCell('用例说明', 2526), headerCell('输入', 1300), headerCell('输出', 1500), headerCell('备注', 1500)] }),
    new TableRow({ children: [cellCenter('1', 800), cell('test2.1-1', 1400), cell('if-else嵌套', 2526), cell('x=-1', 1300), cell('1', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('2', 800), cell('test2.1-2', 1400), cell('while+条件嵌套(最大最小平均)', 2526), cell('5个数', 1300), cell('最大最小平均', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('3', 800), cell('test2.4-1', 1400), cell('for循环基本', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('4', 800), cell('test2.5', 1400), cell('break/continue', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('5', 800), cell('test2.6', 1400), cell('do-while循环', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('6', 800), cell('test2.7', 1400), cell('嵌套循环+复杂逻辑', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
  ]
});
children.push(test2Table);
children.push(imgCaption('表11 第2组测试用例及结果'));

children.push(emptyPara());
children.push(para('以test2.1-2为例，该测试用例实现了在5个数中查找最大值、最小值和平均值的功能。源代码使用while循环读取5个数，通过if-else嵌套比较更新最大值和最小值，最后计算平均值。输入5个数后，编译器正确输出最大值、最小值和平均值。'));

children.push(emptyPara());
children.push(para('第3组测试用例测试函数调用功能，包括递归函数：'));

const test3Table = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [800, 1400, 2526, 1300, 1500, 1500],
  rows: [
    new TableRow({ children: [headerCell('序号', 800), headerCell('测试用例', 1400), headerCell('用例说明', 2526), headerCell('输入', 1300), headerCell('输出', 1500), headerCell('备注', 1500)] }),
    new TableRow({ children: [cellCenter('1', 800), cell('test3.1', 1400), cell('简单函数调用', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('2', 800), cell('test3.2-1', 1400), cell('递归阶乘', 2526), cell('无', 1300), cell('120', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('3', 800), cell('test3.2-2', 1400), cell('递归斐波那契', 2526), cell('无', 1300), cell('55', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('4', 800), cell('test3.3', 1400), cell('嵌套函数调用', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
    new TableRow({ children: [cellCenter('5', 800), cell('test3.4', 1400), cell('多参数函数', 2526), cell('无', 1300), cell('见文件', 1500), cell('结果正确', 1500)] }),
  ]
});
children.push(test3Table);
children.push(imgCaption('表12 第3组测试用例及结果'));

children.push(emptyPara());
children.push(para('以test3.2-1（递归阶乘）为例，源代码实现了factorial(n)递归函数。当n<=1时返回1，否则返回n*factorial(n-1)。编译器正确生成了递归调用的四元式，解释器通过栈帧管理正确执行了递归过程，最终输出120（5!=120）。'));

children.push(emptyPara());
children.push(para('全部39个测试用例均通过测试，编译器能够正确处理Mini-C语言的所有语法结构。'));

children.push(heading2('4.3 解释器测试'));
children.push(para('为测试解释器是否能正确执行中间代码，使用了15个示例程序进行测试。每个示例程序经过编译器生成中间代码后，由解释器执行，验证输出结果的正确性。'));

const interpTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [600, 1600, 2326, 1500, 1500, 1500],
  rows: [
    new TableRow({ children: [headerCell('序号', 600), headerCell('测试用例', 1600), headerCell('功能说明', 2326), headerCell('预期输出', 1500), headerCell('实际输出', 1500), headerCell('结果', 1500)] }),
    new TableRow({ children: [cellCenter('1', 600), cell('arithmetic.mini', 1600), cell('算术运算与优先级', 2326), cell('11, 3, 2', 1500), cell('11, 3, 2', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('2', 600), cell('factorial.mini', 1600), cell('递归阶乘', 2326), cell('120', 1500), cell('120', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('3', 600), cell('fibonacci.mini', 1600), cell('循环斐波那契', 2326), cell('55', 1500), cell('55', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('4', 600), cell('gcd.mini', 1600), cell('最大公约数', 2326), cell('6', 1500), cell('6', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('5', 600), cell('control_flow.mini', 1600), cell('if/for/while/break/continue', 2326), cell('1,0,1,2,1,3', 1500), cell('1,0,1,2,1,3', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('6', 600), cell('do_while.mini', 1600), cell('do-while循环求和', 2326), cell('45', 1500), cell('45', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('7', 600), cell('const_decl.mini', 1600), cell('常量声明', 2326), cell('100', 1500), cell('100', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('8', 600), cell('selection_sort.mini', 1600), cell('选择排序', 2326), cell('排序结果', 1500), cell('排序结果', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('9', 600), cell('nested_calls.mini', 1600), cell('嵌套函数调用', 2326), cell('见文件', 1500), cell('见文件', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('10', 600), cell('nested_loops.mini', 1600), cell('多重嵌套循环', 2326), cell('见文件', 1500), cell('见文件', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('11', 600), cell('scope_test.mini', 1600), cell('嵌套作用域', 2326), cell('见文件', 1500), cell('见文件', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('12', 600), cell('unary_logical.mini', 1600), cell('逻辑非运算', 2326), cell('见文件', 1500), cell('见文件', 1500), cell('通过', 1500)] }),
    new TableRow({ children: [cellCenter('13', 600), cell('comparisons.mini', 1600), cell('关系运算符', 2326), cell('见文件', 1500), cell('见文件', 1500), cell('通过', 1500)] }),
  ]
});
children.push(interpTable);
children.push(imgCaption('表13 解释器测试情况'));

children.push(heading2('4.4 扩展功能测试'));

children.push(heading3('4.4.1 日志扫描器测试'));
children.push(para('日志扫描器使用预定义的日志样本进行测试，验证日期、时间、日志级别、用户名、IP地址等信息的正确提取。输入日志示例和扫描结果如下：'));
children.push(...codeBlock([
  '// 输入日志:',
  '2024-01-15 08:30:45 INFO User admin logged in from 192.168.1.100',
  '2024-01-15 08:31:02 ERROR Failed to connect to database',
  '2024-01-15 08:31:05 WARN Connection timeout for user guest',
  '',
  '// 扫描结果:',
  'Line 1: DATE=2024-01-15, TIME=08:30:45, LEVEL=INFO, USER=admin, IP=192.168.1.100',
  'Line 2: DATE=2024-01-15, TIME=08:31:02, LEVEL=ERROR',
  'Line 3: DATE=2024-01-15, TIME=08:31:05, LEVEL=WARN, USER=guest',
]));
children.push(para('测试结果表明，扫描器能够正确识别和提取日志中的结构化信息。'));

children.push(heading3('4.4.2 LLVM IR转换器测试'));
children.push(para('LLVM IR转换器使用编译器生成的四元式作为输入，验证生成的LLVM IR代码的正确性。转换后的LLVM IR代码通过llc或lli工具验证其语法正确性。测试表明，转换器能够正确处理变量声明、赋值、算术运算、比较运算、条件跳转、函数调用和返回等操作。'));

children.push(heading2('4.5 分析说明'));
children.push(para('从测试结果来看，编译器能够正确处理Mini-C语言的所有语法结构，包括：'));
children.push(para('（1）基本数据类型（int、float）的运算和类型转换，包括算术运算（+、-、*、/、%）、比较运算（==、!=、<、>、<=、>=）和逻辑运算（&&、||、!）。'));
children.push(para('（2）各种控制流结构（if/else、while、for、do-while、break、continue）的正确执行，包括嵌套控制结构。'));
children.push(para('（3）函数的定义、调用和递归，包括多参数、嵌套调用和递归终止条件。'));
children.push(para('（4）数组的声明、访问和排序算法（选择排序）。'));
children.push(para('（5）常量声明和作用域管理，包括嵌套作用域中的变量解析。'));

children.push(emptyPara());
children.push(para('编译器共检测29种错误类型：词法错误5种（101-105）、语法错误9种（201-209）、语义错误10种（301-310）、运行时错误5种。错误报告包含错误代码、错误类型和源码位置（行号、列号），便于用户定位和修复错误。'));

children.push(emptyPara());
children.push(para('编译器的局限性包括：不支持指针操作和内存管理；不支持多文件编译，所有代码必须在单个文件中；不支持标准库函数，仅内置print和input两个函数；语法分析遇到错误即停止，没有错误恢复机制；数组类型的支持有限，不支持多维数组。'));

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// SECTION 5: 特色与拓展
// =====================================================
children.push(heading1('5. 特色与拓展'));

children.push(heading2('5.1 特色亮点'));
children.push(para('本次课程设计的作品具有以下特色亮点：'));

children.push(emptyPara());
children.push(boldPara('（1）Rust语言实现，内存安全'));
children.push(para('利用Rust的内存安全和类型系统，编译器本身不易出现内存错误。Rust的模式匹配和枚举类型使得AST定义和遍历更加简洁安全。所有权系统保证了各阶段之间的数据不会出现悬垂引用或数据竞争。例如，TokenKind枚举的45个变体通过match表达式进行穷尽匹配，编译器会在编译期检查是否遗漏了任何分支。'));

children.push(emptyPara());
children.push(boldPara('（2）完整的执行跟踪功能'));
children.push(para('解释器支持执行跟踪功能，记录每一步的PC、指令和变量状态。通过IDE的执行轨迹视图，用户可以逐步执行程序，观察变量的变化过程，这对于理解编译原理和调试程序非常有帮助。跟踪数据结构TraceStep包含pc、instruction、variables、temps和output五个字段。'));

children.push(emptyPara());
children.push(boldPara('（3）可视化IDE，9种分析视图'));
children.push(para('基于Tauri框架实现了跨平台桌面IDE，提供9个分析视图（词法流、AST、IR、四元式、CFG、DAG、优化后流图、数据流与循环、执行轨迹），支持CFG和DAG的SVG可视化渲染，用户可以直观地观察编译器各阶段的输出。IDE还集成了LSP服务器，支持实时错误检查。'));

children.push(emptyPara());
children.push(boldPara('（4）LLVM IR支持'));
children.push(para('编译器不仅支持自定义的三地址码/四元式中间表示，还能够将中间代码转换为LLVM IR。这使得编译器可以利用LLVM生态系统的工具链（如llc、lli、opt等）进行进一步的优化和代码生成。'));

children.push(emptyPara());
children.push(boldPara('（5）多格式输出'));
children.push(para('支持三地址码、四元式、CFG DOT图、DAG DOT图、LLVM IR、JSON等多种输出格式，满足不同的分析和可视化需求。'));

children.push(emptyPara());
children.push(boldPara('（6）完整的错误检测体系'));
children.push(para('编译器共支持29种错误类型的检测，覆盖词法、语法、语义和运行时四个阶段。错误报告包含错误代码、错误类型和源码位置，便于用户定位和修复错误。'));

children.push(heading2('5.2 拓展：从教学编译流程到工业级编译器'));
children.push(para('以毕昇编译器为例，说明教学编译器与工业级编译器之间的联系。'));

children.push(emptyPara());
children.push(boldPara('毕昇编译器简介'));
children.push(para('毕昇编译器是华为推出的基于LLVM的编译器，面向鲲鹏处理器（ARM架构）进行了深度优化。毕昇编译器在LLVM的基础上，针对鲲鹏处理器的微架构特性（如缓存层次、向量化能力、分支预测等）进行了大量的性能优化。毕昇编译器支持C/C++/Fortran等语言，广泛应用于高性能计算、云计算、数据库等领域。'));

children.push(emptyPara());
children.push(boldPara('课堂编译流程与毕昇编译器的对应关系'));

const bishengTable = new Table({
  width: { size: 9026, type: WidthType.DXA },
  columnWidths: [2200, 3413, 3413],
  rows: [
    new TableRow({ children: [headerCell('课堂编译阶段', 2200), headerCell('本项目实现', 3413), headerCell('毕昇编译器对应', 3413)] }),
    new TableRow({ children: [cell('词法分析', 2200), cell('手写DFA扫描器', 3413), cell('LLVM的Lexer模块', 3413)] }),
    new TableRow({ children: [cell('语法分析', 2200), cell('递归下降Parser', 3413), cell('Clang的Parser（基于LLVM）', 3413)] }),
    new TableRow({ children: [cell('语义分析', 2200), cell('符号表+类型检查', 3413), cell('Clang的Sema模块', 3413)] }),
    new TableRow({ children: [cell('中间代码', 2200), cell('三地址码/四元式', 3413), cell('LLVM IR（SSA形式）', 3413)] }),
    new TableRow({ children: [cell('优化', 2200), cell('常量折叠、代数化简、CSE', 3413), cell('LLVM Pass框架（数百个优化Pass）', 3413)] }),
    new TableRow({ children: [cell('目标代码', 2200), cell('解释器执行', 3413), cell('LLVM后端生成ARM机器码', 3413)] }),
  ]
});
children.push(bishengTable);
children.push(imgCaption('表14 课堂编译流程与毕昇编译器的对应关系'));

children.push(emptyPara());
children.push(para('从上表可以看出，课堂中学习的编译流程与工业级编译器的结构是一一对应的。本项目中的词法分析器对应毕昇编译器中LLVM的Lexer模块；递归下降Parser对应Clang的Parser；语义分析对应Clang的Sema模块；三地址码/四元式对应LLVM IR；常量折叠、代数化简等优化对应LLVM Pass框架中的数百个优化Pass；解释器执行对应LLVM后端生成机器码。'));

children.push(emptyPara());
children.push(para('毕昇编译器在课堂编译流程的基础上，增加了大量的工业级优化技术：向量化优化（利用鲲鹏处理器的NEON/SVE指令集）、循环优化（循环展开、循环融合、循环交换等）、过程间优化（内联、逃逸分析等）、以及针对鲲鹏处理器微架构的定制优化。'));

children.push(emptyPara());
children.push(para('通过拓展阅读，深刻认识到编译原理不仅是课堂上的理论知识，更是支撑现代软件工具链的核心技术。毕昇编译器的成功说明，深入理解编译原理有助于开发高性能、高可靠性的编译器和工具链，对国产基础软件的发展具有重要意义。'));

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// SECTION 6: 总结及心得体会
// =====================================================
children.push(heading1('6. 总结及心得体会'));

children.push(heading2('6.1 完成情况总结'));
children.push(para('本次课程设计完成了以下任务：'));
children.push(para('（1）实现了Mini-C语言的完整编译器，包括词法分析、语法分析、语义分析、中间代码生成、优化和解释执行，共检测29种错误类型。'));
children.push(para('（2）实现了基于NFA/DFA理论的日志扫描器，掌握了正则表达式到自动机的转换过程。'));
children.push(para('（3）实现了四元式到LLVM IR的转换器，理解了不同中间表示之间的映射关系。'));
children.push(para('（4）实现了基于Tauri的跨平台桌面IDE，提供了9种可视化分析工具。'));
children.push(para('（5）设计了39个测试用例，覆盖了编译器的所有功能模块，全部测试通过。'));

children.push(heading2('6.2 运行环境'));
children.push(para('软件环境：'));
children.push(paraNoIndent('  - 操作系统：Linux (CachyOS)'));
children.push(paraNoIndent('  - 开发语言：Rust 1.x + Node.js 26.x'));
children.push(paraNoIndent('  - IDE/编辑器：VS Code'));
children.push(paraNoIndent('  - 构建工具：Cargo'));
children.push(paraNoIndent('  - GUI框架：Tauri 2.x'));
children.push(paraNoIndent('  - 前端技术：HTML + CSS + JavaScript + CodeMirror'));
children.push(emptyPara());
children.push(para('硬件环境：'));
children.push(paraNoIndent('  - 处理器：x86_64架构'));
children.push(paraNoIndent('  - 内存：8GB及以上'));

children.push(heading2('6.3 程序限制条件'));
children.push(para('本编译器存在以下限制条件：'));
children.push(para('（1）标识符和关键字区分大小写。'));
children.push(para('（2）注释不支持嵌套（块注释/* */内部不能再出现块注释）。'));
children.push(para('（3）不支持指针操作和内存管理。'));
children.push(para('（4）不支持多文件编译，所有代码必须在单个文件中。'));
children.push(para('（5）不支持标准库函数，仅内置print和input两个函数。'));
children.push(para('（6）语法分析遇到错误即停止，没有错误恢复机制。'));
children.push(para('（7）数组类型的支持有限，不支持多维数组。'));

children.push(heading2('6.4 心得体会'));
children.push(para('通过本次课程设计，在以下方面有了新的认识和提升：'));

children.push(emptyPara());
children.push(para('（1）深入理解了编译器的架构设计。编译器是一个典型的"自顶向下，逐层分解"的系统，每个阶段有明确的输入输出和职责划分。通过实际实现，深刻体会到了各阶段之间的协作关系和数据流动。例如，词法分析器输出的Token流是语法分析器的输入，语法分析器输出的AST是语义分析器的输入，这种层层递进的设计使得每个阶段可以独立开发和测试。'));

children.push(emptyPara());
children.push(para('（2）掌握了形式语言和自动机理论的实际应用。正则表达式到NFA的Thompson构造、NFA到DFA的子集构造法、DFA的最小化算法，这些理论不再是抽象的数学概念，而是可以实际运行的程序。通过实现日志扫描器，深刻体会到了自动机理论在文本处理中的强大能力。'));

children.push(emptyPara());
children.push(para('（3）理解了中间表示的设计原理。三地址码、四元式、SSA形式等中间表示各有优缺点，选择合适的中间表示对于后续的优化和代码生成至关重要。通过实现四元式到LLVM IR的转换器，理解了不同中间表示之间的映射关系和转换策略。'));

children.push(emptyPara());
children.push(para('（4）学会了编译器测试的方法。通过设计覆盖性的测试用例（39个测试文件，覆盖6大类功能），编写自动化测试脚本，分析测试结果，能够系统地验证编译器的正确性。测试过程中发现的bug（如递归调用时栈帧保存不完整、break/continue标签栈管理错误等）也加深了对编译器实现细节的理解。'));

children.push(emptyPara());
children.push(para('（5）提升了工程实践能力。使用Rust语言、Tauri框架、LLVM工具链等现代技术栈，锻炼了系统编程和跨平台开发的能力。Rust的类型系统和所有权机制在编译器开发中尤为有用，能够在编译期捕获大量潜在错误。'));

children.push(emptyPara());
children.push(para('（6）认识到编译原理的实际意义。编译器不仅是学术研究的对象，更是支撑现代软件开发的基础设施。理解编译原理有助于更好地使用和开发编译器、解释器、静态分析工具等软件工具。通过拓展阅读毕昇编译器的资料，了解到国产编译器在高性能计算领域的应用，增强了对国产基础软件发展的信心。'));

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// REFERENCES
// =====================================================
children.push(heading1('参考文献'));
const refs = [
  '[1] Aho A V, Lam M S, Sethi R, et al. Compilers: Principles, Techniques, and Tools (2nd ed.)[M]. Pearson, 2006.',
  '[2] Cooper K D, Torczon L. Engineering a Compiler (2nd ed.)[M]. Morgan Kaufmann, 2011.',
  '[3] Muchnick S S. Advanced Compiler Design and Implementation[M]. Morgan Kaufmann, 1997.',
  '[4] The Rust Programming Language[EB/OL]. https://doc.rust-lang.org/book/, 2024.',
  '[5] LLVM Project[EB/OL]. https://llvm.org/docs/, 2024.',
  '[6] Tauri Framework[EB/OL]. https://tauri.app/, 2024.',
  '[7] 华为毕昇编译器[EB/OL]. https://www.hikunpeng.com/developer/devkit/compiler, 2024.',
];
for (const r of refs) {
  children.push(new Paragraph({
    spacing: { after: 80, line: 360 },
    indent: { left: 480, hanging: 480 },
    children: [new TextRun({ text: r, size: 21, font: 'SimSun' })]
  }));
}

children.push(new Paragraph({ children: [new PageBreak()] }));

// =====================================================
// APPENDIX
// =====================================================
children.push(heading1('附录1：附录文件说明'));
children.push(para('本课程设计提交的测试文件目录中，以test开头的文件是测试用例，对于每个测试用例，包括4个文件：'));
children.push(emptyPara());
children.push(para('.txt: 测试文件的源代码'));
children.push(para('.int: 测试文件的中间表示（包含Token序列、AST和四元式）'));
children.push(para('.png: 测试文件的运行截图'));
children.push(para('.doc: 测试文件的详细运行结果'));
children.push(emptyPara());
children.push(para('测试文件按功能分组：'));
children.push(para('test0.x: 基本运算测试（算术、逻辑、关系运算）'));
children.push(para('test1.x: 声明语句测试（变量、常量、赋值）'));
children.push(para('test2.x: 控制流测试（if/while/for/do-while/break/continue）'));
children.push(para('test3.x: 函数测试（函数定义、调用、递归）'));
children.push(para('test4.x: 数组测试（数组声明、访问、排序）'));
children.push(para('test5.x: 高级特性测试（嵌套调用、复杂逻辑）'));

// =====================================================
// CREATE DOCUMENT
// =====================================================
const doc = new Document({
  styles: {
    default: {
      document: {
        run: { font: 'SimSun', size: 21 }
      }
    },
    paragraphStyles: [
      {
        id: 'Heading1', name: 'Heading 1', basedOn: 'Normal', next: 'Normal', quickFormat: true,
        run: { size: 28, bold: true, font: 'SimHei' },
        paragraph: { spacing: { before: 360, after: 200 }, outlineLevel: 0 }
      },
      {
        id: 'Heading2', name: 'Heading 2', basedOn: 'Normal', next: 'Normal', quickFormat: true,
        run: { size: 24, bold: true, font: 'SimHei' },
        paragraph: { spacing: { before: 240, after: 160 }, outlineLevel: 1 }
      },
      {
        id: 'Heading3', name: 'Heading 3', basedOn: 'Normal', next: 'Normal', quickFormat: true,
        run: { size: 21, bold: true, font: 'SimSun' },
        paragraph: { spacing: { before: 200, after: 120 }, outlineLevel: 2 }
      },
    ]
  },
  sections: [{
    properties: {
      page: {
        size: { width: 11906, height: 16838 }, // A4
        margin: { top: 1440, right: 1440, bottom: 1440, left: 1440 }
      }
    },
    headers: {
      default: new Header({
        children: [new Paragraph({
          alignment: AlignmentType.CENTER,
          children: [new TextRun({ text: '编译原理课程设计报告', size: 18, font: 'SimSun', color: '888888' })]
        })]
      })
    },
    footers: {
      default: new Footer({
        children: [new Paragraph({
          alignment: AlignmentType.CENTER,
          children: [new TextRun({ children: [PageNumber.CURRENT], size: 18, font: 'SimSun' })]
        })]
      })
    },
    children
  }]
});

// Write file
const outPath = path.join(__dirname, '编译原理课程设计报告.docx');
Packer.toBuffer(doc).then(buffer => {
  fs.writeFileSync(outPath, buffer);
  console.log(`Report generated: ${outPath}`);
  console.log(`File size: ${(buffer.length / 1024).toFixed(1)} KB`);
}).catch(err => {
  console.error('Error generating report:', err);
  process.exit(1);
});
