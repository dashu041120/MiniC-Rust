# 编译原理课程设计报告

## Mini-C 编译器设计与实现

2023级编译原理课程设计
2026年5月

---
# 目录

1. 项目概述与语言规范
2. 编译器架构与数据流全景
3. 词法分析器（Lexer）
4. 语法分析器（Parser）
5. 语义分析器（Semantic）
6. 中间代码生成与优化（IR + Opt）
7. 解释器设计（Interpreter）
8. 扩展功能
9. 测试与验证
10. 总结与展望

---
# 1. 项目概述

## 任务要求
实现一个类 C 语言的编译器，完整覆盖编译原理各阶段：

```
┌──────────┬─────────────────────┬────────┐
│   阶段   │        任务          │  状态  │
├──────────┼─────────────────────┼────────┤
│ 词法分析  │ 源代码 → 记号流      │   ✓    │
│ 语法分析  │ 记号流 → AST         │   ✓    │
│ 语义分析  │ 类型检查 + 作用域    │   ✓    │
│ IR 生成   │ AST → 三地址码/四元式 │   ✓    │
│ 代码优化  │ 常量折叠/代数化简/CSE │   ✓    │
│ 解释执行  │ 执行三地址码          │   ✓    │
│ 扩展 4.1  │ 日志扫描器(NFA/DFA)  │   ✓    │
│ 扩展 4.2  │ 四元式→LLVM IR 转换  │   ✓    │
│ 扩展 4.3  │ 集成开发环境(IDE)    │   ✓    │
└──────────┴─────────────────────┴────────┘
```

## 技术选型
- 实现语言：Rust（内存安全、强类型、零成本抽象）
- 桌面应用：Tauri 框架（前端 Web + 后端 Rust，跨平台体积小）

---
# 1. Mini-C 语言规范 — 数据类型与控制结构

## 数据类型（5种）
```c
int x = 42;           // 64位有符号整数
float pi = 3.14;      // 64位双精度浮点数
char c = 'A';         // 单字符，支持转义序列
"hello"               // 字面量字符串
void f() { ... }      // 无返回值函数
```

## 控制结构（5种）+ 控制流（3种）
```c
if (x > 0) { print(x); } else { print(-x); }
while (i < 10) { i = i + 1; }
do { i = i + 1; } while (i < 10);
for (int i = 0; i < 10; i = i + 1) { print(i); }
break;  continue;  return 0;
```

---
# 1. Mini-C 语言规范 — 运算符与关键字

## 运算符（16个）
```
算术:   +  -  *  /  %
比较:   ==  !=  <  >  <=  >=
逻辑:   &&  ||  !
赋值:   =
取地址: &
```

## 分隔符（8个）
```
(  )  {  }  [  ]  ;  ,
```

## 关键字（15个）
```
int  float  char  void  if  else  while  for  do
return  break  continue  const  print  input
```

---
# 2. 编译器架构设计

```
┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐
│  源代码   │───→│ 词法分析  │───→│ 语法分析  │───→│ 语义分析  │
│          │    │  (Lexer) │    │ (Parser) │    │(Semantic)│
└──────────┘    └──────────┘    └──────────┘    └──────────┘
                    │                │                │
                    ▼                ▼                ▼
               Token 流          AST          带标注 AST + 符号表
                                                      │
                                                      ▼
┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐
│  输出结果  │←───│ 解释执行  │←───│ 代码优化  │←───│ IR 生成   │
│          │    │(Interp.) │    │(Optimize)│    │  (IRGen) │
└──────────┘    └──────────┘    └──────────┘    └──────────┘
```

## 各阶段核心算法
```
词法分析: DFA（确定有限自动机）
语法分析: 递归下降 + 运算符优先级爬升
语义分析: 栈式符号表 + 类型推导
IR 生成:  AST 翻译方案（语法制导）
优化:     常量折叠 + 代数化简 + CSE + 活跃变量分析
解释执行: PC 驱动 + 栈帧管理
```

---
# 2. 数据流全景

以 `int a = 3 + 4 * 2;` 为例，端到端追踪编译器的每一步变换：

```
 "int a = 3 + 4 * 2;"
      |
      | (1) 词法分析 (DFA扫描)
      v
 [Keyword,int] [Ident,a] [Assign] [IntLit,3] [Plus]
 [IntLit,4] [Star] [IntLit,2] [Semicolon]
      |
      | (2) 语法分析 (递归下降)
      v
 VarDecl("a", Int,
   BinOp(Add, IntLit(3), BinOp(Mul, IntLit(4), IntLit(2))))
      |
      | (3) 语义分析 (符号表 + 类型检查)
      v
 带标注 AST + SymbolTable{ a: int }
      |
      | (4) IR生成 (翻译方案)
      v
 (Mul, 4, 2, t0)  (Add, 3, t0, t1)  (Assign, t1, -, a)
      |
      | (5) 优化 (常量折叠)
      v
 (Assign, 11, -, a)          <-- 3 + 4*2 = 3 + 8 = 11
      |
      | (6) 目标代码 (解释/LLVM IR)
      v
 解释执行: 直接输出 11
 LLVM IR:  store i32 11, i32* %a
 x86汇编:  mov dword [rbp-4], 11
```

---
# 3. Token 设计 — 数据结构

## 三层结构

```
Token { kind: TokenKind, span: Span }
  |
  |-- Span { line: usize, col: usize }    <-- 源码位置
  |
  '-- TokenKind (枚举，45个变体)            <-- Token类型
        |-- 字面量(4): IntLit(i64), FloatLit(f64),
        |              StringLit(String), CharLit(char)
        |-- 标识符(1): Ident(String)
        |-- 关键字(15): Int, Float, Void, Char, If, Else,
        |               While, For, Do, Return, Break,
        |               Continue, Const, Print, Input
        |-- 运算符(16): Plus, Minus, Star, Slash, Percent,
        |               Assign, Eq, Ne, Lt, Gt, Le, Ge,
        |               And, Or, Not, Amp
        |-- 分隔符(9): LParen, RParen, LBrace, RBrace,
        |              LBracket, RBracket, Semicolon, Comma, Dot
        '-- 特殊(1):  Eof
```

