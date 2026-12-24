import ctypes, time, os, json
from PIL import ImageGrab, Image

u32 = ctypes.windll.user32
u32.SetProcessDPIAware()
D = r'C:\Users\samot\AppData\Local\hermes\cache\scratch\tbshoot'

class RECT(ctypes.Structure):
    _fields_ = [('l', ctypes.c_long), ('t', ctypes.c_long), ('r', ctypes.c_long), ('b', ctypes.c_long)]

def wrect(cls):
    h = u32.FindWindowW(cls, None)
    if not h: return None
    r = RECT(); u32.GetWindowRect(h, ctypes.byref(r))
    if u32.IsWindowVisible(h) and r.l > -50:
        return (r.l, r.t, r.r, r.b)
    return None

def click(x, y, right=False):
    u32.SetCursorPos(x, y); time.sleep(0.12)
    if right:
        u32.mouse_event(0x0008, 0, 0, 0, 0); u32.mouse_event(0x0010, 0, 0, 0, 0)
    else:
        u32.mouse_event(0x0002, 0, 0, 0, 0); u32.mouse_event(0x0004, 0, 0, 0, 0)
    time.sleep(0.12)

def esc():
    u32.keybd_event(0x1B, 0, 0, 0); u32.keybd_event(0x1B, 0, 2, 0); time.sleep(0.35)

def grab(bbox):
    return ImageGrab.grab(bbox=bbox, all_screens=False)

def viz_energy(img, pl, pt, pb):
    # count lit (colored, bright) pixels in the visualizer slot
    viz = img.crop((pl + 38, pt + 5, pl + 38 + 43, pb - 5))
    px = viz.load()
    n = 0
    for y in range(viz.height):
        for x in range(viz.width):
            r, g, b = px[x, y][:3]
            if max(r, g, b) > 70 and (max(r, g, b) - min(r, g, b)) > 40:
                n += 1
    return n

pill = wrect('TaskbarMediaPill')
pl, pt, pr, pb = pill
cy = (pt + pb) // 2
vol = (pr - 27 + 13, cy)
viz = (pl + 38 + 21, cy)
TASKBAR_TOP = 1040
print('pill', pill)

esc(); esc()

# --- mixer flyout: click volume, move cursor AWAY, capture ---
click(*vol)
u32.SetCursorPos(1250, 700)
time.sleep(0.7)
f = wrect('TaskbarMediaFlyout')
fl, ft, fr, fb = f
print('flyout', f)
bbox = (pl - 14, ft - 16, max(pr, fr) + 14, 1080)
grab(bbox).save(D + r'\d-mixer.png')
json.dump({'flyout': f, 'pill': pill}, open(D + r'\d-mixer.json', 'w'))
esc()

# --- context menu ---
m = None
for attempt in range(4):
    click((pl + pr) // 2, cy, right=True)
    for _ in range(20):
        time.sleep(0.1)
        m = wrect('TaskbarMediaMenu')
        if m: break
    if m: break
    esc()
u32.SetCursorPos(1250, 700)
time.sleep(0.3)
print('menu', m)
ml, mt, mr, mb = m
bbox = (pl - 14, mt - 14, max(pr, mr) + 14, 1080)
grab(bbox).save(D + r'\d-menu.png')
json.dump({'menu': m, 'pill': pill}, open(D + r'\d-menu.json', 'w'))
esc()

# --- visualizer styles: 6 frames each, pick energetic later ---
# current style is 'mirror'; click1->WAVE click2->BARS click3->SEGMENTS click4->MIRROR
styles = ['wave', 'bars', 'segments', 'mirror']
for si, style in enumerate(styles):
    click(*viz)
    u32.SetCursorPos(1250, 700)
    for k in range(6):
        time.sleep(0.42)
        img = grab((pl - 8, TASKBAR_TOP - 2, pr + 8, 1080))
        img.save(D + rf'\d-viz-{style}-{k}.png')
        print(style, k, viz_energy(img, pl, TASKBAR_TOP, 1080))

# --- pill close-up ---
grab((pl - 10, TASKBAR_TOP - 2, pr + 10, 1080)).save(D + r'\d-pill.png')
print('done')
