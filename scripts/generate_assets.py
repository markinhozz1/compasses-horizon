"""Generate crisp 16x16 compass textures (32 needle frames each) and 256x256
rounded-square launcher icons for Nature's Compass and Explorer's Compass.
"""

from __future__ import annotations

import math
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]


def make_compass_frame(palette: dict, angle_deg: float) -> Image.Image:
    """Render a crisp 16x16 Minecraft-style compass with a directional needle."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()

    cx, cy = 7.5, 7.5
    outer_dark = palette["outer_dark"]
    outer_mid = palette["outer_mid"]
    outer_hi = palette["outer_hi"]
    rim_dark = palette["rim_dark"]
    face = palette["face"]
    face_shade = palette["face_shade"]
    cardinal = palette["cardinal"]
    needle_tip = palette["needle_tip"]
    needle_hi = palette["needle_hi"]
    needle_tail = palette["needle_tail"]
    pin = palette["pin"]

    # Base compass ring and dial face
    for y in range(16):
        for x in range(16):
            dx = x - cx
            dy = y - cy
            d = math.hypot(dx, dy)
            # Clip corners for classic 16x16 rounded compass silhouette
            if d > 6.8:
                continue
            if d >= 5.75:
                # Outer bevel shading (light from top-left)
                if dx + dy < -2.0:
                    px[x, y] = outer_hi
                elif dx + dy > 3.5:
                    px[x, y] = outer_dark
                else:
                    px[x, y] = outer_mid
            elif d >= 4.75:
                px[x, y] = rim_dark
            else:
                if dx + dy < -1.0:
                    px[x, y] = face
                else:
                    px[x, y] = face_shade

    # Subtle metallic corner rivets / lugs
    for rx, ry in [(3, 3), (12, 3), (3, 12), (12, 12)]:
        px[rx, ry] = outer_hi if rx + ry < 15 else outer_dark

    # Small cardinal tick marks
    for tx, ty in [(7, 3), (8, 3), (7, 12), (8, 12), (3, 7), (3, 8), (12, 7), (12, 8)]:
        px[tx, ty] = cardinal

    # Directional needle (angle 0 = up / -Y in 2D GUI sprite)
    rad = math.radians(angle_deg)
    sin_a = math.sin(rad)
    cos_a = -math.cos(rad)

    # Tail (opposite direction)
    for step in range(1, 5):
        t = step * 0.72
        tx = int(round(cx - sin_a * t))
        ty = int(round(cy - cos_a * t))
        if 0 <= tx < 16 and 0 <= ty < 16:
            px[tx, ty] = needle_tail

    # Tip (target direction)
    for step in range(1, 6):
        t = step * 0.78
        tx = int(round(cx + sin_a * t))
        ty = int(round(cy + cos_a * t))
        if 0 <= tx < 16 and 0 <= ty < 16:
            px[tx, ty] = needle_hi if step >= 4 else needle_tip

    # Center pivot pin
    px[7, 7] = pin
    px[8, 7] = pin
    px[7, 8] = outer_dark
    px[8, 8] = outer_dark

    return img


def make_launcher_icon(palette: dict, out_path: Path) -> None:
    """Create a polished 256x256 rounded-square launcher icon with alpha corners."""
    size = 256
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))

    # Background rounded square
    bg = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(bg)
    top = palette["bg_top"]
    bot = palette["bg_bot"]
    for y in range(size):
        t = y / (size - 1)
        r = int(top[0] * (1 - t) + bot[0] * t)
        g = int(top[1] * (1 - t) + bot[1] * t)
        b = int(top[2] * (1 - t) + bot[2] * t)
        draw.line([(0, y), (size, y)], fill=(r, g, b, 255))

    # Subtle glowing inner border
    mask = Image.new("L", (size, size), 0)
    mdraw = ImageDraw.Draw(mask)
    mdraw.rounded_rectangle([8, 8, size - 9, size - 9], radius=44, fill=255)
    img.paste(bg, (0, 0), mask)

    border_draw = ImageDraw.Draw(img)
    border_draw.rounded_rectangle(
        [10, 10, size - 11, size - 11],
        radius=42,
        outline=palette["icon_border"],
        width=6,
    )

    # Crisp scaled-up 16x16 compass centered in the icon
    sprite = make_compass_frame(palette, 38.0)
    scaled = sprite.resize((176, 176), Image.Resampling.NEAREST)
    # Soft drop shadow
    shadow = Image.new("RGBA", scaled.size, (0, 0, 0, 0))
    s_px = shadow.load()
    src_px = scaled.load()
    for y in range(scaled.height):
        for x in range(scaled.width):
            if src_px[x, y][3] > 0:
                s_px[x, y] = (0, 0, 0, 110)
    img.alpha_composite(shadow, (44, 48))
    img.alpha_composite(scaled, (40, 40))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    img.save(out_path, "PNG")


NATURES_PALETTE = {
    "outer_dark": (28, 72, 42, 255),
    "outer_mid": (58, 128, 66, 255),
    "outer_hi": (122, 206, 104, 255),
    "rim_dark": (34, 52, 34, 255),
    "face": (214, 232, 198, 255),
    "face_shade": (176, 204, 158, 255),
    "cardinal": (66, 108, 62, 255),
    "needle_tip": (212, 48, 44, 255),
    "needle_hi": (255, 108, 82, 255),
    "needle_tail": (54, 78, 56, 255),
    "pin": (244, 214, 108, 255),
    "bg_top": (22, 66, 44, 255),
    "bg_bot": (10, 32, 24, 255),
    "icon_border": (106, 210, 124, 220),
}

EXPLORERS_PALETTE = {
    "outer_dark": (78, 54, 28, 255),
    "outer_mid": (146, 108, 54, 255),
    "outer_hi": (224, 184, 102, 255),
    "rim_dark": (48, 44, 48, 255),
    "face": (228, 218, 196, 255),
    "face_shade": (192, 178, 154, 255),
    "cardinal": (104, 88, 66, 255),
    "needle_tip": (216, 122, 24, 255),
    "needle_hi": (255, 192, 64, 255),
    "needle_tail": (66, 62, 70, 255),
    "pin": (236, 230, 216, 255),
    "bg_top": (64, 46, 30, 255),
    "bg_bot": (26, 20, 18, 255),
    "icon_border": (232, 178, 82, 220),
}


def generate_mod_assets(mod_id: str, palette: dict) -> None:
    mod_dir = ROOT / "mods" / mod_id
    tex_dir = mod_dir / "assets" / mod_id / "textures" / "item"
    tex_dir.mkdir(parents=True, exist_ok=True)

    # Default sprite (pointing up-right for iconic item preview)
    base = make_compass_frame(palette, 32.0)
    base.save(tex_dir / f"{mod_id}.png", "PNG")

    # 32 directional frames (00..31)
    for i in range(32):
        angle = (i / 32.0) * 360.0
        frame = make_compass_frame(palette, angle)
        frame.save(tex_dir / f"{mod_id}_{i:02d}.png", "PNG")

    # Launcher icon
    make_launcher_icon(palette, mod_dir / "icon.png")
    print(f"Generated 33 sprites + icon.png for {mod_id}")


if __name__ == "__main__":
    generate_mod_assets("natures_compass", NATURES_PALETTE)
    generate_mod_assets("explorers_compass", EXPLORERS_PALETTE)