---
# 3. Token 设计 — 关键设计决策

## 关键字 vs 标识符
- 关键字是*无数据变体*（`Int`, `If` 等）
- 标识符*携带字符串*（`Ident(String)`）
- 词法分析器读取标识符后查关键字表匹配

```rust
let kind = match text.as_str() {
    "int"    => TokenKind::Int,
    "float"  => TokenKind::Float,
    "if"     => TokenKind::If,
    // ... 15个关键字
    _        => TokenKind::Ident(text),  // 非关键字
};
```

## 其他设计要点
- 字面量直接携带值：`IntLit(42)` 存储解析后的数值
- 运算符独立变体：Parser 中直接 `match`，无嵌套
- 序列化支持：派生 `Serialize`/`Deserialize`，供 IDE 使用

---
# 4. 词法分析器 — 核心算法

## 识别标识符/关键字的 DFA

```
输入: "main" → Ident("main"),  "int" → Keyword(Int)

                letter / _
           +------------------+
           |                  |
           v                  |
      +---------+   letter   +---------+
      |  START  |---/digit-->|  IDENT  |
      |   (S0)  |   /_       |   (S1)  |
      +---------+            +---------+
           |                      |
           | other                | other
           v                      v
        [ERROR]               [ACCEPT]
                              查关键字表:
                              "int"   -> Keyword(Int)
                              "main"  -> Ident("main")
```

## 识别整数字面量的 DFA

```
输入: "0", "42", "123"

           digit
      +-------------+
      |             |
      v             |
 +---------+ digit +---------+
 |  START  |------>|   INT   |
 |   (S0)  |       |   (S1)  |
 +---------+       +---------+
      |                  |
      | other            | other
      v                  v
   [ERROR]           [ACCEPT]

 浮点数扩展: INT + '.' + digit*
   S1 --'.'--> S2 --digit--> S3 [ACCEPT]
   例: "3.14", "0.5"
```

---
# 4. 词法分析器 — 分析过程

## 完整扫描过程示例：`int a = 3 + 4 * 2;`

```
步骤  当前字符  动作                    累积    生成 Token
----  --------  ----                    ----    ----------
 1    'i'       进入标识符DFA           "i"     -
 2    'n'       继续匹配                "in"    -
 3    't'       继续匹配                "int"   -
 4    ' '       other -> 查关键字表     -       Keyword(Int)
 5    'a'       进入标识符DFA           "a"     -
 6    ' '       other -> 非关键字       -       Ident("a")
 7    '='       单字符运算符            -       Assign
 8    '3'       进入整数DFA             "3"     -
 9    ' '       other -> 接受           -       IntLit(3)
10    '+'       单字符运算符            -       Plus
11    '4'       进入整数DFA             "4"     -
12    ' '       other -> 接受           -       IntLit(4)
13    '*'       单字符运算符            -       Star
14    '2'       进入整数DFA             "2"     -
15    ';'       other -> 接受           -       IntLit(2)
16    ';'       分隔符                  -       Semicolon
```

最终 Token 流: `[Int, Ident("a"), Assign, IntLit(3), Plus, IntLit(4), Star, IntLit(2), Semicolon, Eof]`

---
# 4. 词法错误检测（5种）

