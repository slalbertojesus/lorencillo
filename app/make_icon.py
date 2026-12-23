"""Writes app-icon.png: white sound bars on black. Uses only the standard library."""
import struct
import sys
import zlib

SIZE = 1024
BARS = [(192, 96), (304, 288), (416, 544), (528, 224), (640, 416), (752, 128)]
WIDTH = 72


def inside(x, y):
    radius = WIDTH / 2
    for left, height in BARS:
        cx = left + radius
        half = max(height / 2 - radius, 0)
        dy = max(abs(y - SIZE / 2) - half, 0)
        if (x - cx) ** 2 + dy**2 <= radius**2:
            return True
    return False


def chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


rows = bytearray()
for y in range(SIZE):
    rows.append(0)
    for x in range(SIZE):
        v = 255 if inside(x + 0.5, y + 0.5) else 0
        rows += bytes((v, v, v, 255))

header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
with open(sys.argv[1], "wb") as out:
    out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header))
    out.write(chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b""))
