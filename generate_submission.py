#!/usr/bin/env python3
"""Generate all submission files organized by interpreter/LLVM."""
import subprocess, os, re, sys, tempfile
from pathlib import Path

try:
    from docx import Document
    from docx.shared import Inches
    HAS_DOCX = True
except ImportError:
    HAS_DOCX = False

MINIC = str(Path("target/release/minic").resolve())
TEST_DIR = Path("编译器测试用例")

TESTS = {
    "test0.1": "算术表达式",
    "test0.2": "布尔表达式",
    "test0.3": "关系表达式",
    "test0.4": "全局变量",
    "test1.1-1": "if求绝对值",
    "test1.1-2": "if求较大值+100",
    "test1.1-3": "if多条件表达式",
    "test1.2": "else if求绝对值",
    "test1.3": "while求1到10和",
    "test1.4": "do while求1到10和",
    "test1.5-1": "for求1到10和",
    "test1.5-2": "for求1到N和",
    "test2.1-1": "if+while阶乘",
    "test2.1-2": "while+if求最大最小平均",
    "test2.2": "for嵌套if奇数和",
    "test2.3": "while嵌套if偶数和",
    "test2.4-1": "多重for打印三角形",
    "test2.4-2": "双重for求素数",
    "test2.4-3": "双重for乘法表",
    "test2.5": "for嵌套break求素数",
    "test2.6": "break/continue跳转",
    "test2.7": "if嵌套for/while",
    "test3.1": "空函数调用",
    "test3.2-1": "函数求绝对值",
    "test3.2-2": "函数判断素数",
    "test3.3": "函数嵌套调用",
    "test3.4": "多函数调用",
    "test4.1-1": "递归阶乘",
    "test4.1-2": "递归求和",
    "test4.1-3": "递归反序输出",
    "test4.1-4": "递归最大公约数",
    "test4.2-1": "双递归斐波那契",
    "test4.2-2": "双递归组合数",
    "test4.3": "三递归上楼梯",
    "test5.1": "双递归斐波那契(嵌套写法)",
    "test5.2": "双递归组合数(嵌套写法)",
    "test5.3": "三递归上楼梯(嵌套写法)",
    "test5.4": "数组斐波那契",
    "test5.5": "数组排序",
}

INPUTS = {
    "test1.1-2": "5\n3\n",
    "test1.1-3": "2\n1\n",
    "test1.5-2": "10\n",
    "test2.1-1": "5\n",
    "test2.1-2": "3\n1\n5\n2\n4\n",
    "test2.2": "10\n",
    "test2.3": "10\n",
    "test2.4-1": "5\n",
    "test2.4-2": "20\n",
    "test2.4-3": "5\n",
    "test2.5": "20\n",
    "test2.6": "3\n",
    "test2.7": "10\n1\n",
    "test3.2-2": "7\n",
    "test3.3": "10\n",
    "test3.4": "5\n3\n",
    "test4.1-1": "5\n",
    "test4.1-2": "10\n",
    "test4.1-3": "12345\n",
    "test4.1-4": "12\n8\n",
    "test4.2-1": "10\n",
    "test4.2-2": "5\n2\n",
    "test4.3": "10\n",
    "test5.1": "10\n",
    "test5.2": "5\n2\n",
    "test5.3": "10\n",
    "test5.4": "10\n",
    "test5.5": "5\n4\n3\n2\n1\n",
}


def fix_encoding(filepath):
    for enc in ['utf-8', 'gbk', 'gb2312', 'latin-1']:
        try:
            with open(filepath, 'r', encoding=enc) as f:
                return f.read()
        except (UnicodeDecodeError, UnicodeError):
            continue
    with open(filepath, 'r', encoding='latin-1') as f:
        return f.read()


