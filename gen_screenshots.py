#!/usr/bin/env python3
"""Generate terminal-style screenshot images for all test cases using Pillow."""
import subprocess, os, re, tempfile, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

TEST_DIR = Path("编译器测试用例")
OUTPUT_DIR_LLVM = Path("test_results_llvm")
OUTPUT_DIR_INT = Path("test_results")
OUTPUT_DIR_LLVM.mkdir(exist_ok=True)
OUTPUT_DIR_INT.mkdir(exist_ok=True)

MINIC = str(Path("target/release/minic").resolve())

TESTS = {
    "test0.1": {"input": "", "desc": "算术表达式"},
    "test0.2": {"input": "", "desc": "布尔表达式"},
    "test0.3": {"input": "", "desc": "关系表达式"},
    "test0.4": {"input": "", "desc": "全局变量"},
    "test1.1-1": {"input": "", "desc": "if求绝对值"},
    "test1.1-2": {"input": "5\n3\n", "desc": "if求较大值+100"},
    "test1.1-3": {"input": "2\n1\n", "desc": "if多条件表达式"},
    "test1.2": {"input": "", "desc": "else if求绝对值"},
    "test1.3": {"input": "", "desc": "while求1到10和"},
    "test1.4": {"input": "", "desc": "do while求1到10和"},
    "test1.5-1": {"input": "", "desc": "for求1到10和"},
    "test1.5-2": {"input": "10\n", "desc": "for求1到N和"},
    "test2.1-1": {"input": "5\n", "desc": "if+while阶乘"},
    "test2.1-2": {"input": "3\n1\n5\n2\n4\n", "desc": "while+if求最大最小平均"},
    "test2.2": {"input": "10\n", "desc": "for嵌套if奇数和"},
    "test2.3": {"input": "10\n", "desc": "while嵌套if偶数和"},
    "test2.4-1": {"input": "5\n", "desc": "多重for打印三角形"},
    "test2.4-2": {"input": "20\n", "desc": "双重for求素数"},
    "test2.4-3": {"input": "5\n", "desc": "双重for乘法表"},
    "test2.5": {"input": "20\n", "desc": "for嵌套break求素数"},
    "test2.6": {"input": "3\n", "desc": "break/continue跳转"},
    "test2.7": {"input": "10\n1\n", "desc": "if嵌套for/while"},
    "test3.1": {"input": "", "desc": "空函数调用"},
    "test3.2-1": {"input": "", "desc": "函数求绝对值"},
    "test3.2-2": {"input": "7\n", "desc": "函数判断素数"},
    "test3.3": {"input": "10\n", "desc": "函数嵌套调用"},
    "test3.4": {"input": "5\n3\n", "desc": "多函数调用"},
    "test4.1-1": {"input": "5\n", "desc": "递归阶乘"},
    "test4.1-2": {"input": "10\n", "desc": "递归求和"},
    "test4.1-3": {"input": "12345\n", "desc": "递归反序输出"},
    "test4.1-4": {"input": "12\n8\n", "desc": "递归最大公约数"},
    "test4.2-1": {"input": "10\n", "desc": "双递归斐波那契"},
    "test4.2-2": {"input": "5\n2\n", "desc": "双递归组合数"},
    "test4.3": {"input": "10\n", "desc": "三递归上楼梯"},
    "test5.1": {"input": "10\n", "desc": "双递归斐波那契(嵌套写法)"},
    "test5.2": {"input": "5\n2\n", "desc": "双递归组合数(嵌套写法)"},
    "test5.3": {"input": "10\n", "desc": "三递归上楼梯(嵌套写法)"},
    "test5.4": {"input": "10\n", "desc": "数组斐波那契"},
    "test5.5": {"input": "5\n4\n3\n2\n1\n", "desc": "数组排序"},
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
        r'\g<0>;', source, flags=re.MULTILINE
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


def run_test(name, info, cmd_prefix="run"):
    test_file = TEST_DIR / f"{name}.txt"
    if not test_file.exists():
        return None, f"File not found: {test_file}"
    source = fix_encoding(test_file)
    source = preprocess(source)
    with tempfile.NamedTemporaryFile(mode='w', suffix='.mini', delete=False, encoding='utf-8') as f:
        f.write(source)
        tmp_path = f.name
    try:
        timeout = 5 if name == 'test5.5' and cmd_prefix == 'llvm-run' else 30
        result = subprocess.run(
            [MINIC, cmd_prefix, tmp_path],
            input=info.get("input", ""),
            capture_output=True, text=True, timeout=timeout
        )
        output = result.stdout.strip()
        error = result.stderr.strip()
        if result.returncode != 0 and error:
            error_lines = [l for l in error.split('\n') if 'Error' in l or 'error' in l]
            return None, '\n'.join(error_lines) if error_lines else error
        return output, None
    except subprocess.TimeoutExpired:
        return None, "Timeout"
    except Exception as e:
        return None, str(e)
    finally:
        os.unlink(tmp_path)


def render_terminal_image(lines, output_path, title=""):
    """Render text lines as a terminal-style dark image with proper CJK font."""
    # Font setup - Source Han Sans CN supports both CJK and Latin
    font_path = "/usr/share/fonts/adobe-source-han-sans/SourceHanSansCN-Regular.otf"
    try:
        font = ImageFont.truetype(font_path, 18)
    except Exception:
        font = ImageFont.load_default()

    # Colors
    bg_color = (30, 30, 30)       # #1e1e1e
    fg_color = (204, 204, 204)    # #cccccc
    cyan = (0, 255, 255)          # title color
    green = (0, 200, 0)           # command color
    prompt_color = (80, 200, 80)  # $ prompt

    # Measure text
    dummy = Image.new('RGB', (1, 1))
    draw = ImageDraw.Draw(dummy)

    line_height = 26
    padding_x = 20
    padding_y = 16
    title_height = 32

    max_width = 0
    for line in lines:
        # Strip ANSI codes for measurement
        clean = re.sub(r'\x1b\[[0-9;]*m', '', line)
        bbox = draw.textbbox((0, 0), clean, font=font)
        max_width = max(max_width, bbox[2] - bbox[0])

    img_w = max(600, max_width + padding_x * 2 + 40)
    img_h = title_height + padding_y * 2 + len(lines) * line_height + 10

    img = Image.new('RGB', (img_w, img_h), bg_color)
    draw = ImageDraw.Draw(img)

    # Title bar
    draw.rectangle([(0, 0), (img_w, title_height)], fill=(50, 50, 50))
    draw.text((10, 6), f"  {title}", fill=(180, 180, 180), font=font)

    # Render lines
    y = title_height + padding_y
    for line in lines:
        # Parse simple ANSI color codes
        clean = re.sub(r'\x1b\[[0-9;]*m', '', line)
        color = fg_color
        if '\x1b[1;36m' in line:
            color = cyan
        elif '\x1b[1;32m' in line:
            color = green
        draw.text((padding_x, y), clean, fill=color, font=font)
        y += line_height

    img.save(output_path)


def main():
    for mode, cmd_prefix, output_dir in [
        ("interpreter", "run", OUTPUT_DIR_INT),
        ("LLVM", "llvm-run", OUTPUT_DIR_LLVM),
    ]:
        print(f"Generating {mode} test screenshots ({len(TESTS)} tests)...")
        for name, info in sorted(TESTS.items()):
            desc = info.get("desc", "")
            output, error = run_test(name, info, cmd_prefix)
            content = f"Error: {error}" if error else output

            lines = []
            lines.append(f"\033[1;36m--- {name} - {desc}\033[0m")
            cmd = f"$ minic {cmd_prefix} {name}.txt"
            lines.append(f"\033[1;32m{cmd}\033[0m")
            if content:
                lines.extend(content.split('\n'))

            png_path = output_dir / f"{name}.png"
            title = f"{mode}: {name} - {desc}"
            render_terminal_image(lines, str(png_path), title)

            status = "FAIL" if error else "PASS"
            print(f"  {status}  {name:12s}  {desc:20s}  -> {png_path.name}")

    print("\nDone!")


if __name__ == "__main__":
    main()
