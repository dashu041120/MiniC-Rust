#!/usr/bin/env python3
"""Replace images inside .docx (disguised as .doc) files with new screenshots."""
import os, shutil, tempfile, zipfile, re
from pathlib import Path
from PIL import Image

REPORT_DIR = Path("report/测试文件")
INTERP_DIR = REPORT_DIR / "解释器"
LLVM_DIR = REPORT_DIR / "LLVM"
SCREENSHOTS_INT = Path("test_results")
SCREENSHOTS_LLVM = Path("test_results_llvm")


def get_image_size_emu(png_path):
    """Get image dimensions in EMU (English Metric Units) for docx."""
    img = Image.open(png_path)
    w, h = img.size
    # EMU = pixels * 914400 / 96 (assuming 96 DPI for screen)
    emu_x = int(w * 914400 / 96)
    emu_y = int(h * 914400 / 96)
    return emu_x, emu_y


def replace_image_in_docx(docx_path, new_png_path):
    """Replace the image inside a .docx file with a new PNG."""
    with tempfile.TemporaryDirectory() as tmpdir:
        tmpdir = Path(tmpdir)

        # Copy .doc to .docx for processing
        tmp_docx = tmpdir / "temp.docx"
        shutil.copy2(docx_path, tmp_docx)

        # Unzip
        extract_dir = tmpdir / "extracted"
        with zipfile.ZipFile(tmp_docx, 'r') as zf:
            zf.extractall(extract_dir)

        # Find and replace image1.png
        media_dir = extract_dir / "word" / "media"
        if not media_dir.exists():
            print(f"  Warning: no word/media/ in {docx_path.name}")
            return False

        # Find the main image file
        image_files = list(media_dir.glob("image*"))
        if not image_files:
            print(f"  Warning: no image files in {docx_path.name}")
            return False

        main_image = image_files[0]  # Usually image1.png

        # Copy new screenshot over the old image
        shutil.copy2(new_png_path, main_image)

        # Update image dimensions in document.xml
        doc_xml = extract_dir / "word" / "document.xml"
        if doc_xml.exists():
            content = doc_xml.read_text(encoding='utf-8')
            emu_x, emu_y = get_image_size_emu(new_png_path)

            # Replace cx and cy values in the document
            # Pattern: cx="..." cy="..." in wp:extent elements
            content = re.sub(
                r'(cx=")\d+(")',
                f'\\g<1>{emu_x}\\2',
                content
            )
            content = re.sub(
                r'(cy=")\d+(")',
                f'\\g<1>{emu_y}\\2',
                content
            )
            doc_xml.write_text(content, encoding='utf-8')

        # Re-zip as .doc (same extension as original)
        with zipfile.ZipFile(tmp_docx, 'w', zipfile.ZIP_DEFLATED) as zf:
            for root, dirs, files in os.walk(extract_dir):
                for file in files:
                    file_path = Path(root) / file
                    arcname = file_path.relative_to(extract_dir)
                    zf.write(file_path, arcname)

        # Overwrite original
        shutil.copy2(tmp_docx, docx_path)

    return True


def main():
    count = 0

    # Process interpreter screenshots
    print("Replacing interpreter .doc images...")
    for doc_file in sorted(INTERP_DIR.glob("*.doc")):
        name = doc_file.stem  # e.g. "test0.1"
        screenshot = SCREENSHOTS_INT / f"{name}.png"
        if screenshot.exists():
            if replace_image_in_docx(doc_file, screenshot):
                count += 1
                print(f"  OK   {name}.doc")
        else:
            print(f"  MISS {name}.doc (no screenshot)")

    # Process LLVM screenshots
    print("\nReplacing LLVM .doc images...")
    for doc_file in sorted(LLVM_DIR.glob("*.doc")):
        name = doc_file.stem
        screenshot = SCREENSHOTS_LLVM / f"{name}.png"
        if screenshot.exists():
            if replace_image_in_docx(doc_file, screenshot):
                count += 1
                print(f"  OK   {name}.doc")
        else:
            print(f"  MISS {name}.doc (no screenshot)")

    print(f"\nDone! Updated {count} .doc files.")


if __name__ == "__main__":
    main()
