import os, glob
from PIL import Image, ImageDraw, ImageFont

# reuse the exact c2 design from the concepts script
VIOLET = (124, 58, 237, 255)
LAVENDER = (196, 181, 253, 255)
WHITE = (255, 255, 255, 255)
LINE_SOFT = (221, 214, 236, 255)

def rr(d, box, radius, fill):
    d.rounded_rectangle(box, radius=radius, fill=fill)

def squircle(d, S, color):
    rr(d, (0, 0, S - 1, S - 1), int(0.24 * S), color)

def c2(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    rr(d, (128 * u, 112 * u, 384 * u, 378 * u), 36 * u, WHITE)
    rr(d, (156 * u, 148 * u, 276 * u, 186 * u), 19 * u, LAVENDER)
    rr(d, (156 * u, 212 * u, 356 * u, 236 * u), 12 * u, LINE_SOFT)
    rr(d, (156 * u, 248 * u, 320 * u, 272 * u), 12 * u, LINE_SOFT)
    rr(d, (156 * u, 302 * u, 246 * u, 340 * u), 19 * u, LAVENDER)
    rr(d, (258 * u, 302 * u, 356 * u, 340 * u), 19 * u, LAVENDER)

big = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
d = ImageDraw.Draw(big)
c2(d, 512)
small = big.resize((32, 32), Image.LANCZOS)
small.save("src/assets/tray-icon.png")

small16 = big.resize((16, 16), Image.LANCZOS)
small16.save("src/assets/tray-icon-16.png")

hex_bytes = small.tobytes().hex()
chunks = ['    "%s",' % hex_bytes[i:i+76] for i in range(0, len(hex_bytes), 76)]
body = "\n".join(chunks)
with open("src/assets/tray_icon.rs", "w", encoding="utf-8") as f:
    f.write("//! 의미들 트레이 아이콘 — c2 mini-card 컨셉(docs/design-tray-settings.md §1)\n")
    f.write("//! 정적 RGBA 바이트 (32x32, 16bit RGBA / 4096 bytes).\n")
    f.write("//! 재생성: python3 scripts/gen_tray_icon.py — 간격 있는 소스로 패치하지 말고 재생성\n\n")
    f.write("pub const ICON_RGBA_HEX: &str = concat!(\n")
    f.write(body + "\n);\n")
print("ok — 32px:", hex_bytes[:200], "...")
