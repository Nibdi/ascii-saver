"""Make the ASCII Glow icon: a big "A" turned into a grid of ASCII characters
by brightness (like the screensaver does), drawn in red with a soft glow.

Needs ImageMagick (convert). Run from anywhere: python3 assets/icon/make_icon.py
Writes asciiglow.png (512), asciiglow-256.png and asciiglow.ico next to it.
"""
import os
import subprocess
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "..", "DejaVuSansMono.ttf")
RAMP = " .:-=+*#%@"
COLOR = "#d4203f"
COLS, ROWS = 14, 10


def run(*args):
    subprocess.run(["convert", *args], check=True)


def grid(tmp):
    """Brightness of a big bold "A", shrunk to COLS x ROWS, as ramp characters."""
    txt = os.path.join(tmp, "g.txt")
    run("-size", "600x600", "xc:black", "-fill", "white", "-font", "DejaVu-Sans-Bold",
        "-pointsize", "620", "-gravity", "center", "-annotate", "+0+40", "A",
        "-blur", "0x18", "-resize", f"{COLS}x{ROWS}!", "-colorspace", "gray", "-depth", "8", txt)
    level = {}
    for line in open(txt):
        if line.startswith("#"):
            continue
        xy, rest = line.split(":", 1)
        x, y = map(int, xy.split(","))
        g = rest.split("(")[1].split(")")[0].split(",")[0]
        level[(x, y)] = float(g.rstrip("%")) / (100 if "%" in g else 255)
    return ["".join(RAMP[min(9, int(level[(x, y)] * 10))] for x in range(COLS)) for y in range(ROWS)]


def draw(lines, tmp, out):
    # Non-breaking spaces: ImageMagick drops leading normal spaces.
    text = "\n".join(l.replace(" ", " ") for l in lines).replace("%", "%%")
    fg = os.path.join(tmp, "fg.png")
    run("-size", "512x512", "xc:black", "-font", FONT, "-pointsize", "42", "-interline-spacing", "-6",
        "-fill", COLOR, "-gravity", "center", "-annotate", "+0+0", text, fg)
    # Centre what was actually drawn: text layout leaves uneven space above
    # and below the characters.
    run(fg, "-trim", "+repage", "-background", "black", "-gravity", "center", "-extent", "512x512", fg)
    run(fg, "(", "+clone", "-blur", "0x11", "-evaluate", "multiply", "1.1", ")",
        "-compose", "screen", "-composite",
        "(", "+clone", "-alpha", "off", "-fill", "black", "-colorize", "100",
        "-fill", "white", "-draw", "roundrectangle 0,0 511,511 96,96", ")",
        "-alpha", "off", "-compose", "CopyOpacity", "-composite", out)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        big = os.path.join(HERE, "asciiglow.png")
        draw(grid(tmp), tmp, big)
        run(big, "-resize", "256x256", os.path.join(HERE, "asciiglow-256.png"))
        run(big, "-define", "icon:auto-resize=256,128,64,48,32,24,16", os.path.join(HERE, "asciiglow.ico"))


if __name__ == "__main__":
    main()