def preprocess(source):
    source = source.replace('\r\n', '\n').replace('\r', '\n')
    source = re.sub(r'//[^\n]*', '', source)
    source = source.replace('；', ';')
    source = re.sub(
        r'^( *)(int|float|char|void)\s+\w+\s*=\s*[^;{}\n]+$',
        r'\g<0>;',
        source,
        flags=re.MULTILINE
    )
    def fix_quotes(m):
        return '"' + m.group(1) + '"'
    source = re.sub(r"'([^']*)'", fix_quotes, source)
    source = re.sub(r'(\w+)\+\+', r'\1 = \1 + 1', source)
    source = re.sub(r'input\s*\(\s*(\w+)\s*\)', r'\1 = input()', source)
    source = re.sub(r'output\s*\(', 'print(', source)
    source = source.replace('write("换行")', 'write("\\n")')
    source = source.replace("write('换行')", 'write("\\n")')
    return source


def run_compiler(cmd, input_text=""):
    result = subprocess.run(
        cmd, input=input_text, capture_output=True, text=True, timeout=30
    )
    return result.stdout.strip()


def get_preprocessed_path(test_name):
    test_file = TEST_DIR / f"{test_name}.txt"
    source = fix_encoding(test_file)
    source = preprocess(source)
    tmp = tempfile.NamedTemporaryFile(mode='w', suffix='.mini', delete=False, encoding='utf-8')
    tmp.write(source)
    tmp.close()
    return tmp.name


def generate_int_file(test_name, output_path, include_llvm=False):
    tmp_path = get_preprocessed_path(test_name)
    try:
        tokens = run_compiler([MINIC, "tokens", tmp_path])
        ir = run_compiler([MINIC, "ir", tmp_path])
        quads = run_compiler([MINIC, "quads", tmp_path])

        content = []
        content.append(f"===== {test_name} 中间表示 =====\n")

        content.append("===== Token 序列 =====\n")
        content.append(tokens)
        content.append("")

        content.append("===== 三地址码 (Three-Address Code) =====\n")
        content.append(ir)
        content.append("")

        content.append("===== 四元式 (Quadruples) =====\n")
        content.append(quads)
        content.append("")

        if include_llvm:
            llvm_ir = run_compiler([MINIC, "llvm", tmp_path])
            content.append("===== LLVM IR =====\n")
            content.append(llvm_ir)
            content.append("")

        with open(output_path, 'w', encoding='utf-8') as f:
            f.write('\n'.join(content))
    finally:
        os.unlink(tmp_path)


def generate_doc_file(test_name, desc, output_path, img_dir):
    if not HAS_DOCX:
        return
    doc = Document()
    doc.add_heading(f'{test_name} - {desc}', level=1)
    doc.add_paragraph('运行结果截图：')
    img_path = Path(img_dir) / f"{test_name}.png"
    if img_path.exists():
        doc.add_picture(str(img_path), width=Inches(6))
    doc.save(output_path)


def main():
    base = Path("report/测试文件")
    interp_dir = base / "解释器"
    llvm_dir = base / "LLVM"
    interp_dir.mkdir(parents=True, exist_ok=True)
    llvm_dir.mkdir(parents=True, exist_ok=True)

    total = len(TESTS)
    print(f"Generating files for {total} tests x 2 modes = {total * 2} sets\n")

    for i, (name, desc) in enumerate(TESTS.items(), 1):
        print(f"[{i}/{total}] {name} - {desc}")

        src = TEST_DIR / f"{name}.txt"
        source = fix_encoding(src)
        source = preprocess(source)

        for mode, out_dir, img_dir, inc_llvm in [
            ("解释器", interp_dir, "test_results", False),
            ("LLVM", llvm_dir, "test_results_llvm", True),
        ]:
            # .txt
            with open(out_dir / f"{name}.txt", 'w', encoding='utf-8') as f:
                f.write(source)
            # .int
            generate_int_file(name, out_dir / f"{name}.int", include_llvm=inc_llvm)
            # .doc
            generate_doc_file(name, desc, out_dir / f"{name}.doc", img_dir)

        print(f"  解释器: .txt .int .doc ✓")
        print(f"  LLVM:   .txt .int .doc ✓")

    print(f"\nDone! Files in: {base}/")
    print(f"  解释器/  ({total} x 3 = {total*3} files)")
    print(f"  LLVM/    ({total} x 3 = {total*3} files)")


if __name__ == "__main__":
    main()
