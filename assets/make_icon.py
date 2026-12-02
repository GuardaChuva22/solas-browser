"""Gera assets/solas.ico a partir da geometria do símbolo (identidade "Sol partido" v01).

Símbolo em unidades (viewBox 32x24, R = 12):
  metade de cima  = disco c=(20,12) r=12, só onde y <= 10.5
  metade de baixo = disco c=(12,12) r=12, só onde y >= 13.5
Ícone de app: o símbolo branco sobre o quadrado #101112 com raio 22,5%, na mesma
escala e posição do icone-app.svg (19.84 px/u num quadro de 1024, origem 194.56, 253.44).

Uso:  python assets/make_icon.py
"""
from PIL import Image, ImageDraw
import os

TILE = (0x10, 0x11, 0x12, 255)
INK = (255, 255, 255, 255)
SS = 8  # supersampling


def render(size: int) -> Image.Image:
    S = size * SS
    k = S / 1024.0
    img = Image.new('RGBA', (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, S - 1, S - 1], radius=230.4 * k, fill=TILE)

    scale = 19.84 * k
    ox, oy = 194.56 * k, 253.44 * k

    def u(x, y):
        return ox + x * scale, oy + y * scale

    for cx, keep_top, cut in ((20, True, 10.5), (12, False, 13.5)):
        piece = Image.new('L', (S, S), 0)
        pd = ImageDraw.Draw(piece)
        x0, y0 = u(cx - 12, 0)
        x1, y1 = u(cx + 12, 24)
        pd.ellipse([x0, y0, x1, y1], fill=255)
        _, yc = u(0, cut)
        if keep_top:
            pd.rectangle([0, yc, S, S], fill=0)
        else:
            pd.rectangle([0, 0, S, yc], fill=0)
        img.paste(Image.new('RGBA', (S, S), INK), (0, 0), piece)

    return img.resize((size, size), Image.LANCZOS)


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    sizes = [256, 128, 64, 48, 40, 32, 24, 20, 16]
    imgs = [render(s) for s in sizes]
    imgs[0].save(os.path.join(here, 'solas.ico'), format='ICO', sizes=[(s, s) for s in sizes], append_images=imgs[1:])
    imgs[0].save(os.path.join(here, 'solas-256.png'))
    print('ok')