```
┌────────┬──────────────────┬─────────────────────────┬──────────────┐
│  代码  │     错误类型      │       触发条件           │     示例     │
├────────┼──────────────────┼─────────────────────────┼──────────────┤
│  101   │ 非法字符          │ 无法被任何DFA接受        │ @  #  $  `  │
│  102   │ 未闭合的字符串    │ 遇到换行仍未找到闭合 "  │ "hello       │
│  103   │ 未闭合的字符      │ 字符常量缺少闭合 '      │ 'a           │
│  104   │ 未闭合的块注释    │ 文件结束仍未找到 */      │ /* comment   │
│  105   │ 无效的数字格式    │ 数字格式不符合规则       │ 3.14.15      │
└────────┴──────────────────┴─────────────────────────┴──────────────┘
```

## 错误检测实现

```rust
// 101: 非法字符 - DFA无法识别
fn tokenize(&mut self) -> Result<Token> {
    match self.peek() {
        'a'..='z' | 'A'..='Z' => self.read_ident(),
        '0'..='9' => self.read_number(),
        '"' => self.read_string(),
        // ...
        c => Err(LexError::IllegalChar(c, self.pos)),
    }
}

// 102: 未闭合字符串 - 遇到换行/EOF时仍处于字符串DFA中
fn read_string(&mut self) -> Result<Token> {
    loop {
        match self.advance() {
            '"'  => return Ok(StringLit(buf)),
            '\n' | EOF => return Err(UnclosedString),
            c    => buf.push(c),
        }
    }
}
```

---
# 5. 语法分析器 — 设计原理

## 核心算法：递归下降 + 优先级爬升

```
fn parse_program() -> Vec<Function>
  +-> 循环调用 parse_function()

fn parse_function() -> Function
  +-> 解析返回类型: parse_type()
  +-> 解析函数名: expect(Ident)
  +-> 解析参数列表: expect(LParen), parse_params(), expect(RParen)
  '---> 解析函数体: parse_block()
```

## parse_stmt 分派 — 模式匹配 lookahead Token

```
fn parse_stmt() {
    match self.peek() {
        Const      -> parse_const_decl()
        Int/Float/
        Void/Char  -> 变量声明
        If         -> parse_if()
        While      -> parse_while()
        Do         -> parse_do_while()
        For        -> parse_for()
        Return     -> parse_return()
        Break      -> advance(); expect(';')
        Continue   -> advance(); expect(';')
        Print      -> parse print(expr);
        LBrace     -> 块语句 { ... }
        _          -> 表达式语句 expr;
    }
}
```

---
# 5. 控制结构解析 — if 语句

```
fn parse_if():
    expect(If)
    expect(LParen)
    cond = parse_expr()        <-- 条件表达式
    expect(RParen)

    if peek == LBrace:         <-- 块体 or 单语句
        then_body = parse_block()
    else:
        then_body = [parse_stmt()]

    if peek == Else:           <-- 可选 else
        else_body = parse_block() 或 [parse_stmt()]
    else:
        else_body = None

    return Stmt::If { cond, then_body, else_body }
```

## 关键点
- then/else 分支均支持块体 `{...}` 和单语句
- else 分支可选，通过 lookahead 判断

---
# 5. 控制结构解析 — while / do-while

## while 循环
```
fn parse_while():
    expect(While)
    expect(LParen)
    cond = parse_expr()       <-- 先判断条件
    expect(RParen)
    body = parse_block()      <-- 再解析循环体
    return Stmt::While { cond, body }
```

## do-while 循环
```
fn parse_do_while():
    expect(Do)
    body = parse_block()      <-- 先解析循环体
    expect(While)
    expect(LParen)
    cond = parse_expr()       <-- 再判断条件
    expect(RParen)
    expect(Semicolon)
    return Stmt::DoWhile { body, cond }
```

**关键区别**：while 先解析条件再解析循环体；do-while 先解析循环体再解析条件。do-while 以分号结尾。

---
# 5. 控制结构解析 — for 循环

```
fn parse_for():
    expect(For)
    expect(LParen)

    init = if peek == ';'
        then None             <-- init 可省略
        else parse_stmt()

    cond = if peek == ';'
        then None             <-- cond 可省略
        else parse_expr()
    expect(Semicolon)

    update = if peek == ')'
        then None             <-- update 可省略
        else parse_expr()
    expect(RParen)

    body = parse_block()
    return Stmt::For { init, cond, update, body }
```

**设计要点**：for 循环的三部分（init、cond、update）均可省略。
通过 lookahead 判断当前 Token 来决定是否解析。

---
# 5. 表达式解析 — 优先级爬升

## 优先级层次（从低到高）

```
parse_expr()
  +-> parse_or()              // ||   (优先级1)
       +-> parse_and()        // &&   (优先级2)
            +-> parse_equality()    // == != (优先级3)
                 +-> parse_comparison() // < > <= >= (优先级4)
                      +-> parse_additive()   // + - (优先级5)
                           +-> parse_multiplicative() // * / % (优先级6)
                                +-> parse_unary()      // - ! (优先级7)
                                     +-> parse_primary() // 字面量/变量/调用
```

## 以 parse_additive 为例

```rust
fn parse_additive(&mut self) -> Result<Expr> {
    let mut left = self.parse_multiplicative()?;  // 先算高优先级
    while self.check(&TokenKind::Plus) || self.check(&TokenKind::Minus) {
        let op = if self.check(&TokenKind::Plus) { BinOp::Add }
                 else { BinOp::Sub };
        self.advance();
        let right = self.parse_multiplicative()?;
        left = Expr::BinOp { op, left: Box::new(left), right: Box::new(right) };
    }
    Ok(left)
}
```

**关键**：低优先级函数调用高优先级函数，while 循环处理左结合。

---
# 5. 语法分析过程示例

## 解析 `int a = 3 + 4 * 2;`

```
parse_statement()
+-> 看到 Keyword(Int) -> 变量声明
+-> expect(Keyword(Int)) OK
+-> expect(Ident) -> "a" OK
+-> expect(Assign) OK
+-> parse_expression()
|   +-> parse_or()
|       +-> parse_and()
|           +-> parse_equality()
|               +-> parse_comparison()
|                   +-> parse_additive()
|                       +-> parse_multiplicative()
|                       |   +-> parse_unary()
|                       |       +-> parse_primary()
|                       |           +-> IntLit(3) OK
|                       +-> 看到 Plus (+)
|                       +-> parse_multiplicative()
|                           +-> parse_unary()
|                           |   +-> parse_primary()
|                           |       +-> IntLit(4) OK
|                           +-> 看到 Star (*) -> 优先级高于 Plus
|                           +-> parse_unary()
|                               +-> parse_primary()
|                                   +-> IntLit(2) OK
|                           -> 构造 BinOp(Mul, 4, 2)
|                       -> 构造 BinOp(Add, 3, BinOp(Mul, 4, 2))
+-> expect(Semicolon) OK
-> 构造 VarDecl { name: "a", init: BinOp(Add,3,Mul(4,2)) }
```

---
# 5. 语法错误检测（9种）

```
┌────────┬──────────────────┬───────────────────────────┬─────────────────┐
│  代码  │     错误类型      │       触发条件             │      示例       │
├────────┼──────────────────┼───────────────────────────┼─────────────────┤
│  201   │ 缺少标识符        │ 预期标识符但遇到其他Token  │ int = 10;       │
│  202   │ 缺少分号          │ 语句末尾缺少 ;            │ int x = 10      │
│  203   │ 缺少右括号        │ 表达式或参数列表缺少 )    │ (a + b          │
│  204   │ 缺少左花括号      │ 函数体或代码块缺少 {      │ int f()  }      │
│  205   │ 缺少右花括号      │ 函数体或代码块缺少 }      │ int f() {       │
│  206   │ 缺少左括号        │ 条件表达式缺少 (          │ if x > 0        │
│  207   │ 缺少右括号        │ 条件表达式缺少 )          │ if (x > 0 {     │
│  208   │ 缺少 while        │ do-while 循环缺少 while   │ do { } ;        │
│  209   │ 无效的表达式      │ 遇到无法识别的 Token      │ @#$             │
└────────┴──────────────────┴───────────────────────────┴─────────────────┘
```

## 实现方式

```rust
fn expect(&mut self, kind: &TokenKind) -> Result<Token> {
    if self.check(kind) {
        Ok(self.advance())
    } else {
        Err(ParseError::UnexpectedToken {
            expected: kind.clone(),
            got: self.peek().clone(),
            line: self.peek_line(),
        })
    }
}
```

---
# 6. 语义分析器 — 符号表设计

## 栈式作用域管理

```rust
pub struct SymbolTable {
    scopes: Vec<HashMap<String, Symbol>>,  // 作用域栈
}

// 进入新作用域（函数体、代码块）
fn push_scope(&mut self) {
    self.scopes.push(HashMap::new());
}

// 退出作用域
fn pop_scope(&mut self) {
    self.scopes.pop();
}

// 查找变量（从栈顶向下搜索，实现词法作用域）
fn lookup(&self, name: &str) -> Option<&Symbol> {
    for scope in self.scopes.iter().rev() {
        if let Some(sym) = scope.get(name) {
            return Some(sym);
        }
    }
    None
}
```

## 作用域示例

```c
int x = 10;        // 作用域0 (全局)
{
    int y = 20;    // 作用域1
    print(x + y);  // 可以访问 x(作用域0) 和 y(作用域1)
}
// print(y);       // 错误302: y 不在作用域中
```

---
# 6. 语义分析 — 类型检查

## 二元运算类型推导

```rust
fn check_binop(left: &Type, right: &Type, op: &BinOp) -> Result<Type> {
    match (left, right) {
        (Int, Int)   => Ok(Int),
        (Float, Float) => Ok(Float),
        (Int, Float) | (Float, Int) => Ok(Float),  // 隐式提升
        _ => Err(TypeMismatch),                      // 错误310
    }
}
```

## 常量保护

```rust
fn analyze_assign(name: &str, value: &Expr) -> Result<()> {
    let sym = self.symbols.lookup(name)?;
    if sym.is_const {
        return Err(AssignToConst(name));  // 错误309
    }
    // ... 类型兼容性检查
}
```

---
# 6. 语义分析 — 函数调用检查

```rust
fn check_call(name: &str, args: &[Expr]) -> Result<Type> {
    let func = self.symbols.lookup(name)
        .ok_or_else(|| UndeclaredFunc(name))?;  // 错误304

    // 检查参数个数
    if func.params.len() != args.len() {
        return Err(ArgCountMismatch);  // 错误305
    }

    // 检查参数类型
    for (param_type, arg) in func.params.iter().zip(args) {
        let arg_type = self.analyze_expr(arg)?;
        if !self.is_assignable(param_type, &arg_type) {
            return Err(ArgTypeMismatch);  // 错误306
        }
    }

    Ok(func.typ.clone())
}
```

---
# 6. 语义错误检测（10种）

```
┌────────┬──────────────────┬──────────────────────────────┬─────────────────────┐
│  代码  │     错误类型      │         检查时机              │        示例         │
├────────┼──────────────────┼──────────────────────────────┼─────────────────────┤
│  301   │ 名字重复声明      │ 声明时检查当前作用域          │ int x; int x;       │
│  302   │ 名字未声明使用    │ 使用时从内到外查符号表        │ print(y); //未声明  │
│  303   │ 函数重复声明      │ 函数声明时检查全局作用域      │ int f(){} int f(){} │
│  304   │ 函数未声明调用    │ 函数调用时查符号表            │ foo(); //未定义     │
│  305   │ 参数个数不匹配    │ 比较实参和形参个数            │ f(1,2) //声明1参数  │
│  306   │ 参数类型不匹配    │ 比较实参和形参类型            │ f("s") //需要int    │
│  307   │ 返回值不匹配      │ return语句检查返回类型        │ void f(){return 1;}│
│  308   │ break/continue    │ 检查是否在循环体内            │ break; //不在循环内 │
│  309   │ 改变常量值        │ 赋值时检查目标是否为const     │ const int x=1; x=2;│
│  310   │ 运算对象类型      │ 二元/一元运算时检查操作数     │ 1 + "hello"        │
└────────┴──────────────────┴──────────────────────────────┴─────────────────────┘
```

---
# 7. 中间代码生成 — 三地址码

## 形式：每条指令最多三个地址

```
result = arg1 op arg2
```

## 示例：`int a = 3 + 4 * 2;`

```
t0 = 4 * 2      // 乘法优先级高，先计算
t1 = 3 + t0     // 然后计算加法
a  = t1          // 赋值给变量 a
```

## 四元式表示

```
格式: (op, arg1, arg2, result)

 #   op       arg1    arg2    result    说明
 1   FuncBegin main    -       -        函数开始
 2   Mul      4       2       t0       t0 = 4 * 2
 3   Add      3       t0      t1       t1 = 3 + t0
 4   Assign   t1      -       a        a = t1
 5   Param    a       -       -        参数: a
 6   Call     print   1       -        print(a)
 7   Return   0       -       -        return 0
 8   FuncEnd  main    -       -        函数结束
```

---
# 7. 控制流 IR — if-else

## 源代码到三地址码的翻译

```
if (x > 0) {
    a = 1;
} else {
    a = 2;
}

=== 四元式 ===
 #   op       arg1    arg2    result    说明
 1   Gt       x       0       t0       t0 = (x > 0)
 2   CJump    t0      -       L_else   条件为假跳转
 3   Assign   1       -       a        a = 1 (then分支)
 4   Jump     -       -       L_end    跳过else
 5   Label    L_else  -       -        else标签
 6   Assign   2       -       a        a = 2 (else分支)
 7   Label    L_end   -       -        结束标签
```

## 翻译规则

```
if (cond) S1 else S2
  =>
  CJump(cond, -, L_else)     // 条件为假跳到else
  S1的四元式
  Jump(L_end)                // 跳过else
  Label(L_else)
  S2的四元式
  Label(L_end)
```

---
# 7. 控制流 IR — while 循环

```
while (i < 10) { i = i + 1; }

=== 四元式 ===
 #   op       arg1    arg2    result    说明
 1   Jump     -       -       L_cond   跳到条件判断
 2   Label    L_body  -       -        循环体标签
 3   Add      i       1       t0       t0 = i + 1
 4   Assign   t0      -       i        i = t0
 5   Label    L_cond  -       -        条件标签
 6   Lt       i       10      t1       t1 = (i < 10)
 7   CJump    t1      -       L_body   为真跳回循环体
 8   Label    L_end   -       -        循环结束
```

---
# 7. break/continue 的实现 — 标签栈

```rust
pub struct IrGenerator {
    break_labels: Vec<String>,     // break跳转目标栈
    continue_labels: Vec<String>,  // continue跳转目标栈
}
```

## 进入循环时压栈，退出时弹栈

```rust
fn gen_break(&mut self) -> Result<()> {
    if let Some(label) = self.break_labels.last() {
        self.emit(IrOp::Jump, Label(label.clone()));
    } else {
        return Err(BreakOutsideLoop);  // 错误308
    }
}

fn gen_continue(&mut self) -> Result<()> {
    if let Some(label) = self.continue_labels.last() {
        self.emit(IrOp::Jump, Label(label.clone()));
    } else {
        return Err(ContinueOutsideLoop);
    }
}
```

---
# 7. 中间代码优化 — 常量折叠

## 编译时计算常量表达式

```
┌────────────────────────────────┬──────────────────────────────┐
│           优化前               │           优化后              │
├────────────────────────────────┼──────────────────────────────┤
│  Mul  4   2   t0               │                               │
│  Add  3   t0  t1         ==>   |  Assign  11  -   a            │
│  Assign t1  -   a              │                               │
└────────────────────────────────┴──────────────────────────────┘
  3 + 4*2 = 3 + 8 = 11, 三条指令折叠为一条赋值
```

```rust
pub fn constant_fold(program: &mut IrProgram) {
    for inst in &mut program.instructions {
        if let (Some(IntConst(a)), Some(IntConst(b))) = (&inst.arg1, &inst.arg2) {
            match &inst.op {
                Add => { inst.op = Assign; inst.arg1 = Some(IntConst(a + b)); }
                Mul => { inst.op = Assign; inst.arg1 = Some(IntConst(a * b)); }
                Sub => { inst.op = Assign; inst.arg1 = Some(IntConst(a - b)); }
                Div => { if *b != 0 { ... }}
                _ => {}
            }
        }
    }
}
```

---
# 7. 中间代码优化 — 代数化简与 CSE

## 代数化简 — 利用恒等式消除冗余

```
┌────────────────────────────────┬──────────────────────────────┐
│           优化前               │           优化后              │
├────────────────────────────────┼──────────────────────────────┤
│  Mul  x   1   t0               │  Assign x   -   t0  (x*1=x)  │
│  Add  t0  0   t1         ==>   |  Assign t0  -   t1  (t0+0=t0)│
│  Mul  y   0   t2               │  Assign 0   -   t2  (y*0=0)  │
└────────────────────────────────┴──────────────────────────────┘
```

## 公共子表达式消除 (CSE) — DAG 识别重复计算

```
┌────────────────────────────────┬──────────────────────────────┐
│           优化前               │           优化后              │
├────────────────────────────────┼──────────────────────────────┤
│  t0 = a + b                    │  t0 = a + b                  │
│  t1 = a + b   (重复计算!) ==>  |  t1 = t0    (共享结果)        │
│  t2 = t0 * t1                  │  t2 = t0 * t0                │
└────────────────────────────────┴──────────────────────────────┘
```

---
# 7. 控制流图 (CFG)

## 基本块划分规则

```
1. 第一条指令是 Leader
2. 跳转目标是 Leader
3. 跳转指令的下一条指令是 Leader
```

## 示例：while 循环的 CFG

```
// while (i < 10) { print(i); i = i + 1; }

          +--------------+
          |  BB0: Entry  |
          |  Jump L_cond |
          +------+-------+
                 |
                 v
          +--------------+
     +--->| BB2: Cond    |
     |    | Lt i 10 t1   |
     |    | CJump t1     |
     |    +------+-------+
     |       true |  false
     |            v       v
     |    +--------------+  +--------------+
     |    | BB1: Body    |  | BB3: Exit    |
     +----| Param i      |  | (fall through)|
          | Call print   |  +--------------+
          | Add i 1 t0   |
          | Assign t0 i  |
          | Jump L_cond  |
          +--------------+
```

---
# 7. 活跃变量分析

## DEF / USE 集合

```
DEF(v) = 基本块中 v 被定义(赋值)的集合
USE(v) = 基本块中 v 被使用(读取)的集合（在定义之前）
```

## 示例

```
BB1: t0 = a + b     // DEF={t0}, USE={a,b}
     t1 = t0 * c    // DEF={t1}, USE={t0,c}
     x = t1         // DEF={x},  USE={t1}
```

## 反向传播公式

```
IN[B]  = USE[B] ∪ (OUT[B] - DEF[B])
OUT[B] = ∪ IN[successor]
```

用途：为寄存器分配和死代码消除提供信息

---
# 8. 解释器设计 — 核心数据结构

```rust
pub struct Interpreter {
    pc: usize,                                   // 程序计数器
    variables: HashMap<String, RuntimeValue>,     // 变量环境
    temps: HashMap<usize, RuntimeValue>,          // 临时变量
    frames: Vec<Frame>,                           // 调用栈
    func_table: HashMap<String, usize>,           // 函数表(名称->入口PC)
}

pub struct Frame {
    return_pc: usize,                            // 返回地址
    variables: HashMap<String, RuntimeValue>,     // 保存的变量
    temps: HashMap<usize, RuntimeValue>,          // 保存的临时变量
    return_target: Option<Value>,                 // 返回值目标
}
```

---
# 8. 解释器设计 — 主执行循环

```rust
pub fn run(&mut self) -> Result<()> {
    self.build_func_table();  // 预扫描: 记录每个函数的入口PC

    while self.pc < self.program.instructions.len() {
        let inst = &self.program.instructions[self.pc];
        match &inst.op {
            Add    => self.exec_add(inst)?,
            Sub    => self.exec_sub(inst)?,
            Mul    => self.exec_mul(inst)?,
            Jump   => self.exec_jump(inst)?,    // 修改PC
            CJump  => self.exec_cjump(inst)?,   // 条件修改PC
            Call   => self.exec_call(inst)?,    // 压栈+跳转
            Return => self.exec_return(inst)?,  // 弹栈+返回
            // ... 其他操作
        }
        self.pc += 1;  // 默认前进（Jump/Call/Return 会修改 PC）
    }
    Ok(())
}
```

---
# 8. 解释器 — 函数调用与调用栈

## 函数调用实现

```rust
fn exec_call(&mut self, inst: &Instruction) -> Result<()> {
    let func_name = /* 从inst.arg1提取 */;
    let arg_count = /* 从inst.arg2提取 */;

    // 1. 收集参数（从前面的 Param 指令）
    let mut args = Vec::new();
    for i in (self.pc - arg_count)..self.pc {
        args.push(self.get_value(&self.program.instructions[i].arg1)?);
    }

    // 2. 保存当前帧
    self.frames.push(Frame {
        return_pc: self.pc + 1,
        variables: self.variables.clone(),
        temps: self.temps.clone(),
        return_target: inst.result.clone(),
    });

    // 3. 跳转到函数入口
    self.pc = self.func_table[&func_name];

    // 4. 绑定参数到新变量环境
    for (param, arg) in func_params.iter().zip(args) {
        self.variables.insert(param.name, arg);
    }
    Ok(())
}
```

---
# 8. 解释器 — factorial(5) 调用栈

```
factorial(int n) {
    if (n <= 1) return 1;
    return n * factorial(n - 1);
}
int main() {
    int result = factorial(5);
    print(result);
}
```

## 执行 factorial(5) 时的调用栈变化

```
Call Stack (最深状态):
+--------------------+
| main()             |  PC: 15, result: ?
+--------------------+
| factorial(5)       |  PC: 8,  n: 5, t0: false
+--------------------+
| factorial(4)       |  PC: 8,  n: 4, t0: false
+--------------------+
| factorial(3)       |  PC: 8,  n: 3, t0: false
+--------------------+
| factorial(2)       |  PC: 8,  n: 2, t0: false
+--------------------+
| factorial(1)       |  PC: 3,  n: 1, t0: true -> return 1
+--------------------+

