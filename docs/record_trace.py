"""Render the actual Carcinus-VS CLI trace to an animated GIF."""
import re
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def main():
    root = Path(__file__).resolve().parents[1]
    program, output = map(Path, sys.argv[1:])
    result = subprocess.run(
        ["cargo", "run", "--release", "--locked", "--", str(program.resolve()), "--cli"],
        cwd=root, capture_output=True, text=True, check=True,
    )
    cycles = [line for line in result.stdout.splitlines() if re.match(r"^C\d+ \|", line)]
    if not cycles:
        raise SystemExit("No cycle records in CLI output.")
    frames = []
    font = ImageFont.load_default(size=26)
    for line in cycles:
        image = Image.new("RGB", (960, 460), "#0b1923")
        draw = ImageDraw.Draw(image)
        draw.text((40, 26), "CARCINUS-VS  /  " + program.stem, font=font, fill="#76e3ae")
        for index, field in enumerate(line.split(" | ")):
            draw.text((40, 89 + 52 * index), field.strip(), font=font, fill="#edf3ed")
        frames.append(image)
    frames[0].save(output, save_all=True, append_images=frames[1:], duration=650, loop=0)


if __name__ == "__main__":
    main()
