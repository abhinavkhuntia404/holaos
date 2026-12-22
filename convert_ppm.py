import struct, zlib, sys

def ppm_to_png(ppm_path, png_path):
    with open(ppm_path, 'rb') as f:
        magic = f.readline().strip()
        line = f.readline().strip()
        while line.startswith(b'#'):
            line = f.readline().strip()
        w, h = map(int, line.split())
        maxval = int(f.readline().strip())
        raw_data = f.read()

    raw_scanlines = bytearray()
    for y in range(h):
        raw_scanlines.append(0)
        start = y * w * 3
        raw_scanlines.extend(raw_data[start:start + w * 3])

    compressed = zlib.compress(bytes(raw_scanlines), 9)

    def png_chunk(tag, data):
        chunk = tag + data
        crc = zlib.crc32(chunk) & 0xffffffff
        return struct.pack('>I', len(data)) + chunk + struct.pack('>I', crc)

    png = bytearray(b'\x89PNG\r\n\x1a\n')
    png.extend(png_chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)))
    png.extend(png_chunk(b'IDAT', compressed))
    png.extend(png_chunk(b'IEND', b''))

    with open(png_path, 'wb') as f:
        f.write(png)
    print(f"Successfully converted {ppm_path} ({w}x{h}) to {png_path}")

if __name__ == '__main__':
    src = sys.argv[1] if len(sys.argv) > 1 else 'dist/desktop_phase5.ppm'
    dst = sys.argv[2] if len(sys.argv) > 2 else 'dist/desktop_phase5.png'
    ppm_to_png(src, dst)