回溯计算:
  factorial(1) = 1
  factorial(2) = 2 * 1 = 2
  factorial(3) = 3 * 2 = 6
  factorial(4) = 4 * 6 = 24
  factorial(5) = 5 * 24 = 120

输出: 120
```

---
# 8. 运行时错误检测（5种）

```
┌──────────────────────┬─────────────────────────────────┬─────────────────────┐
│      错误类型         │          检测机制               │        示例         │
├──────────────────────┼─────────────────────────────────┼─────────────────────┤
│ 除以零检测            │ Div/Mod 时检查除数是否为0       │ int x = 10 / 0;    │
│ 类型不匹配检测        │ 运算时检查操作数类型兼容性       │ 1 + "hello"        │
│ 未定义函数调用        │ Call 时查函数表                 │ foo(); //未定义     │
│ 未定义标签跳转        │ Jump/CJump 时查标签表           │ goto L_xyz;        │
│ 最大步数限制          │ 执行步数超过阈值时终止          │ while(1){} 死循环  │
└──────────────────────┴─────────────────────────────────┴─────────────────────┘
```

## 执行跟踪

```
每条指令执行前记录状态，支持单步调试：

STEP 0: PC=0
  Instruction: FuncBegin main
  Variables: {}

STEP 1: PC=1
  Instruction: Param 5
  Variables: {}

