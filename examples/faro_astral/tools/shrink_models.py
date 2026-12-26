"""Last step of the models: their pictures go to 256 colors, a third of the size with the same look.

    python3 shrink_models.py [<folder with the .glb files>]
"""

import io
import json
import struct
import sys
from pathlib import Path

from PIL import Image


def shrink(path):
    data = path.read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20 : 20 + size])
    binary = data[20 + size + 8 :]
    pictures = {image["bufferView"] for image in doc["images"]}
    out = b""
    for i, view in enumerate(doc["bufferViews"]):
        start = view.get("byteOffset", 0)
        part = binary[start : start + view["byteLength"]]
        if i in pictures:
            picture = Image.open(io.BytesIO(part))
            if picture.mode != "P":
                small = io.BytesIO()
                picture.convert("RGB").quantize(256, dither=Image.Dither.FLOYDSTEINBERG).save(
                    small, "PNG", optimize=True
                )
                part = small.getvalue()
        view["byteOffset"], view["byteLength"] = len(out), len(part)
        out += part + b"\0" * (-len(part) % 4)
    doc["buffers"][0]["byteLength"] = len(out)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path.write_bytes(
        struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(out))
        + struct.pack("<I4s", len(text), b"JSON") + text
        + struct.pack("<I4s", len(out), b"BIN\0") + out
    )


if __name__ == "__main__":
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent.parent / "assets"
    for model in sorted(folder.glob("*.glb")):
        shrink(model)
