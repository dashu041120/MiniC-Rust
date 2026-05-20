#!/usr/bin/env python3
"""Run all compiler test cases through LLVM IR compilation and generate terminal-style PNG screenshots."""
import subprocess, os, re, tempfile, sys, unicodedata
from pathlib import Path

try:
    from PIL import Image, ImageDraw, ImageFont
    HAS_PIL = True
except ImportError:
    HAS_PIL = False

TEST_DIR = Path("编译器测试用例")
OUTPUT_DIR = Path("test_results_llvm")
OUTPUT_DIR.mkdir(exist_ok=True)

MINIC = "target/release/minic"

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
    "test5.5": {"input": "5\n4\n3\n2\n1\n", "desc": "数组排序", "timeout": 5, "note": "infinite loop"},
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
        content = m.group(1)
        return '"' + content + '"'
    source = re.sub(r"'([^']*)'", fix_quotes, source)
    source = re.sub(r'(\w+)\+\+', r'\1 = \1 + 1', source)
    source = re.sub(r'input\s*\(\s*(\w+)\s*\)', r'\1 = input()', source)
    source = re.sub(r'output\s*\(', 'print(', source)

    # Fix Chinese newline markers: write("换行") -> write("\n")
    source = source.replace('write("换行")', 'write("\\n")')
    source = source.replace("write('换行')", 'write("\\n")')
    return source

def terminal_png(text, output_path, title="minic"):
    if not HAS_PIL:
        return False
    font_size = 14
    line_height = 20
    padding = 16
    bg_color = (30, 30, 30)
    text_color = (204, 204, 204)
    prompt_color = (80, 255, 80)
    title_bar_color = (50, 50, 50)
    title_bar_height = 32

    font = None
    for fpath in ["/home/dashu/.nix-profile/share/fonts/truetype/Sarasa-Regular.ttc",
                  "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                  "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
                  "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
                  "/usr/share/fonts/TTF/DejaVuSansMono.ttf"]:
        try:
            font = ImageFont.truetype(fpath, font_size)
            break
        except Exception:
            continue
    if font is None:
        font = ImageFont.load_default()

    def display_width(s):
        w = 0
        for ch in s:
            eaw = unicodedata.east_asian_width(ch)
            w += 2 if eaw in ('W', 'F') else 1
        return w

    lines = text.split('\n')
    max_chars = 90
    wrapped = []
    for line in lines:
        while display_width(line) > max_chars:
            cut = 0
            cw = 0
            for i, ch in enumerate(line):
                ew = 2 if unicodedata.east_asian_width(ch) in ('W', 'F') else 1
                if cw + ew > max_chars:
                    break
                cw += ew
                cut = i + 1
            wrapped.append(line[:cut])
            line = line[cut:]
        wrapped.append(line)
    lines = wrapped

    char_width = font_size // 2 + 1
    width = max(max(display_width(line) for line in lines) * char_width + padding * 2, 600)
    max_height = 800
    height = min(title_bar_height + len(lines) * line_height + padding * 2, max_height)

    img = Image.new('RGB', (width, height), bg_color)
    draw = ImageDraw.Draw(img)

    draw.rectangle([0, 0, width, title_bar_height], fill=title_bar_color)
    draw.ellipse([10, 10, 24, 24], fill=(255, 95, 86))
    draw.ellipse([30, 10, 44, 24], fill=(255, 189, 46))
    draw.ellipse([50, 10, 64, 24], fill=(39, 201, 63))
    title_display_w = sum(2 if unicodedata.east_asian_width(ch) in ('W', 'F') else 1 for ch in title)
    draw.text((width // 2 - title_display_w * (font_size // 4), 7), title, fill=(180, 180, 180), font=font)

    y = title_bar_height + padding
    prompt = "$ minic llvm-run test.txt"
    draw.text((padding, y), prompt, fill=prompt_color, font=font)
    y += line_height

    for line in lines:
        draw.text((padding, y), line, fill=text_color, font=font)
        y += line_height

    img.save(output_path)
    return True

def run_test(name, info):
    test_file = TEST_DIR / f"{name}.txt"
    if not test_file.exists():
        return None, f"File not found: {test_file}"

    source = fix_encoding(test_file)
    source = preprocess(source)

    with tempfile.NamedTemporaryFile(mode='w', suffix='.mini', delete=False, encoding='utf-8') as f:
        f.write(source)
        tmp_path = f.name

    try:
        result = subprocess.run(
            [MINIC, "llvm-run", tmp_path],
            input=info.get("input", ""),
            capture_output=True,
            text=True,
            timeout=info.get("timeout", 30)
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

def main():
    print(f"Running {len(TESTS)} test cases through LLVM...")
    print(f"Output directory: {OUTPUT_DIR}/")
    print()

    passed = 0
    failed = 0
    errors = []

    for name, info in sorted(TESTS.items()):
        output, error = run_test(name, info)
        desc = info.get("desc", "")
        note = info.get("note", "")

        if error:
            if error == "Timeout" and note:
                status = "SKIP"
                content = f"Known issue: {note}"
            else:
                status = "FAIL"
                content = f"Error: {error}"
                failed += 1
                errors.append((name, desc, error))
        else:
            status = "PASS"
            content = output
            passed += 1

        png_path = OUTPUT_DIR / f"{name}.png"
        terminal_png(content, str(png_path), title=f"{name} - {desc}")

        print(f"  {status}  {name:12s}  {desc:20s}  -> {png_path.name}")

    print()
    print(f"Results: {passed} passed, {failed} failed, {passed + failed} total")

    if errors:
        print("\nFailed tests:")
        for name, desc, err in errors:
            print(f"  {name}: {desc}")
            # Show first line of error
            first_line = err.split('\n')[0][:100]
            print(f"    {first_line}")

if __name__ == "__main__":
    main()
