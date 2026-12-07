"""Prepare the user-supplied four-frame sleeping girl sheet, without an API.

Remove the green screen, align the ground contact, and arrange a slow,
reversible breathing loop in the progress companions' eight-cell atlas.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "assets/pets/sleeping-girl-source.png"


def prepare():
    sheet = Image.open(SOURCE).convert("RGBA")
    pixels = []
    for r, g, b, a in sheet.get_flattened_data():
        if g > r + 16 and g > b + 16:
            pixels.append((0, 0, 0, 0))
        else:
            # Suppress the slight green spill on the antialiased outline.
            pixels.append((r, min(g, max(r, b)), b, a))
    sheet.putdata(pixels)
    # The long ear of the upper-right pose crosses the exact sheet midpoint;
    # the actual clear gutter is at x=684 in the supplied 1376px-wide sheet.
    if sheet.size != (1376, 768):
        raise ValueError(f"Expected the supplied 1376x768 sheet, got {sheet.size}")
    # Remove only the extra detached wing to the upper right of the head in
    # poses 2, 3 and 4. The original two wings and all character pixels remain.
    for box in ((940, 143, 987, 186), (246, 463, 285, 516), (938, 490, 983, 530)):
        sheet.paste((0, 0, 0, 0), box)
    crops = []
    for y in (0, 384):
        for left, right in ((0, 684), (684, 1376)):
            cell = sheet.crop((left, y, right, y + 384))
            crops.append(cell.crop(cell.getbbox()))
    # One shared scale preserves the breathing motion. Scaling each bounding
    # box separately would make the head and hands grow and shrink every frame.
    scale = 124 / max(crop.width for crop in crops)
    poses = []
    for crop in crops:
        resized = crop.resize((round(crop.width * scale), round(crop.height * scale)),
                              Image.Resampling.LANCZOS)
        frame = Image.new("RGBA", (128, 96))
        frame.alpha_composite(resized, (2, 96 - resized.height))
        poses.append(frame)
    frames = [poses[i] for i in (0, 1, 2, 3, 3, 2, 1, 0)]
    atlas = Image.new("RGBA", (128 * 8, 96))
    for i, frame in enumerate(frames):
        atlas.paste(frame, (i * 128, 0))
    target = ROOT / "assets/pets/sleeping-girl.png"
    atlas.save(target, optimize=True)
    print(f"Saved {target}")
    return frames, sheet


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preview-dir", type=Path)
    args = parser.parse_args()
    frames, sheet = prepare()
    if args.preview_dir:
        args.preview_dir.mkdir(parents=True, exist_ok=True)
        sheet.save(args.preview_dir / "sleeping-girl-sheet.png", optimize=True)
        previews = []
        for frame in frames:
            preview = Image.new("RGBA", (256, 136), "#eee9f5")
            d = ImageDraw.Draw(preview)
            d.rounded_rectangle((12, 114, 244, 117), radius=1, fill="#d0c5de")
            d.rounded_rectangle((12, 114, 112, 117), radius=1, fill="#9582b3")
            d.ellipse((110, 113, 114, 118), fill="#564353")
            preview.alpha_composite(frame, (114, 19))
            previews.append(preview.convert("RGB").resize((768, 408), Image.Resampling.NEAREST))
        previews[0].save(args.preview_dir / "sleeping-girl-preview.png")
        previews[0].save(args.preview_dir / "sleeping-girl-preview.gif", save_all=True,
                         append_images=previews[1:], duration=400, loop=0, disposal=2)
        contact = Image.new("RGBA", (128 * 4, 96), "#eee9f5")
        for i, frame in enumerate(frames[:4]):
            contact.alpha_composite(frame, (i * 128, 0))
        contact.resize((1024, 192), Image.Resampling.NEAREST).save(args.preview_dir / "sleeping-girl-frames.png")


if __name__ == "__main__":
    main()
