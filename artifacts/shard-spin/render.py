"""Render the existing Shard mark as a softly lit rotating faceted solid."""
from pathlib import Path
from itertools import combinations
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent
SIZE = 1024
RENDER = 1280
COUNT = 96
BACKGROUND = (16, 16, 18)

# The original mark is an asymmetric shard, with a long raised diagonal ridge.
# Keep its front silhouette and build a broken, tapered reverse behind it.
vertices = np.array([
    [56, 165, 0], [120, 37, 0], [203, 90, -4], [139, 222, 0],
    [164, 101, 42],
    [77, 151, -43], [127, 62, -24], [184, 98, -56],
    [137, 194, -29], [109, 133, -64],
], dtype=float)
vertices[:, :2] -= [129.5, 129.5]
axis = np.array([19., 185., 0.])
axis /= np.linalg.norm(axis)
ax, ay, az = axis
cross = np.array([[0, -az, ay], [az, 0, -ax], [-ay, ax, 0]])
faces = []
materials = []
# Find the hull's supporting triangles; each plane must contain all other
# vertices on one side. No regular prism or ring of identical facets is used.
front_colors = {
    frozenset((0, 1, 4)): [186, 184, 247],
    frozenset((1, 2, 4)): [153, 178, 237],
    frozenset((2, 3, 4)): [139, 202, 228],
    frozenset((0, 3, 4)): [115, 149, 190],
}
for face in combinations(range(len(vertices)), 3):
    polygon = vertices[list(face)]
    normal = np.cross(polygon[1] - polygon[0], polygon[2] - polygon[0])
    if np.linalg.norm(normal) < 1e-6:
        continue
    distances = (vertices - polygon[0]) @ normal
    if not (np.all(distances <= 1e-6) or np.all(distances >= -1e-6)):
        continue
    faces.append(face)
    key = frozenset(face)
    if key in front_colors:
        materials.append(front_colors[key])
    else:
        # Reverse and side fractures retain the lilac-to-ice-blue palette.
        height = np.clip((polygon[:, 1].mean() + 75) / 150, 0, 1)
        color = (1-height) * np.array([170, 164, 232]) + height * np.array([115, 187, 210])
        materials.append(color)
materials = np.array(materials)
light = np.array([-.38, -.55, .9])
light /= np.linalg.norm(light)
fill_light = np.array([.8, .2, .6])
fill_light /= np.linalg.norm(fill_light)
camera = np.array([0., 0., 1100.])


