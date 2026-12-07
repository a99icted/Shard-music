The frog variants and the headphone/grooving cat atlases are original pixel art drawn by
`scripts/draw-frog.py` using Pillow. They do not use an image-generation API.
The source is a 32×24 pixel canvas, expanded with nearest-neighbor sampling
into eight 128×96 atlas cells. The UI loads 64×48 display frames once and
reuses them. Sleep symbols and musical notes are separate UI elements.

`scripts/prepare-pets.py` prepares the existing cat, bird and dancing-cat
atlases; `scripts/recolor-bird.py` creates the feather-only bird variants.

`scripts/draw-cursor-pets.py` draws the cursor companions as eight 32×24 poses in four directions and also draws the seated piglet loops.
The UI prepares 48×36 frames for each direction once (216 KiB total).

`scripts/prepare-sleeping-girl.py` processes the user-supplied four-frame sheet
in `sleeping-girl-source.png`. It removes the green screen, suppresses green
edge spill and aligns the frames to a common ground contact using one shared
scale. The four poses run forwards and backwards in eight 128×96 atlas cells;
the UI displays those cells at native resolution and holds each for 400 ms
(a 3.2 second cycle). Only the four unique poses are decoded into display
frames (192 KiB); the return half of the cycle reuses them in reverse order.
The settings preview updates every 400 ms. No image-generation API is used.
Pass `--preview-dir PATH` to also render an enlarged PNG and animated GIF.
