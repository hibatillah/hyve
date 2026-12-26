"""Draw the Hyve icon. Run: uv run --with pillow scripts/build-brand-assets.py"""

from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
BACKGROUND = (23, 23, 23, 255)
# A close look at a masonry grid: (column, top, bottom, color). Tiles run past the edges of the icon.
GAP = 56
COLUMN = 392
LEFT = 92
TILES = [
    (0, -200, 560, (245, 165, 36, 255)),
    (0, 616, 1220, (250, 250, 250, 255)),
    (1, -200, 320, (250, 250, 250, 255)),
    (1, 376, 1220, (255, 196, 87, 255)),
]


def draw_icon() -> Image.Image:
    board = Image.new("RGBA", (SIZE, SIZE), BACKGROUND)
    draw = ImageDraw.Draw(board)
    for column, top, bottom, color in TILES:
        left = LEFT + column * (COLUMN + GAP)
        draw.rounded_rectangle((left, top, left + COLUMN, bottom), radius=88, fill=color)
    frame = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(frame).rounded_rectangle((32, 32, SIZE - 32, SIZE - 32), radius=220, fill=255)
    icon = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    icon.paste(board, mask=frame)
    return icon


def main() -> None:
    brand = Path(__file__).resolve().parent.parent / "assets" / "brand"
    brand.mkdir(parents=True, exist_ok=True)
    icon = draw_icon()
    icon.resize((256, 256), Image.Resampling.LANCZOS).save(brand / "hyve.ico", sizes=[(size, size) for size in SIZES])
    icon.save(brand / "hyve.png")
    extension = brand.parent.parent / "extension" / "icons"
    for size in (16, 48, 128):
        icon.resize((size, size), Image.Resampling.LANCZOS).save(extension / f"{size}.png")


if __name__ == "__main__":
    main()
