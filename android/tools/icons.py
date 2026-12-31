#!/usr/bin/env python3
"""Draws the app's icons as Android vector files: Phosphor shapes (the same set the desktop
Fireside uses) and the cut gem from the desktop app's icon. Needs fontTools."""
import glob, os, re
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "../app/src/main/res/drawable")
KIT = sorted(glob.glob(os.path.expanduser("~/.cargo/registry/src/*/egui-phosphor-0.15.0")))[-1]

REGULAR = """HOUSE FILM_STRIP MUSIC_NOTES TELEVISION_SIMPLE GEAR_SIX PLAY PAUSE X CARET_DOWN CARET_RIGHT ARROW_LEFT
DOTS_THREE_VERTICAL PLUS CHECK TRASH HEART MOON QUEUE LIST_PLUS PLAYLIST MAGNIFYING_GLASS DOTS_SIX_VERTICAL SHARE_NETWORK
WARNING_CIRCLE WIFI_SLASH PALETTE CAR GAUGE INFO LINK_SIMPLE SUBTITLES SPEAKER_HIGH WAVEFORM CORNERS_OUT CORNERS_IN LOCK_SIMPLE
LOCK_SIMPLE_OPEN DEVICE_ROTATE PICTURE_IN_PICTURE HEADPHONES SUN SLIDERS_HORIZONTAL FOLDER VINYL_RECORD USER SORT_ASCENDING
PENCIL_SIMPLE FILE_PLUS ARROWS_CLOCKWISE ARROW_CLOCKWISE ARROW_COUNTER_CLOCKWISE SHUFFLE REPEAT REPEAT_ONCE FIRE SKIP_BACK
SKIP_FORWARD STOP CAMERA SCREENCAST DEVICE_MOBILE STAR EYE_SLASH FOLDER_PLUS IMAGE""".split()
FILL = "HOUSE FILM_STRIP MUSIC_NOTES TELEVISION_SIMPLE PLAY PAUSE HEART MOON SKIP_FORWARD SKIP_BACK STOP FIRE STAR FOLDER".split()

VECTOR = """<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="{size}dp" android:height="{size}dp" android:viewportWidth="{box}" android:viewportHeight="{box}">
{body}
</vector>
"""

def save(name, size, box, body):
    with open(os.path.join(OUT, name + ".xml"), "w") as f:
        f.write(VECTOR.format(size=size, box=box, body=body))

def path(d, color, indent="    "):
    return f'{indent}<path android:fillColor="{color}" android:pathData="{d}" />'

codes = dict(re.findall(r'pub const (\w+): &str = "\\u\{(\w+)\}"', open(KIT + "/src/variants/codepoints.rs").read()))
os.makedirs(OUT, exist_ok=True)
for font, names, tail in [("Phosphor.ttf", REGULAR, ""), ("Phosphor-Fill.ttf", FILL, "_fill")]:
    t = TTFont(f"{KIT}/res/{font}")
    glyphs, cmap, top = t.getGlyphSet(), t.getBestCmap(), t["hhea"].ascent
    for n in names:
        g = cmap[int(codes[n], 16)]
        pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.0f}")
        # Fonts measure up from the baseline, screens down from the top.
        glyphs[g].draw(TransformPen(pen, (1, 0, 0, -1, (1024 - glyphs[g].width) / 2, top)))
        save("ph_" + n.lower() + tail, 24, 1024, path(pen.getCommands(), "#FFFFFFFF"))

svg = open(os.path.join(HERE, "../../data/io.github.webhookstudios.Fireside.svg")).read()
# The faces of the gem: every path after the green plate, with its own color.
faces = re.findall(r'<path d="(M[^"]+)" fill="(#[0-9A-F]{6})"', svg)
assert len(faces) == 11, "the desktop icon is no longer the cut gem"
CX, CY = 512, 507  # the middle of the gem
# One color only: lighter and darker faces become more and less see-through.
SOLID = {"#FBF8F0": "FF", "#C4DFD7": "D9", "#8FC1B6": "B3", "#5BA598": "80", "#EBCB8C": "F2", "#E0B86A": "CC", "#C79A4C": "99", "#12332F": "66"}

def group(scale, middle, body):
    return (f'    <group android:scaleX="{scale}" android:scaleY="{scale}" android:translateX="{middle - CX * scale:.3f}" '
            f'android:translateY="{middle - CY * scale:.3f}">\n{body}\n    </group>')

gem = lambda color: "\n".join(path(d, color(c), " " * 8) for d, c in faces)
mono = gem(lambda c: f"#{SOLID[c]}FFFFFF")
save("ic_launcher_foreground", 108, 108, group(0.079, 54, gem(lambda c: c)))
save("ic_launcher_mono", 108, 108, group(0.079, 54, mono))
save("ic_fireside", 24, 24, group(0.0315, 12, mono))
with open(os.path.join(OUT, "ic_launcher_background.xml"), "w") as f:
    f.write("""<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android">
    <gradient android:angle="270" android:startColor="@color/icon_top" android:endColor="@color/icon_bottom" />
</shape>
""")
print(len(os.listdir(OUT)), "drawables")
