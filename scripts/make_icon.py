"""生成应用图标：深色液态玻璃圆角底 + 青蓝色脉冲波形 + 红点高光。"""
from PIL import Image, ImageDraw, ImageFilter
import math, os

S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

# 背景圆角方块（深空蓝渐变）
pad = 64
radius = 200
bg = Image.new("RGBA", (S, S), (0, 0, 0, 0))
bd = ImageDraw.Draw(bg)
top = (16, 20, 34)
bottom = (6, 9, 18)
for y in range(pad, S - pad):
    t = (y - pad) / (S - 2 * pad)
    c = tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3))
    bd.line([(pad, y), (S - pad, y)], fill=c + (255,))
mask = Image.new("L", (S, S), 0)
md = ImageDraw.Draw(mask)
md.rounded_rectangle([pad, pad, S - pad, S - pad], radius=radius, fill=255)
img.paste(bg, (0, 0), mask)
d = ImageDraw.Draw(img)

# 玻璃高光（顶部弧形）
glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
gd = ImageDraw.Draw(glow)
gd.rounded_rectangle([pad + 6, pad + 6, S - pad - 6, S - pad - 6], radius=radius - 6, outline=(120, 200, 255, 40), width=6)
gd.ellipse([pad + 40, pad - 220, S - pad - 40, pad + 340], fill=(120, 190, 255, 26))
glow = glow.filter(ImageFilter.GaussianBlur(60))
img.alpha_composite(glow)
d = ImageDraw.Draw(img)

# 脉冲波形
cx0, cx1 = 210, 814
cy = 560
points = []
for i in range(0, 2001):
    x = cx0 + (cx1 - cx0) * i / 2000
    p = (x - cx0) / (cx1 - cx0)
    base = 0.0
    if 0.18 < p < 0.30:
        base = math.sin((p - 0.18) / 0.12 * math.pi) * 46
    elif 0.30 <= p < 0.40:
        base = -math.sin((p - 0.30) / 0.10 * math.pi) * 120
    elif 0.40 <= p < 0.52:
        base = math.sin((p - 0.40) / 0.12 * math.pi) * 250
    elif 0.52 <= p < 0.64:
        base = -math.sin((p - 0.52) / 0.12 * math.pi) * 70
    elif 0.78 < p < 0.90:
        base = math.sin((p - 0.78) / 0.12 * math.pi) * 30
    points.append((x, cy - base))

# 外发光
glow2 = Image.new("RGBA", (S, S), (0, 0, 0, 0))
gd2 = ImageDraw.Draw(glow2)
gd2.line(points, fill=(34, 211, 238, 150), width=26, joint="curve")
glow2 = glow2.filter(ImageFilter.GaussianBlur(34))
img.alpha_composite(glow2)

d.line(points, fill=(160, 245, 255, 255), width=12, joint="curve")

# 峰值红点
peak = max(points, key=lambda xy: -xy[1])
r = 30
d.ellipse([peak[0] - r, peak[1] - r, peak[0] + r, peak[1] + r], fill=(255, 84, 112, 255))
halo = Image.new("RGBA", (S, S), (0, 0, 0, 0))
hd = ImageDraw.Draw(halo)
hd.ellipse([peak[0] - 90, peak[1] - 90, peak[0] + 90, peak[1] + 90], fill=(255, 84, 112, 70))
halo = halo.filter(ImageFilter.GaussianBlur(40))
img.alpha_composite(halo)
d.ellipse([peak[0] - r, peak[1] - r, peak[0] + r, peak[1] + r], fill=(255, 240, 244, 255))

# 底部三根渐强柱（热度）
bars = [(300, 760, 900), (388, 700, 960), (476, 640, 1020)]
for x, y, bottom_y in bars:
    color = (34, 211, 238, 60)
    d.rounded_rectangle([x, y, x + 56, bottom_y], radius=28, fill=color)
d.rounded_rectangle([620, 660, 676, 1020], radius=28, fill=(139, 92, 246, 50))

out = os.path.join(os.path.dirname(__file__), "..", "assets", "icon.png")
img.save(out)
print("saved", os.path.abspath(out))

icons_dir = os.path.join(os.path.dirname(__file__), "..", "src-tauri", "icons")
os.makedirs(icons_dir, exist_ok=True)
for size, name in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (512, "icon.png"), (1024, "icon-1024.png")]:
    img.resize((size, size), Image.LANCZOS).save(os.path.join(icons_dir, name))
img.resize((256, 256), Image.LANCZOS).save(
    os.path.join(icons_dir, "icon.ico"),
    sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
)
print("icons written")
