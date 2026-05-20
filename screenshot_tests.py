#!/usr/bin/env python3
"""Capture real terminal screenshots using xvfb + xterm + import."""
import subprocess, os, time, tempfile, re
from pathlib import Path
from PIL import Image

TEST_DIR = Path("编译器测试用例")
OUTPUT_DIR_LLVM = Path("test_results_llvm")
OUTPUT_DIR_MINI = Path("test_results")
OUTPUT_DIR_LLVM.mkdir(exist_ok=True)
OUTPUT_DIR_MINI.mkdir(exist_ok=True)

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


def run_test(name, info, cmd_prefix="llvm-run"):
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
            [MINIC, cmd_prefix, tmp_path],
            input=info.get("input", ""),
            capture_output=True, text=True,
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


def crop_content(png_path):
    """Crop to text content area with padding."""
    img = Image.open(png_path).convert('RGB')
    bg = img.getpixel((0, 0))
    # Fast bounding box: find rows/cols with non-bg pixels
    pixels = img.load()
    w, h = img.size
    min_x, min_y, max_x, max_y = w, h, 0, 0
    for y in range(h):
        for x in range(w):
            if pixels[x, y] != bg:
                min_x, min_y = min(min_x, x), min(min_y, y)
                max_x, max_y = max(max_x, x), max(max_y, y)
    if min_x >= max_x or min_y >= max_y:
        return
    pad = 16
    img.crop((
        max(0, min_x - pad), max(0, min_y - pad),
        min(w, max_x + pad), min(h, max_y + pad)
    )).save(png_path)


def capture_screenshot(display, title, bash_cmd, output_path, wait=2.0):
    """Run bash_cmd in xterm, screenshot, crop."""
    # Append sleep so xterm stays open long enough for screenshot
    full_cmd = bash_cmd + ' ; sleep 5'
    xterm = subprocess.Popen(
        ['xterm', '-title', title,
         '-fa', 'Noto Sans CJK SC', '-fs', '12',
         '-bg', '#1e1e1e', '-fg', '#cccccc',
         '-geometry', '100x30',
         '-e', 'bash', '-c', full_cmd],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        env={**os.environ, 'DISPLAY': display}
    )
    time.sleep(wait)

    r = subprocess.run(
        ['xdotool', 'search', '--name', title],
        capture_output=True, text=True,
        env={**os.environ, 'DISPLAY': display}
    )
    wids = r.stdout.strip().split('\n')
    wid = wids[0] if wids and wids[0] else None

    if wid:
        subprocess.run(
            ['import', '-window', wid, str(output_path)],
            timeout=5, env={**os.environ, 'DISPLAY': display}
        )
        crop_content(output_path)
    else:
        print(f"    Warning: no window for '{title}'")

    try:
        xterm.terminate()
        xterm.wait(timeout=2)
    except:
        xterm.kill()


def main():
    # Start persistent Xvfb
    for d in range(80, 100):
        if not os.path.exists(f"/tmp/.X{d}-lock"):
            break
    xvfb = subprocess.Popen(
        ['Xvfb', f':{d}', '-screen', '0', '1920x1080x24', '-ac'],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    display = f':{d}'
    time.sleep(0.5)

    try:
        # LLVM tests
        print(f"Capturing LLVM test screenshots ({len(TESTS)} tests)...")
        for name, info in sorted(TESTS.items()):
            desc = info.get("desc", "")
            output, error = run_test(name, info, "llvm-run")
            content = f"Error: {error}" if error else output
            # Write content to temp file, display with cat
            with tempfile.NamedTemporaryFile(mode='w', suffix='.txt', delete=False, dir='/tmp', encoding='utf-8') as f:
                f.write(content)
                content_file = f.name
            # Use double backslash so bash sees literal \033
            E = '\\033'
            bash_cmd = (
                f"echo -e '{E}[1;36m--- {name} - {desc}{E}[0m' ; "
                f"echo -e '{E}[1;32m$ minic llvm-run {name}.txt{E}[0m' ; "
                f"cat {content_file}"
            )
            png_path = OUTPUT_DIR_LLVM / f"{name}.png"
            capture_screenshot(display, f"llvm_{name}", bash_cmd, str(png_path))
            os.unlink(content_file)
            status = "FAIL" if error else "PASS"
            print(f"  {status}  {name:12s}  {desc:20s}  -> {png_path.name}")

        # minic run tests
        print(f"\nCapturing minic test screenshots ({len(TESTS)} tests)...")
        for name, info in sorted(TESTS.items()):
            desc = info.get("desc", "")
            output, error = run_test(name, info, "run")
            content = f"Error: {error}" if error else output
            with tempfile.NamedTemporaryFile(mode='w', suffix='.txt', delete=False, dir='/tmp', encoding='utf-8') as f:
                f.write(content)
                content_file = f.name
            E = '\\033'
            bash_cmd = (
                f"echo -e '{E}[1;36m--- {name} - {desc}{E}[0m' ; "
                f"echo -e '{E}[1;32m$ minic run {name}.txt{E}[0m' ; "
                f"cat {content_file}"
            )
            png_path = OUTPUT_DIR_MINI / f"{name}.png"
            capture_screenshot(display, f"mini_{name}", bash_cmd, str(png_path))
            os.unlink(content_file)
            status = "FAIL" if error else "PASS"
            print(f"  {status}  {name:12s}  {desc:20s}  -> {png_path.name}")

    finally:
        xvfb.terminate()
        xvfb.wait()

    print("\nDone!")


if __name__ == "__main__":
    main()
