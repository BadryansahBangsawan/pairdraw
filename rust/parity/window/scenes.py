"""Documents made for the checks: `.pen` files with as many layers as asked for, and one magenta layer in the
middle that a picture of the screen gives away."""

import json
from pathlib import Path

MARK = "#FF00FF"


def many_layers(path, count):
    """Seven rectangles, two texts and an ellipse in ten, on a grid of about 4:3, all on one page."""
    across = max(4, round((count * 4 / 3) ** 0.5))
    step = 60
    middle = (count // across // 2) * across + across // 2
    layers = []
    for index in range(count):
        x, y = (index % across) * step, (index // across) * step
        layer = {"id": f"n{index}", "name": f"Layer {index}", "x": x, "y": y}
        colour = f"#{(index * 37) % 200 + 20:02X}{(index * 91) % 200 + 20:02X}{(index * 53) % 200 + 20:02X}"
        if index == middle:
            layer |= {"type": "rectangle", "name": "Mark", "width": 44, "height": 44, "fill": MARK}
        elif index % 10 in (3, 7):
            layer |= {"type": "text", "content": f"Text {index}", "fontFamily": "Inter", "fontSize": 14, "fill": colour}
        elif index % 10 == 5:
            layer |= {"type": "ellipse", "width": 44, "height": 44, "fill": colour}
        else:
            layer |= {"type": "rectangle", "width": 44, "height": 44, "fill": colour, "cornerRadius": index % 9}
        layers.append(layer)
    Path(path).write_text(json.dumps({"version": "2.8", "children": layers}), encoding="utf-8")
    return Path(path)


def one_text(path):
    """A page with one text to write in, and the mark beside it."""
    words = {"type": "text", "id": "t", "name": "Words", "x": 0, "y": 0, "content": "Hello", "fontFamily": "Inter"}
    mark = {"type": "rectangle", "id": "m", "name": "Mark", "x": 0, "y": 120, "width": 200, "height": 100, "fill": MARK}
    children = [words | {"fontSize": 32, "fill": "#222222"}, mark]
    Path(path).write_text(json.dumps({"version": "2.8", "children": children}), encoding="utf-8")
    return Path(path)


def mark_on_screen(picture):
    """The box of the magenta layer in a picture of the screen, or nothing."""
    import numpy
    from PIL import Image

    seen = numpy.asarray(Image.open(picture).convert("RGB")).astype(int)
    ys, xs = numpy.nonzero((seen[..., 0] > 245) & (seen[..., 1] < 12) & (seen[..., 2] > 245))
    if len(xs) < 4:
        return None
    return int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1