STEP 2: PC=2
  Instruction: Call factorial 1 t0
  Variables: {}

STEP 3: PC=0 (进入factorial)
  Instruction: Le n 1 t0
  Variables: {n: 5}
```

---
# 9. 扩展 4.1 — 日志扫描器

## 理论基础

```
正则表达式 ---(Thompson构造)---> ε-NFA
                                    |
                    (子集构造法)    v
                                  DFA
                                    |
                    (等价类划分)    v
                              最小化 DFA
```

## Thompson 构造法示例

```
单字符 'a':    ->(0) --a--> ((1))

选择 a|b:
         +--ε-->(1)--a-->(2)--ε--+
  ->(0)--+                      +-->((4))
         +--ε-->(3)--b-->(4)--ε--+

闭包 a*:
         +--ε-->(1)--a-->(2)--ε--+
  ->(0)--+                      +-->((4))
         +--------ε------------+
```

---
# 9. 日志扫描器 — 性能数据

## 状态压缩

```
+-------------------+--------+
|      指标          |  数值  |
+-------------------+--------+
| NFA 状态数         |  156   |
| DFA 状态数         |   42   |
| 最小化 DFA 状态数  |   28   |
| 匹配速度          | ~10K行/秒 |
+-------------------+--------+
```

状态压缩: 156 → 42 → 28 (压缩 82%)

---
# 9. 子集构造法与 DFA 最小化

## 子集构造: e-NFA -> DFA

```
e-NFA 状态集              DFA 状态
------------------------------------
{0,1,2,4,7}        ->     A (起始)
{1,2,3,4,6,7}      ->     B
{1,2,4,5,6,7}      ->     C
{1,2,4,5,6,7}      ->     D (接受)
```

## DFA 最小化: 等价类划分

```
初始划分 P0: {非接受态, 接受态}
        |
        v 区分转移行为不同者
