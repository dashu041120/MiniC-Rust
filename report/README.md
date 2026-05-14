# 编译原理课程设计报告文档

## 文档清单

本目录包含以下文档：

### 1. 课程设计报告（Typst格式）

**文件**：`编译原理课程设计报告.typ`

**内容**：
- 项目概述
- Mini-C语言规范
- 编译器架构设计
- 词法分析器设计与实现
- 语法分析器设计与实现
- 语义分析器设计与实现
- 中间代码生成
- 中间代码优化
- 解释器设计
- 扩展功能（日志扫描器、IR转换器、IDE）
- 测试与验证
- 结果分析与讨论
- 参考文献
- 附录

**编译方法**：
```bash
# 安装Typst
# Windows: winget install Typst.Typst
# macOS: brew install typst
# Linux: cargo install typst-cli

# 编译PDF
typst compile 编译原理课程设计报告.typ
```

### 2. 演示文稿（Typst Beamer格式）

**文件**：`编译原理课程设计演示.typ`

**内容**：
- 项目概述
- Mini-C语言规范
- 编译器架构设计
- 词法分析器
- 语法分析器
- 语义分析器
- 中间代码生成
- 中间代码优化
- 解释器设计
- 扩展功能
- 测试与验证
- 总结与展望

**编译方法**：
```bash
typst compile 编译原理课程设计演示.typ
```

**备注**：
- 16:9比例，适合投影展示
- 包含25页幻灯片
- 内嵌SVG图片（DFA、CFG、DAG等）

### 3. 终端演示文稿（Markdown格式，用于slides工具）

**文件**：`slides.md`

**内容**：
- 终端风格演示文稿，使用ASCII艺术绘制流程图、DFA、NFA等
- 约51页幻灯片，涵盖所有编译器阶段，含完整代码示例和数据流追踪
- 适合终端环境展示

**使用方法**：
```bash
# 安装slides工具
# go install github.com/maaslalani/slides@latest

# 运行演示
slides slides.md
```

### 4. 讲解文稿（Markdown格式）

**文件**：`讲解文稿.md`

**内容**：
- 详细的讲解脚本（约20分钟）
- 答辩问题准备（30个问题及解答）
- 涵盖词法分析、语法分析、语义分析、中间代码、优化、解释器、扩展功能等

**使用方法**：
- 直接用Markdown查看器打开
- 可转换为PDF或PPT

### 4. 截图指南

在`编译原理课程设计报告.typ`的附录C中，列出了所有需要截图的位置：

| 图编号 | 内容 | 建议工具 |
|--------|------|----------|
| @fig:pipeline | 编译器总体架构流程图 | draw.io或mermaid |
| @fig:ident_dfa | 标识符/关键字识别DFA | draw.io或Graphviz |
| @fig:int_dfa | 整数字面量识别DFA | draw.io或Graphviz |
| @fig:float_dfa | 浮点数字面量识别DFA | draw.io或Graphviz |
| @fig:scope_stack | 符号表作用域栈示意图 | draw.io |
| @fig:cfg_example | 控制流图示例 | Graphviz渲染DOT输出 |
| @fig:dag_example | DAG示例 | Graphviz渲染DOT输出 |
| @fig:call_stack | 函数调用栈示意图 | draw.io |
| @fig:nfa_construction | NFA构造示例 | draw.io或Graphviz |
| @fig:subset_construction | 子集构造法示例 | draw.io或Graphviz |
| @fig:dfa_minimization | DFA最小化示例 | draw.io或Graphviz |
| @fig:ide_overview | IDE整体界面 | 系统截图工具 |
| @fig:ide_analysis | IDE分析视图 | 系统截图工具 |

## 快速开始

### 1. 编译报告

```bash
cd /home/dashu/tmp/llvm-diy/report
typst compile 编译原理课程设计报告.typ
```

### 2. 编译演示文稿

```bash
typst compile 编译原理课程设计演示.typ
```

### 3. 查看讲解文稿

```bash
# 使用Markdown查看器
xdg-open 讲解文稿.md  # Linux
open 讲解文稿.md       # macOS
start 讲解文稿.md      # Windows
```

### 4. 运行终端演示

```bash
slides slides.md
```

## 文档结构

```
report/
├── README.md                           # 本文件
├── 编译原理课程设计报告.typ              # 课程设计报告（Typst）
├── 编译原理课程设计演示.typ              # 演示文稿（Typst）
├── slides.md                           # 终端演示文稿（slides工具）
├── 讲解文稿.md                          # 讲解文稿和答辩问题
└── figures/                            # SVG图片（13个）
```

## 答辩准备

### 时间分配（建议）

- 开场白：1分钟
- 项目概述：2分钟
- Mini-C语言规范：3分钟
- 编译器架构：3分钟
- 各阶段实现细节：8分钟
- 扩展功能：5分钟
- 测试与验证：3分钟
- 总结与展望：2分钟
- **总计**：约27分钟

### 常见问题

详见`讲解文稿.md`中的"答辩问题准备"部分，共30个问题，涵盖：

1. **词法分析**（3个问题）
2. **语法分析**（3个问题）
3. **语义分析**（3个问题）
4. **中间代码生成**（3个问题）
5. **优化**（3个问题）
6. **解释器**（3个问题）
7. **扩展功能**（3个问题）
8. **设计决策**（3个问题）
9. **理论知识**（3个问题）
10. **实际应用**（3个问题）

### 答辩技巧

1. **熟悉代码**：确保能够解释每个关键函数的实现
2. **理解原理**：不仅知道"怎么做"，还要知道"为什么这样做"
3. **准备示例**：准备好具体的代码示例和运行结果
4. **了解局限**：诚实地说明编译器的局限性和改进方向
5. **保持自信**：展示对编译原理的深入理解

## 注意事项

1. **Typst版本**：建议使用Typst 0.11.0或更高版本
2. **字体**：报告使用SimSun字体，如果系统没有该字体，可能需要替换
3. **polylux包**：演示文稿需要polylux包，Typst会自动下载
4. **截图**：报告中标红的图片需要手动截图并插入

## 更新日志

- 2026-05-13：创建文档结构
- 2026-05-13：完成课程设计报告
- 2026-05-13：完成演示文稿
- 2026-05-13：完成讲解文稿和答辩问题
