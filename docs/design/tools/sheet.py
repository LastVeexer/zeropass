import sys, pathlib
from PIL import Image, ImageDraw, ImageFont
src = pathlib.Path(sys.argv[1]); dst = sys.argv[2]
mob = sorted(src.glob("10*.png"))
names = [p for p in sorted(src.glob("*.png")) if p.stem not in ("00-design-system",) and not p.stem.startswith("10")]
W, H = 720, 450; cols = 4; pad = 32; lab = 36
rows = (len(names) + 2 + cols - 1) // cols

sheet = Image.new("RGB", (cols*W + (cols+1)*pad, rows*(H+lab) + (rows+1)*pad + 80), "#05080C")
d = ImageDraw.Draw(sheet)
f = ImageFont.truetype("/usr/share/fonts/opentype/inter/Inter-SemiBold.otf", 22)
ft = ImageFont.truetype("/usr/share/fonts/opentype/inter/Inter-Bold.otf", 34)
d.text((pad, 24), "ZeroPass v1.0 — UI mockups", fill="#E7EDF4", font=ft)
for i, p in enumerate(names):
    r, c = divmod(i, cols)
    x = pad + c*(W+pad); y = 80 + pad + r*(H+lab+pad)
    im = Image.open(p).convert("RGB").resize((W, H), Image.LANCZOS)
    sheet.paste(im, (x, y+lab)); d.text((x, y+4), p.stem, fill="#9BA9B9", font=f)
# mobile in remaining slots
i = len(names)
for p in mob:
    r, c = divmod(i, cols); x = pad + c*(W+pad); y = 80 + pad + r*(H+lab+pad)
    im = Image.open(p).convert("RGB"); h = H; w = int(im.width * h / im.height)
    sheet.paste(im.resize((w, h), Image.LANCZOS), (x + (W-w)//2 if len(mob)==1 else x + (W//2)*(mob.index(p)) - (W//2)*(mob.index(p)) + (W-w)//2, y+lab))
    d.text((x, y+4), p.stem, fill="#9BA9B9", font=f); i += 1
sheet.save(dst, optimize=True)
print(sheet.size)