划分 P1: {A}, {B,C,D}, ...
        |
        v 等价合并
最小 DFA: 状态数 42 -> 28
```

## Rust 实现

```rust
fn subset_construction(nfa: &Nfa) -> Dfa {
    let start = epsilon_closure(&nfa, HashSet::from([nfa.start]));
    let mut worklist = vec![start];
    while let Some(state_set) = worklist.pop() {
        for ch in all_input_chars() {
            let next = epsilon_closure(&nfa, move(&nfa, &state_set, ch));
            if !visited.contains(&next) {
                worklist.push(next);
            }
        }
    }
    // 构建DFA转移表...
}
```

---
# 9. 扩展 4.2 — IR 转换器

## 四元式 → LLVM IR 映射

```
+-------------------+--------------------------------------------+
|     四元式         |           LLVM IR                          |
+-------------------+--------------------------------------------+
| VarDecl x         | %x = alloca i32                            |
| Assign val - x    | store i32 %val, i32* %x                    |
| Add a b t         | %t = add i32 %a, %b                        |
| Mul a b t         | %t = mul i32 %a, %b                        |
| Lt a b t          | %t = icmp slt i32 %a, %b                   |
| CJump cond L      | br i1 %cond, label %L, label %fall          |
| Call f n t        | %t = call i32 @f(i32 %a, ...)              |
| Return v          | ret i32 %v                                  |
+-------------------+--------------------------------------------+
```

特点：SSA 形式 + alloca/store/load 模式

---
# 9. IR 转换器 — 完整 LLVM IR 示例

```llvm
; int main() { int a = 3 + 4 * 2; print(a); return 0; }

