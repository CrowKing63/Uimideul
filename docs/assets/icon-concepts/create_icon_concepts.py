# create_icon_concepts.py - Uimideul app icon concept board (Pillow)
# 10 concepts: 512 masters (zero padding, over-rendered at 1024) + comparison board
import os
from PIL import Image, ImageDraw, ImageFont

OUT = os.path.dirname(os.path.abspath(__file__))

# palette (tokens from docs/design-popup-card.md)
VIOLET = (124, 58, 237, 255)       # ACCENT
LAVENDER = (196, 181, 253, 255)    # example accent bar
WHITE = (255, 255, 255, 255)
LINE_SOFT = (221, 214, 236, 255)

EUI = "\uc758"          # syllable from the brand name, first char (U+C758)
EUMI = "\uc758\ubbF8"   # first two syllables of the brand name (미 = U+BBF8)

F_KR_BOLD = "C:/Windows/Fonts/malgunbd.ttf"
F_NUM_BOLD = "C:/Windows/Fonts/segoeuib.ttf"


def font_kr(size):
    return ImageFont.truetype(F_KR_BOLD, int(size))


def font_num(size):
    return ImageFont.truetype(F_NUM_BOLD, int(size))


def rr(d, box, radius, fill):
    d.rounded_rectangle(box, radius=radius, fill=fill)


def squircle(d, S, color):
    rr(d, (0, 0, S - 1, S - 1), int(0.24 * S), color)


def line_cap(d, x1, y1, x2, y2, w, color):
    d.line([(x1, y1), (x2, y2)], fill=color, width=w, joint="curve")
    r = w / 2.0
    d.ellipse((x1 - r, y1 - r, x1 + r, y1 + r), fill=color)
    d.ellipse((x2 - r, y2 - r, x2 + r, y2 + r), fill=color)


# --- concept 1: eui initial on violet ---
def c1(d, S):
    squircle(d, S, VIOLET)
    f = font_kr(S * 0.60)
    d.text((S / 2.0, S / 2.0 + S * 0.02), EUI, font=f, fill=WHITE, anchor="mm")


