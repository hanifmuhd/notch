"""Draws the installer pictures from the ring icon: the welcome/finish side picture (164x314) and
the top banner (150x57), as 24-bit BMPs, which is what NSIS takes.

Usage: python3 tools/make_installer_art.py   (from the repo root)
"""
from PIL import Image, ImageDraw, ImageFont

from make_icon import draw

BG = (0x12, 0x12, 0x14)  # the icon's own background, so the mark sits on it without an edge
TEXT = (0xF3, 0xF1, 0xEE)
FONT = "src/fonts/Manrope-var.woff2"
OUT = "src-tauri/icons/"


def mark(size):
    return draw(False).resize((size, size), Image.LANCZOS)


def sidebar():
    img = Image.new("RGB", (164, 314), BG)
    m = mark(112)
    img.paste(m, ((164 - 112) // 2, 78), m)
    font = ImageFont.truetype(FONT, 17)
    font.set_variation_by_name("SemiBold")
    d = ImageDraw.Draw(img)
    d.text((82, 214), "Claude Notch", font=font, fill=TEXT, anchor="mm")
    return img


def header():
    img = Image.new("RGB", (150, 57), (255, 255, 255))
    m = mark(41)
    img.paste(m, (150 - 41 - 8, 8), m)
    return img


if __name__ == "__main__":
    sidebar().save(OUT + "installer-sidebar.bmp")
    header().save(OUT + "installer-header.bmp")
