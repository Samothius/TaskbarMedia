import json
from PIL import Image, ImageDraw

D = r'C:\Users\samot\AppData\Local\hermes\cache\scratch\tbshoot'

def rounded_patch(src, box, radius):
    x1, y1, x2, y2 = box
    patch = src.crop((x1, y1, x2, y2)).convert('RGBA')
    w, h = patch.size
    mask = Image.new('L', (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, w - 1, h - 1], radius=radius, fill=255)
    patch.putalpha(mask)
    return patch

def compose(src, boxes, out, pad=12):
    """boxes: list of (box, radius). Paste patches on a transparent canvas."""
    X1 = min(b[0][0] for b in boxes) - pad; Y1 = min(b[0][1] for b in boxes) - pad
    X2 = max(b[0][2] for b in boxes) + pad; Y2 = max(b[0][3] for b in boxes) + pad
    canvas = Image.new('RGBA', (X2 - X1, Y2 - Y1), (0, 0, 0, 0))
    for box, radius in boxes:
        patch = rounded_patch(src, box, radius)
        canvas.alpha_composite(patch, (box[0] - X1, box[1] - Y1))
    canvas.save(out)
    print(out, canvas.size)

mix = json.load(open(D + r'\d-mixer.json'))
fl, ft, fr, fb = mix['flyout']
pl, pt, pr, pb = mix['pill']

# --- mixer: flyout panel + pill ---
src = Image.open(D + r'\d-mixer.png')
ox, oy = pl - 14, ft - 16
compose(src,
        [((fl - ox, ft - oy, fr - ox, fb - oy), 8),
         ((pl - ox, pt - oy, pr - ox, pb - oy), 10)],
        D + r'\q-mixer.png')

# --- menu: menu panel + pill ---
men = json.load(open(D + r'\d-menu.json'))
ml, mt, mr, mb = men['menu']
src = Image.open(D + r'\d-menu.png')
ox, oy = pl - 14, mt - 14
compose(src,
        [((ml - ox, mt - oy, mr - ox, mb - oy), 8),
         ((pl - ox, pt - oy, pr - ox, pb - oy), 10)],
        D + r'\q-menu.png')

# --- viz pills (relabel by verified capture order) ---
# capture4 viz clicks, file slot -> true style:
#   slot 'wave'(click1)=SEGMENTS, 'bars'(click2)=MIRROR, 'segments'(click3)=WAVE, 'mirror'(click4)=BARS
slot_to_style = {'wave': 'segments', 'bars': 'mirror', 'segments': 'wave', 'mirror': 'bars'}

def energy(img):
    viz = img.crop((46, 11, 46 + 43, 33))
    px = viz.load(); n = 0
    for y in range(viz.height):
        for x in range(viz.width):
            p = px[x, y][:3]
            if max(p) > 70 and max(p) - min(p) > 40: n += 1
    return n

for slot, style in slot_to_style.items():
    scores = [(energy(Image.open(rf'{D}\d-viz-{slot}-{k}.png')), k) for k in range(6)]
    e, k = max(scores)
    src = Image.open(rf'{D}\d-viz-{slot}-{k}.png')
    pill_box = (8, 6, 8 + (pr - pl), 6 + (pb - pt))  # origin (pl-8, 1038)
    compose(src, [(pill_box, 10)], rf'{D}\q-viz-{style}.png', pad=6)
    print(style, '<- slot', slot, 'frame', k, 'energy', e)

# --- plain pill ---
src = Image.open(D + r'\d-pill.png')
pill_box = (10, 6, 10 + (pr - pl), 6 + (pb - pt))  # origin (pl-10, 1038)
compose(src, [(pill_box, 10)], D + r'\q-pill.png', pad=6)
print('done')