# --- concept 2: mini popup card (pill + meaning lines + synonym chips) ---
def c2(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    rr(d, (128 * u, 112 * u, 384 * u, 378 * u), 36 * u, WHITE)
    rr(d, (156 * u, 148 * u, 276 * u, 186 * u), 19 * u, LAVENDER)
    rr(d, (156 * u, 212 * u, 356 * u, 236 * u), 12 * u, LINE_SOFT)
    rr(d, (156 * u, 248 * u, 320 * u, 272 * u), 12 * u, LINE_SOFT)
    rr(d, (156 * u, 302 * u, 246 * u, 340 * u), 19 * u, LAVENDER)
    rr(d, (258 * u, 302 * u, 356 * u, 340 * u), 19 * u, LAVENDER)


# --- concept 3: open book ---
def c3(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    cx = 256 * u
    gap = 9 * u
    d.polygon([(106 * u, 172 * u), (cx - gap, 192 * u), (cx - gap, 360 * u), (106 * u, 340 * u)], fill=WHITE)
    d.polygon([(406 * u, 172 * u), (cx + gap, 192 * u), (cx + gap, 360 * u), (406 * u, 340 * u)], fill=WHITE)


# --- concept 4: magnifier over abstract text lines ---
def c4(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    d.ellipse((110 * u, 105 * u, 350 * u, 345 * u), outline=WHITE, width=int(34 * u))
    line_cap(d, 315 * u, 310 * u, 402 * u, 398 * u, int(34 * u), WHITE)
    line_cap(d, 168 * u, 205 * u, 292 * u, 205 * u, int(20 * u), WHITE)
    line_cap(d, 168 * u, 247 * u, 262 * u, 247 * u, int(20 * u), WHITE)


# --- concept 5: eumi wordmark ---
def c5(d, S):
    squircle(d, S, VIOLET)
    f = font_kr(S * 0.42)
    d.text((S / 2.0, S / 2.0 + S * 0.02), EUMI, font=f, fill=WHITE, anchor="mm")


# --- concept 6: four-point sparkle (essence of meaning) ---
def c6(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    cx = 256 * u
    cy = 250 * u
    d.polygon([
        (cx, 138 * u), (298 * u, 210 * u), (370 * u, 250 * u), (298 * u, 290 * u),
        (cx, 362 * u), (214 * u, 290 * u), (142 * u, 250 * u), (214 * u, 210 * u),
    ], fill=WHITE)
    d.ellipse((366 * u, 158 * u, 404 * u, 196 * u), fill=LAVENDER)


# --- concept 7: speech bubble with eui initial (definition) ---
def c7(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    rr(d, (116 * u, 132 * u, 396 * u, 330 * u), 48 * u, WHITE)
    d.polygon([(176 * u, 330 * u), (158 * u, 392 * u), (248 * u, 330 * u)], fill=WHITE)
    f = font_kr(S * 0.34)
    d.text((256 * u, 226 * u), EUI, font=f, fill=VIOLET, anchor="mm")


# --- concept 8: selection caret + text lines (selection -> definition) ---
def c8(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    rr(d, (116 * u, 168 * u, 396 * u, 208 * u), 20 * u, WHITE)
    rr(d, (116 * u, 236 * u, 344 * u, 276 * u), 20 * u, LINE_SOFT)
    rr(d, (116 * u, 304 * u, 284 * u, 344 * u), 20 * u, LINE_SOFT)
    d.polygon([(400 * u, 158 * u), (442 * u, 188 * u), (400 * u, 218 * u)], fill=LAVENDER)


# --- concept 9: stacked popup cards (layered card) ---
def c9(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    rr(d, (150 * u, 104 * u, 402 * u, 152 * u), 22 * u, LINE_SOFT)
    rr(d, (132 * u, 144 * u, 384 * u, 196 * u), 22 * u, LINE_SOFT)
    rr(d, (118 * u, 182 * u, 372 * u, 350 * u), 30 * u, WHITE)
    rr(d, (150 * u, 212 * u, 250 * u, 242 * u), 14 * u, LAVENDER)
    rr(d, (150 * u, 264 * u, 330 * u, 284 * u), 10 * u, LINE_SOFT)
    rr(d, (150 * u, 302 * u, 290 * u, 322 * u), 10 * u, LINE_SOFT)


# --- concept 10: synonym constellation (meaning network) ---
def c10(d, S):
    u = S / 512.0
    squircle(d, S, VIOLET)
    cx, cy = 256 * u, 256 * u
    for nx, ny in [(148 * u, 168 * u), (372 * u, 162 * u), (344 * u, 370 * u), (150 * u, 356 * u)]:
        line_cap(d, cx, cy, nx, ny, int(10 * u), LINE_SOFT)
    for nx, ny in [(148 * u, 168 * u), (372 * u, 162 * u), (344 * u, 370 * u), (150 * u, 356 * u)]:
        d.ellipse((nx - 34 * u, ny - 34 * u, nx + 34 * u, ny + 34 * u), fill=WHITE)
    d.ellipse((cx - 44 * u, cy - 44 * u, cx + 44 * u, cy + 44 * u), fill=WHITE)
    d.ellipse((cx - 18 * u, cy - 18 * u, cx + 18 * u, cy + 18 * u), fill=LAVENDER)


NAMES = ["c1-eui-initial", "c2-mini-card", "c3-open-book", "c4-magnifier", "c5-eumi-wordmark",
         "c6-sparkle", "c7-speech-bubble", "c8-selection-caret", "c9-stacked-cards", "c10-synonym-constellation"]
DRAWFNS = [c1, c2, c3, c4, c5, c6, c7, c8, c9, c10]

# --- render masters: over-render at 1024 zero padding, downsample to 512 ---
masters = []
for i in range(10):
    big = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    DRAWFNS[i](d, 1024)
    m = big.resize((512, 512), Image.LANCZOS)
    m.save(os.path.join(OUT, NAMES[i] + ".png"))
    masters.append(m)
    del big

# --- comparison board (10 columns) ---
BW, BH = 2065, 498
board = Image.new("RGB", (BW, BH), (237, 234, 244))
bg = ImageDraw.Draw(board)
TILE_LIGHT = (255, 255, 255, 255)
TILE_DARK = (30, 27, 41, 255)
LABEL_COL = (90, 87, 100, 255)

for i in range(10):
    ox = 26 + i * 205
    ccx = ox + 84

    lf = font_num(26)
    n = str(i + 1)
    bb = bg.textbbox((0, 0), n, font=lf)
    w = bb[2] - bb[0]
    bg.text((ccx - w / 2.0, 14), n, font=lf, fill=LABEL_COL)

    rr(bg, (ox, 64, ox + 168, 238), 14, TILE_LIGHT)
    s140 = masters[i].resize((140, 140), Image.LANCZOS)
    board.paste(s140, (ox + 14, 78), s140)

    rr(bg, (ox, 254, ox + 168, 428), 14, TILE_DARK)
    s140 = masters[i].resize((140, 140), Image.LANCZOS)
    board.paste(s140, (ox + 14, 268), s140)

    ty = 438
    cols = [TILE_LIGHT, TILE_DARK, TILE_LIGHT, TILE_DARK]
    for j in range(4):
        tx = ox + 2 + j * 41
        rr(bg, (tx, ty, tx + 38, ty + 38), 8, cols[j])
        if j < 2:
            s32 = masters[i].resize((32, 32), Image.LANCZOS)
            board.paste(s32, (tx + 3, ty + 3), s32)
        else:
            s16 = masters[i].resize((16, 16), Image.LANCZOS)
            board.paste(s16, (tx + 11, ty + 11), s16)

board.save(os.path.join(OUT, "board.png"))

# --- pixel probes (ground truth before vision review) ---
print("=== PROBE ===")
for i in range(10):
    m = masters[i]
    corner = m.getpixel((5, 5))
    body = m.getpixel((80, 80))
    bright = 0
    total = 0
    for py in range(106, 406):
        for px in range(106, 406):
            c = m.getpixel((px, py))
            total += 1
            if c[0] + c[1] + c[2] > 600:
                bright += 1
    print(f"{NAMES[i]}: cornerA={corner[3]} body=({body[0]},{body[1]},{body[2]}) brightCenter={bright}/{total}")

w2 = masters[1].getpixel((256, 256))
print(f"C2 card center: ({w2[0]},{w2[1]},{w2[2]})")
v3 = masters[2].getpixel((256, 270))
w3 = masters[2].getpixel((180, 255))
print(f"C3 spine gap: ({v3[0]},{v3[1]},{v3[2]}) left page: ({w3[0]},{w3[1]},{w3[2]})")
v4 = masters[3].getpixel((230, 225))
w4 = masters[3].getpixel((230, 205))
print(f"C4 lens center: ({v4[0]},{v4[1]},{v4[2]}) text line: ({w4[0]},{w4[1]},{w4[2]})")

# small-sample non-blank check on the board
print("=== BOARD SMALL SAMPLES ===")
for i in range(10):
    ox = 26 + i * 205
    p1 = board.getpixel((ox + 21, 457))
    p2 = board.getpixel((ox + 62, 457))
    print(f"col{i+1}: light32=({p1[0]},{p1[1]},{p1[2]}) dark32=({p2[0]},{p2[1]},{p2[2]})")

print("DONE")