def render(index):
    angle = math.tau * index / COUNT
    c, s = math.cos(angle), math.sin(angle)
    rotation = c * np.eye(3) + (1-c) * np.outer(axis, axis) + s * cross
    points = vertices @ rotation.T
    interior = points.mean(axis=0)
    scale = RENDER * .00394
    perspective = camera[2] / (camera[2] - points[:, 2])
    projected = points[:, :2] * perspective[:, None] * scale + [RENDER / 2, RENDER / 2 - 14]
    image = Image.new('RGB', (RENDER, RENDER), BACKGROUND)

    # A restrained halo and soft shadow keep the icon readable on Discord.
    halo = Image.new('RGB', image.size, BACKGROUND)
    hd = ImageDraw.Draw(halo)
    hd.ellipse((325, 270, 955, 1030), fill=(24, 25, 34))
    image = Image.blend(image, halo.filter(ImageFilter.GaussianBlur(100)), .6)
    shadow = Image.new('RGBA', image.size)
    sd = ImageDraw.Draw(shadow)
    half_width = 180 + 30 * abs(c)
    sd.ellipse((640-half_width, 1110, 640+half_width, 1140), fill=(0, 0, 0, 105))
    image = Image.alpha_composite(image.convert('RGBA'), shadow.filter(ImageFilter.GaussianBlur(24)))

    visible = []
    for face_index, face in enumerate(faces):
        polygon = points[list(face)]
        normal = np.cross(polygon[1]-polygon[0], polygon[2]-polygon[0])
        if np.dot(normal, polygon.mean(axis=0) - interior) < 0:
            normal = -normal
        normal /= np.linalg.norm(normal)
        if np.dot(normal, camera - polygon.mean(axis=0)) > 0:
            visible.append((polygon[:, 2].mean(), face_index, face, normal))

    for _, face_index, face, normal in sorted(visible):
        polygon = projected[list(face)]
        x0 = max(0, int(np.floor(polygon[:, 0].min()))-2)
        y0 = max(0, int(np.floor(polygon[:, 1].min()))-2)
        x1 = min(RENDER, int(np.ceil(polygon[:, 0].max()))+3)
        y1 = min(RENDER, int(np.ceil(polygon[:, 1].max()))+3)
        w, h = x1-x0, y1-y0
        if not w or not h:
            continue
        mask = Image.new('L', (w, h))
        ImageDraw.Draw(mask).polygon([(float(x-x0), float(y-y0)) for x, y in polygon], fill=255)
        key = max(0, np.dot(normal, light))
        fill = max(0, np.dot(normal, fill_light))
        shade = .43 + .50 * key + .16 * fill
        half_vector = light + camera / np.linalg.norm(camera)
        half_vector /= np.linalg.norm(half_vector)
        glint = max(0, np.dot(normal, half_vector)) ** 32 * 38
        y, x = np.mgrid[y0:y1, x0:x1]
        gradient = ((x/RENDER-.5)*.06 + (y/RENDER-.5)*.04)[..., None]
        rgb = materials[face_index] * shade + glint
        pixels = np.clip(rgb + gradient * np.array([-35, 40, 35]), 0, 255).astype('uint8')
        patch = Image.fromarray(pixels)
        image.paste(patch, (x0, y0), mask)

    # Draw only real edges belonging to a visible face, with consistent joins.
    edges = set()
    for _, _, face, _ in visible:
        for a, b in zip(face, face[1:]+face[:1]):
            edges.add(tuple(sorted((a, b))))
    edges_layer = Image.new('RGBA', image.size)
    ed = ImageDraw.Draw(edges_layer)
    for a, b in sorted(edges):
        ed.line([tuple(projected[a]), tuple(projected[b])], fill=(224, 235, 255, 64), width=3)
    image = Image.alpha_composite(image, edges_layer)
    return image.convert('RGB').resize((SIZE, SIZE), Image.Resampling.LANCZOS)


def main():
    frames = []
    for index in range(COUNT):
        frames.append(render(index))
        if index % 24 == 0:
            print(f'Rendered {index+1}/{COUNT}', flush=True)
    frames[0].save(ROOT / 'shard-spin-fractured-poster.png')
    # A shared palette prevents colors flickering between consecutive frames.
    samples = Image.new('RGB', (256*8, 256))
    for i in range(8):
        samples.paste(frames[i*12].resize((256, 256)), (i*256, 0))
    palette = samples.quantize(colors=192, method=Image.Quantize.MEDIANCUT)
    indexed = [frame.quantize(palette=palette, dither=Image.Dither.NONE) for frame in frames]
    # GIF's 10 ms clock: alternating 40/50 ms gives a four-second seamless loop.
    durations = [40, 40, 40, 50, 40, 40] * 16
    destination = ROOT / 'shard-spin-fractured-1024.gif'
    indexed[0].save(destination, save_all=True, append_images=indexed[1:],
                    duration=durations, loop=0, optimize=True, disposal=1)
    sheet = Image.new('RGB', (320*4, 320*2), BACKGROUND)
    for i in range(8):
        sheet.paste(frames[i*12].resize((320, 320), Image.Resampling.LANCZOS), ((i%4)*320, (i//4)*320))
    sheet.save(ROOT / 'shard-spin-fractured-contact.png')
    with Image.open(destination) as result:
        duration = 0
        for index in range(result.n_frames):
            result.seek(index)
            duration += result.info.get('duration', 0)
        assert result.size == (1024, 1024)
        assert result.n_frames == COUNT
        assert result.info['loop'] == 0
        assert destination.stat().st_size < 10_000_000
        print(f'GIF verified: {result.n_frames} frames, {duration} ms, {destination.stat().st_size:,} bytes', flush=True)


if __name__ == '__main__':
    main()
