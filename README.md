# Mini-C 编译器套件 (Mini-C Compiler Suite)

> **📝 编译原理课程设计 (Compiler Principles Course Project)**
> 
> 本项目为《编译原理》课程设计（大作业）的完整实现。项目不仅包含从零手写的 Mini-C 语言编译器核心（涵盖词法分析、语法分析、语义分析、中间代码生成与优化、解释执行以及 LLVM IR 转换），还附带了一个基于 Tauri 构建的跨平台可视化 IDE 桌面应用。

## 目录

- [项目架构](#项目架构)
- [支持的语言特性](#支持的语言特性)
- [编译器各阶段](#编译器各阶段)
- [语义错误检测](#语义错误检测)
- [中间代码生成](#中间代码生成)
- [中间代码解释器](#中间代码解释器)
- [优化与分析](#优化与分析)
- [IDE 使用指南](#ide-使用指南)
- [命令行使用](#命令行使用)
- [测试用例](#测试用例)
- [构建与运行](#构建与运行)

---

## 使用：cargo build --release && cargo tauri dev

## 项目架构

```
llvm-diy/
├── src/                        # 编译器核心（Rust 库）
│   ├── lib.rs                  # 库入口，导出所有模块
│   ├── ast.rs                  # 抽象语法树 (AST) 节点定义
│   ├── token.rs                # 词法单元 (Token) 定义
│   ├── error.rs                # 编译错误类型定义
│   ├── lexer/mod.rs            # 词法分析器 (Lexer)
│   ├── parser/mod.rs           # 语法分析器 (Parser) — 递归下降
│   ├── semantic/mod.rs         # 语义分析器 — 符号表 + 类型检查 + 错误检测
│   ├── interpreter/mod.rs      # 中间代码解释器 — 逐条执行三地址码
│   ├── ir/
│   │   ├── mod.rs              # IR 指令定义（三地址码 + 四元式）
│   │   ├── gen.rs              # IR 生成器 — AST → 三地址码
│   │   ├── optimize.rs         # 局部优化 + CFG 构建
│   │   └── dag.rs              # DAG 构建 + CSE + 活跃变量 + 循环检测
│   └── main.rs                 # CLI 主入口
├── src-tauri/                  # Tauri 桌面应用后端
│   └── src/commands.rs         # Tauri 命令接口
├── frontend/dist/              # IDE 前端
│   ├── index.html              # 主界面
│   ├── app.js                  # 应用逻辑
│   └── styles.css              # 样式
├── examples/                   # 测试用例集合
├── report/                     # 测试报告
└── 参考资料/                    # 实验参考资料
```

---

## 支持的语言特性

### 数据类型

| 类型   | 关键字    | 说明                 |
| ------ | --------- | -------------------- |
| 整型   | `int`   | 64 位有符号整数      |
| 浮点型 | `float` | 64 位双精度浮点数    |
| 字符型 | `char`  | 单字符，支持转义序列 |
| 字符串 | `"..."` | 字面量字符串         |
| 空类型 | `void`  | 用于无返回值函数     |

### 语句类别

| 语句类型      | 语法                               | 说明             |
| ------------- | ---------------------------------- | ---------------- |
| 变量声明      | `int x = 10;`                    | 支持可选初始化   |
| 常量声明      | `const int MAX = 100;`           | 常量不可修改     |
| 赋值语句      | `x = expr;`                      | 变量赋值         |
| 表达式语句    | `expr;`                          | 如函数调用       |
| if/else 语句  | `if (cond) {...} else {...}`     | 条件分支         |
| while 循环    | `while (cond) {...}`             | 前测试循环       |
| do-while 循环 | `do {...} while (cond);`         | 后测试循环       |
| for 循环      | `for (init; cond; update) {...}` | 计数循环         |
| break 语句    | `break;`                         | 跳出当前循环     |
| continue 语句 | `continue;`                      | 跳过本次迭代     |
| return 语句   | `return expr;`                   | 函数返回         |
| print 语句    | `print(expr);`                   | 内置输出         |
| 复合语句/块   | `{ stmts... }`                   | 作用域块         |
| 函数定义      | `int f(int a, ...) {...}`        | 支持递归和多参数 |
| 函数调用      | `f(arg1, arg2)`                  | 含嵌套调用       |

### 运算符（按优先级从低到高）

| 优先级 | 运算符                    | 说明             |
| ------ | ------------------------- | ---------------- |
| 1      | `\|\|`                    | 逻辑或           |
| 2      | `&&`                    | 逻辑与           |
| 3      | `==` `!=`             | 等值比较         |
| 4      | `<` `>` `<=` `>=` | 关系比较         |
| 5      | `+` `-`               | 加减法           |
| 6      | `*` `/` `%`         | 乘除模           |
| 7      | `-` `!`               | 一元取负、逻辑非 |

### 注释

- 单行注释：`// comment`
- 多行注释：`/* comment */`

---

## 编译器各阶段

### 1. 词法分析 (Lexer)

- **输入**：源代码字符串
- **输出**：Token 序列
- **能力**：识别关键字（15 个）、标识符、整数/浮点数/字符/字符串字面量、运算符（20+ 种）、界符
- **错误检测**：
  - 非法字符
  - 未闭合的字符串字面量
  - 未闭合的字符字面量
  - 未闭合的块注释

### 2. 语法分析 (Parser)

- **方法**：递归下降分析法（LL(1)）
- **输出**：抽象语法树 (AST)
- **错误检测**：
  - 缺少分号 (202)
  - 缺少左/右括号 (207/208)
  - 缺少左/右花括号 (204/205)
  - 缺少标识符 (201)
  - 预期表达式但遇到非法 token
  - do-while 缺少 while 关键字 (212)

### 3. 语义分析 (Semantic Analyzer)

- **方法**：基于符号表的多遍扫描
- **符号表**：支持嵌套作用域（作用域栈）
- 详见下方 [语义错误检测](#语义错误检测)

### 4. 中间代码生成 (IR Generator)

- **输出**：三地址码（TAC）+ 四元式表
- 详见下方 [中间代码生成](#中间代码生成)

### 5. 中间代码优化

- 常量折叠 (Constant Folding)
- 代数化简 (Algebraic Simplification)
- 公共子表达式消除 (CSE via DAG)
- 详见下方 [优化与分析](#优化与分析)

### 6. 中间代码解释执行

- 直接执行三地址码
- 详见下方 [中间代码解释器](#中间代码解释器)

---

## 语义错误检测

编译器可以检测以下语义错误（参照课程标准错误代码）：

| 错误代码 | 错误类型                | 说明                                              |
| -------- | ----------------------- | ------------------------------------------------- |
| 301      | 名字重复声明            | 变量/常量在当前作用域下重复定义                   |
| 302      | 名字未声明使用          | 变量/常量使用前未定义                             |
| 303      | 函数重复声明            | 函数名重复定义                                    |
| 304      | 函数未声明调用          | 调用未定义的函数                                  |
| 305      | 函数参数个数不匹配      | 调用参数个数与定义不一致                          |
| 306      | 函数参数类型不匹配      | 调用参数类型与定义不一致                          |
| 307      | 返回值不匹配            | void 函数包含 return 值 / 非 void 函数缺少 return |
| 308      | break/continue 使用有误 | break/continue 不在循环体内                       |
| 309      | 改变了常量的值          | 对 const 声明的常量进行赋值                       |
| 310      | 运算对象类型不匹配      | 二元运算的操作数类型不兼容                        |

---

## 中间代码生成

### 三地址码指令集

| 操作                    | 格式                         | 说明       |
| ----------------------- | ---------------------------- | ---------- |
| `ASSIGN`              | `result = arg1`            | 赋值       |
| `ADD/SUB/MUL/DIV/MOD` | `result = arg1 op arg2`    | 算术运算   |
| `NEG/NOT`             | `result = op arg1`         | 一元运算   |
| `EQ/NE/LT/GT/LE/GE`   | `result = arg1 op arg2`    | 比较运算   |
| `AND/OR`              | `result = arg1 op arg2`    | 逻辑运算   |
| `JUMP`                | `goto label`               | 无条件跳转 |
| `CJUMP`               | `if cond goto L1 else L2`  | 条件跳转   |
| `LABEL`               | `label:`                   | 标签       |
| `PARAM`               | `param arg1`               | 传参       |
| `CALL`                | `result = call func, argc` | 函数调用   |
| `RETURN`              | `return arg1`              | 返回       |
| `PRINT`               | `print arg1`               | 输出       |
| `FUNC_BEGIN/END`      | `func name`                | 函数边界   |

### 四元式格式

每条三地址码同时以四元式格式显示：

```
N: (operator, arg1, arg2, result)
```

例如：

```
0: (FUNC_BEGIN, main, _, _)
1: (ASSIGN, 10, _, x)
2: (ASSIGN, 3, _, b)
3: (ADD, x, b, t0)
```

---

## 中间代码解释器

解释器直接在三地址码级别执行程序，支持：

- **算术运算**：整数和浮点数的加减乘除模
- **比较运算**：所有关系运算符（==, !=, <, >, <=, >=）
- **逻辑运算**：AND, OR, NOT
- **一元运算**：取负
- **控制流**：条件跳转、无条件跳转
- **函数调用**：递归调用、多参数传递、返回值
- **执行追踪**：每步记录程序计数器、当前指令、变量状态、输出

### 运行时错误检测

- 除以零检测
- 模零检测
- 类型不匹配检测
- 未定义函数调用检测
- 未定义标签跳转检测
- 最大步数限制（防止无限循环）

### 执行追踪格式

每一步追踪包含：

```
STEP <n>: PC=<pc>
  Instruction: <三地址码指令>
  Variables: { name: value, ... }
  Output: <如果有输出>
```

---

## 优化与分析

### 局部优化

1. **常量折叠 (Constant Folding)**

   - 编译时计算常量表达式，如 `t0 = 3 + 4` → `t0 = 7`
2. **代数化简 (Algebraic Simplification)**

   - `x + 0 → x`，`x * 1 → x`，`x * 0 → 0`，`x - 0 → x`
3. **公共子表达式消除 (CSE via DAG)**

   - 通过 DAG 识别重复计算，共享结果

### 流图分析

1. **控制流图 (CFG)**

   - 优化前 CFG：展示原始基本块划分和控制流转移
   - 优化后 CFG：展示经过常量折叠和代数化简后的流图
2. **基本块 DAG**

   - 为每个基本块构建有向无环图
   - 可视化运算依赖关系和 CSE 机会
3. **活跃变量分析 (Liveness Analysis)**

   - 计算每个基本块的定值集 (DEF) 和引用集 (USE)
4. **循环检测 (Natural Loop Detection)**

   - 基于支配关系和回边识别自然循环

---

## IDE 使用指南

### 启动

```bash
cd src-tauri
cargo tauri dev
```

### 界面布局

- **左侧面板**：代码编辑区，支持语法高亮
- **右侧面板**：分析结果，包含多个选项卡
- **底部面板**：输出和问题诊断

### 分析选项卡

| 选项卡         | 内容                        |
| -------------- | --------------------------- |
| 词法流(Tokens) | 词法分析结果                |
| 语法树(AST)    | JSON 格式抽象语法树         |
| 中间代码(IR)   | 三地址码文本                |
| 四元式(Quads)  | 四元式表格                  |
| 优化前流图     | 原始 CFG 的 SVG 可视化      |
| 基本块DAG      | 各基本块的 DAG 可视化       |
| 优化后流图     | 优化后 CFG 的 SVG 可视化    |
| 数据流与循环   | 活跃变量分析 + 循环检测报告 |
| 执行轨迹       | 解释器逐步执行记录          |

### 操作流程

1. 在编辑区输入 Mini-C 源代码，或从右上角下拉菜单加载示例
2. 点击 **运行** 按钮执行程序，查看输出
3. 点击 **检查** 按钮进行编译检查
4. 点击 **一键分析** 按钮生成所有分析结果
5. 在右侧选项卡之间切换查看不同分析视图
6. 流图支持缩放（+/-/Fit 按钮）

---

## 命令行使用

```bash
# 编译并运行
cargo run --bin minic -- run examples/arithmetic.mini

# 词法分析
cargo run --bin minic -- tokens examples/arithmetic.mini

# 中间代码
cargo run --bin minic -- ir examples/arithmetic.mini

# 四元式
cargo run --bin minic -- quads examples/arithmetic.mini

# 优化前 CFG (DOT 格式)
cargo run --bin minic -- cfg examples/arithmetic.mini

# 优化后 CFG (DOT 格式)
cargo run --bin minic -- cfg-post examples/arithmetic.mini

# DAG (DOT 格式)
cargo run --bin minic -- dag examples/arithmetic.mini

# 数据流分析 + 循环检测
cargo run --bin minic -- bonus examples/arithmetic.mini

# 解释器追踪
cargo run --bin minic -- trace examples/arithmetic.mini

# AST (JSON 格式)
cargo run --bin minic -- json examples/arithmetic.mini
```

---

## 测试用例

| 文件                    | 测试内容      | 覆盖特性                                  |
| ----------------------- | ------------- | ----------------------------------------- |
| `arithmetic.mini`     | 算术运算      | +, -, *, /, %, 嵌套表达式, 比较, 逻辑运算 |
| `control_flow.mini`   | 控制流        | if/else, while, for, break                |
| `factorial.mini`      | 阶乘          | 递归函数调用                              |
| `fibonacci.mini`      | 斐波那契      | 递归 + 循环                               |
| `gcd.mini`            | 最大公约数    | 多参数函数, while, 取模                   |
| `selection_sort.mini` | 选择排序      | 多变量, 嵌套 if                           |
| `do_while.mini`       | do-while 循环 | do-while, 循环内 break                    |
| `const_decl.mini`     | 常量声明      | const, 嵌套作用域中的常量                 |
| `unary_logical.mini`  | 一元/逻辑运算 | 取负, 逻辑非, AND, OR                     |
| `nested_calls.mini`   | 嵌套函数调用  | 多函数定义, 嵌套调用, 函数组合            |
| `nested_loops.mini`   | 嵌套循环      | 嵌套 while/for, continue, 嵌套 break      |
| `scope_test.mini`     | 作用域        | 块内变量, 循环变量, 多次赋值              |
| `comparisons.mini`    | 比较运算符    | ==, !=, <, >, <=, >=, 链式比较            |

---

## 构建与运行

### 前置要求

- Rust 工具链 (1.70+)
- Graphviz（用于流图 SVG 渲染）
- Node.js（Tauri 开发依赖）

### 构建编译器

```bash
cargo build --release
```

### 运行 IDE

```bash
cd src-tauri
cargo tauri dev
```

### 运行测试

```bash
cargo test
```

---

## 许可证

本项目为课程实验作品。
