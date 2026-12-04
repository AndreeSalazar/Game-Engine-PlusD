"""Bake the Family Time HUD artwork into a local PlusD texture atlas."""

import hashlib
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageOps


def main():
    project = Path(__file__).resolve().parents[1] / "projects/Family time test"
    media = project / "Assets/Source/UnityRecovered/Media"
    destination = project / "Assets/Imported/UI"
    container = "sharedassets0.assets"
    sprites = media / "Sprite" / container
    font_path = media / "Font" / container / "533-NeutonCursive-Regular.ttf"
    frame = Image.open(sprites / "543-frame01_0.png").convert("RGBA")
    food = Image.open(sprites / "569-status_hungry.png").convert("RGBA")
    food = ImageOps.contain(food.crop(food.getbbox()), (58, 58), Image.Resampling.LANCZOS)
    fonts = {size: ImageFont.truetype(str(font_path), size) for size in (42, 48, 57)}

    # The tile indices and dimensions are the contract used by plusd-ui.
    width, height = 256, 96
    atlas = Image.new("RGBA", (width * 4, height * 5))
    labels = []

    def put(tile, label):
        index = len(labels)
        atlas.paste(tile, ((index % 4) * width, (index // 4) * height))
        labels.append(label)

    def text(tile, position, label, size, color="white", anchor="mm"):
        ImageDraw.Draw(tile).text(position, label, font=fonts[size], fill=color,
                                 anchor=anchor, stroke_width=1, stroke_fill=(28, 34, 30, 210))

    def panel():
        tile = Image.new("RGBA", (width, height))
        ImageDraw.Draw(tile).rounded_rectangle((23, 18, 232, 77), radius=13, fill=(30, 34, 26, 138))
        source = (0, 44, 84, 128)
        for y, (top, bottom) in enumerate(zip((4, 31, 65), (31, 65, 92))):
            for x, (left, right) in enumerate(zip((6, 48, 208), (48, 208, 250))):
                piece = frame.crop((source[x], source[y], source[x + 1], source[y + 1]))
                piece = piece.resize((right - left, bottom - top), Image.Resampling.LANCZOS)
                tile.alpha_composite(piece, (left, top))
        return tile

    for phase in ("Morning", "Afternoon", "Night"):
        tile = panel()
        text(tile, (128, 47), phase, 48)
        put(tile, phase)

    for label, color in (
        ("1", "white"), ("1 held", "#ffdf9e"), ("Fed", "#d9f8b0"), ("Missed", "#ffc7a9"),
    ):
        tile = panel()
        tile.alpha_composite(food, (52, (height - food.height) // 2))
        text(tile, (151, 47), label, 42)
        put(tile, label)

    for label in ("Child", "Children"):
        tile = panel()
        text(tile, (111, 47), label, 42, anchor="lm")
        put(tile, label)

    for number in range(10):
        tile = Image.new("RGBA", (width, height))
        text(tile, (128, 47), str(number), 57)
        put(tile, str(number))

    destination.mkdir(parents=True, exist_ok=True)
    output = destination / "family-time-hud.png"
    atlas.save(output)
    report = {
        "container": container, "font": 533, "frame": 543, "food_icon": 569,
        "tile_size": [width, height], "atlas_size": list(atlas.size), "tiles": labels,
        "sha256": hashlib.sha256(output.read_bytes()).hexdigest(),
    }
    (destination / "procedencia-hud.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