define i32 @main() {
entry:
  %a = alloca i32
  %t0 = mul i32 4, 2          ; 常量已折叠: %t0 = 8
  %t1 = add i32 3, %t0        ; 常量已折叠: %t1 = 11
  store i32 %t1, i32* %a
  %a_val = load i32, i32* %a
  call void @print(i32 %a_val)
  ret i32 0
}

declare void @print(i32)
```

---
# 9. 扩展 4.3 — IDE 架构

## Tauri 三层架构

```
+-----------------------------------------------------+
|              Frontend (Web)                          |
|  - CodeMirror 代码编辑器                              |
|  - 多标签分析面板 (Token/AST/IR/四元式/CFG/DAG)       |
|  - SVG 可视化 (CFG 和 DAG 的图形化展示)                |
+-----------------------------------------------------+
|              Tauri Bridge                            |
|  - compile_run, compile_tokens                       |
|  - compile_ir, compile_quads                         |
|  - compile_cfg, analyze_all                          |
+-----------------------------------------------------+
|              Backend (Rust)                           |
|  - minic 编译器核心                                   |
|  - Graphviz DOT 渲染                                 |
+-----------------------------------------------------+
```

- 前端：Web 技术，快速迭代 UI
- 后端：Rust 编译器核心，保证性能
- Bridge：Tauri 命令层，前后端 JSON 通信

---

# 9. IDE 功能与 LSP

## IDE 功能一览

```
+------------------+--------------------------------------------+
|      功能        │           说明                              |
+------------------+--------------------------------------------+
| 语法高亮          │ 关键字、类型、函数、字符串、数字、注释      |
| 自动缩进          │ 根据 { 和 } 自动调整                       |
| 实时错误检查      │ LSP 服务器集成，200ms 防抖                 |
| 代码执行          │ 运行和调试程序，支持执行跟踪               |
| 多种分析视图      │ 词法流、AST、IR、四元式、CFG、DAG          |
| SVG 可视化        │ CFG 和 DAG 的图形化展示                    |
+------------------+--------------------------------------------+
```

## LSP 实时检查流程

```
IDE --[textDocument/didChange]--> LSP Server
                                    |
                                    v
                               编译器分析
                                    |
                                    v
