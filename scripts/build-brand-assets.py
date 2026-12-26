"""Draw the Hyve icon. Run: uv run --with pillow scripts/build-brand-assets.py"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
BACKGROUND = (23, 23, 23, 255)
AMBER = (245, 165, 36, 255)


def hexagon(center_x: float, center_y: float, radius: float) -> list[tuple[float, float]]:
    angles = (math.radians(60 * corner - 90) for corner in range(6))
    return [(center_x + radius * math.cos(angle), center_y + radius * math.sin(angle)) for angle in angles]


def draw_icon() -> Image.Image:
    icon = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(icon)
    draw.rounded_rectangle((32, 32, SIZE - 32, SIZE - 32), radius=220, fill=BACKGROUND)
    middle = SIZE / 2
    draw.polygon(hexagon(middle, middle, 340), fill=AMBER)
    draw.polygon(hexagon(middle, middle, 170), fill=BACKGROUND)
    return icon


def main() -> None:
    brand = Path(__file__).resolve().parent.parent / "assets" / "brand"
    brand.mkdir(parents=True, exist_ok=True)
    icon = draw_icon()
    icon.resize((256, 256), Image.Resampling.LANCZOS).save(brand / "hyve.ico", sizes=[(size, size) for size in SIZES])
    icon.save(brand / "hyve.png")


if __name__ == "__main__":
    main()