IDE <--[publishDiagnostics]------ 返回诊断信息
```

- 200ms 防抖：避免频繁触发编译
- 诊断结果：行号 + 列号 + 错误信息

---
# 10. 测试与验证

## 测试用例（13 个示例文件，全部通过）

```
+-----------------+------------------------------------+------+
|    测试用例      |        功能覆盖                    | 结果 |
+-----------------+------------------------------------+------+
| arithmetic      | +, -, *, /, %, 优先级              |  OK  |
| factorial       | 递归函数调用                        |  OK  |
| fibonacci       | 循环 + 变量                         |  OK  |
| control_flow    | if/else, for, while, break, cont.  |  OK  |
| gcd             | 循环 + 取模                         |  OK  |
| do_while        | do-while 循环                       |  OK  |
| const_decl      | const 关键字                        |  OK  |
| selection_sort  | 复杂逻辑（嵌套循环+条件）           |  OK  |
| nested_calls    | 多层函数嵌套调用                    |  OK  |
| nested_loops    | 多重嵌套循环                        |  OK  |
| scope_test      | 嵌套作用域变量解析                  |  OK  |
| unary_logical   | 逻辑非(!)运算                       |  OK  |
| comparisons     | 关系运算符(==,!=,<,>,<=,>=)        |  OK  |
+-----------------+------------------------------------+------+
```

## arithmetic.mini 示例

```c
int main() {
    int a = 3 + 4 * 2;       // 优先级: 先乘后加 = 11
    int b = (3 + 4) * 2;     // 括号改变优先级 = 14
    int c = 10 - 3 - 2;      // 左结合: (10-3)-2 = 5
    int d = 100 % 7;         // 取模: 100 mod 7 = 2
    print(a); print(b); print(c); print(d);
    return 0;
}
// 输出: 11  14  5  2
```

---
# 10. 完整错误检测能力 — 词法与语法（14种）

## 词法错误（5种）

```
代码  错误类型           触发示例
101   非法字符           @  #  $  `
102   未闭合的字符串     "hello
103   未闭合的字符       'a
104   未闭合的块注释     /* comment
105   无效的数字格式     3.14.15
```

## 语法错误（9种）

```
代码  错误类型           触发示例
201   缺少标识符         int = 10;
202   缺少分号           int x = 10
203   缺少右括号         (a + b
204   缺少左花括号       int f()  }
205   缺少右花括号       int f() {
206   缺少左括号         if x > 0
207   缺少右括号         if (x > 0 {
208   缺少 while         do { } ;
209   无效的表达式       @#$
```

---

# 10. 完整错误检测能力 — 语义（10种）

## 语义错误（10种）

```
代码  错误类型             触发示例
301   名字重复声明         int x; int x;
302   名字未声明使用       print(y);  //未声明
303   函数重复声明         int f(){} int f(){}
304   函数未声明调用       foo();  //未定义
305   参数个数不匹配       f(1,2)  //声明1参数
306   参数类型不匹配       f("s")  //需要int
307   返回值不匹配         void f(){return 1;}
308   break/continue       break;  //不在循环内
309   改变常量值           const int x=1; x=2;
310   运算对象类型         1 + "hello"
```

## 错误处理策略

- 遇错继续：收集所有错误，不因第一个错误停止
- 精确位置：报告行号 + 列号
- 错误编号：三位数编码，首位表示阶段（1=词法 2=语法 3=语义）

---
# 10. 运行时错误检测（5种）

```
代码  错误类型             检测机制                     触发示例
----  ----------------    -------------------------    ----------------
401   除以零              Div/Mod时检查除数             10 / 0
402   类型不匹配          运算时检查操作数类型          1 + "hello"
403   未定义函数调用      Call时查函数表                foo();
404   未定义标签跳转      Jump/CJump时查标签表          goto L_xyz;
405   最大步数限制        执行步数超过阈值              while(1){}
```

## 错误汇总

```
+----------+------+--------------------------+
|   类别   | 数量 |       覆盖范围           |
+----------+------+--------------------------+
| 词法错误 |  5   | 字符级: 非法字符/未闭合  |
| 语法错误 |  9   | 结构级: 缺少关键字/符号  |
| 语义错误 | 10   | 逻辑级: 类型/作用域/常量 |
| 运行时   |  5   | 执行级: 除零/未定义      |
+----------+------+--------------------------+
| 总计     | 29   | 全阶段覆盖              |
+----------+------+--------------------------+
```

---
# 11. 结果分析

## 编译器功能完整性

```
词法分析: 15 关键字 + 16 运算符 + 8 分隔符 + 4 字面量 = 43 种 Token
语法分析: 递归下降 + 优先级爬升, 支持7级优先级
语义分析: 10 种语义错误检测, 栈式作用域管理
中间代码: 三地址码 + 四元式双格式输出
优化:     常量折叠 + 代数化简 + CSE + 活跃变量分析
解释执行: 5 种运行时错误检测, 支持执行跟踪
扩展:     NFA/DFA扫描器 + LLVM IR转换器 + Tauri IDE
```

## 创新点

```
1. Rust 实现: 内存安全，类型系统强大，零成本抽象
2. 完整跟踪: 解释器支持执行跟踪，每步记录 PC、指令、变量状态
3. 可视化工具: Tauri IDE 提供 6 种分析视图
4. 多格式输出: 三地址码、四元式、CFG DOT、DAG DOT
5. LSP 集成: 实时错误检查，200ms 防抖
6. 优化框架: 三种局部优化 + 活跃变量分析 + 循环检测
```

---
# 11. 局限性与改进方向

## 局限性

```
- 类型系统: 只支持 int、float、void、char，无数组/结构体/指针
- 优化深度: 无循环不变量外提、无函数内联、无向量化
- 错误恢复: 遇错即停，无 panic-mode 恢复策略
- 标准库: 无标准库，仅支持 print/input 内置函数
- 目标代码: 仅解释执行 + LLVM IR，无原生机器码生成
```

## 改进方向

```
- 扩展类型系统: 数组、结构体、指针、字符串操作
- 添加更多优化: 循环不变量外提、函数内联、死代码消除
- 实现错误恢复: panic-mode、同步词法单元集
- 添加后端: x86/ARM 汇编生成
- 实现标准库: 文件 I/O、字符串处理、数学函数
- JIT 编译: 热点函数即时编译
```

---
# 参考文献

1. Aho, A. V., et al. (2006).
   Compilers: Principles, Techniques, and Tools (2nd ed.)

2. Cooper, K. D., & Torczon, L. (2011).
   Engineering a Compiler (2nd ed.)

3. Muchnick, S. S. (1997).
   Advanced Compiler Design and Implementation

4. The Rust Programming Language (2024)
   https://doc.rust-lang.org/book/

5. LLVM Project (2024)
   https://llvm.org/docs/

6. Tauri Framework (2024)
   https://tauri.app/

---
# 谢谢！

## Q & A
