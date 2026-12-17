"""Desenha o ícone e as imagens do instalador Delphos (paleta de common/src/style.rs e glass.rs).

Uso: python delphos/instalador/arte.py   (precisa de Pillow; os arquivos gerados ficam versionados nesta pasta)
"""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

AQUI = Path(__file__).parent
GRAFITE = (25, 25, 31)
VIOLETA = (157, 140, 255)
GELO = (143, 211, 255)
TEXTO = (245, 244, 249)
APAGADO = (170, 168, 182)
FONTES = Path("C:/Windows/Fonts")


def gradiente(w, h, a, b, diagonal=True):
    """Gradiente de a para b, na diagonal (canto superior esquerdo para o inferior direito) ou de cima para baixo."""
    g = Image.new("RGB", (w, h))
    px = g.load()
    for y in range(h):
        for x in range(w):
            t = (x / w + y / h) / 2 if diagonal else y / h
            px[x, y] = tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))
    return g


def brilho(w, h, cx, cy, r, cor, forca):
    """Uma luz suave (a aurora do tema): camada RGBA com alfa em degradê radial."""
    m = Image.new("L", (w, h), 0)
    ImageDraw.Draw(m).ellipse((cx - r, cy - r, cx + r, cy + r), fill=round(255 * forca))
    m = m.filter(ImageFilter.GaussianBlur(r * 0.6))
    c = Image.new("RGBA", (w, h), cor + (0,))
    c.putalpha(m)
    return c


def delta(s, larg):
    """Máscara do Δ em traço fino de pontas redondas, como os ícones de linha da barra."""
    m = Image.new("L", (s, s), 0)
    d = ImageDraw.Draw(m)
    pts = [(s * 0.5, s * 0.20), (s * 0.235, s * 0.665), (s * 0.765, s * 0.665)]
    d.line(pts + [pts[0]], fill=255, width=larg, joint="curve")
    for x, y in pts:
        d.ellipse((x - larg / 2, y - larg / 2, x + larg / 2, y + larg / 2), fill=255)
    return m


def icone(s, simples=False):
    """O ícone num tamanho s: azulejo grafite com aurora, Δ em degradê violeta→gelo e a barra com três apps."""
    k = 4  # desenha maior e reduz: bordas suaves
    S = s * k
    raio = S * 0.235
    forma = Image.new("L", (S, S), 0)
    ImageDraw.Draw(forma).rounded_rectangle((0, 0, S - 1, S - 1), raio, fill=255)

    fundo = gradiente(S, S, (40, 39, 52), (17, 17, 22), diagonal=False).convert("RGBA")
    fundo = Image.alpha_composite(fundo, brilho(S, S, S * 0.12, S * 0.10, S * 0.55, VIOLETA, 0.55))
    fundo = Image.alpha_composite(fundo, brilho(S, S, S * 0.95, S * 0.98, S * 0.55, GELO, 0.40))

    larg = round(S * (0.085 if simples else 0.058))
    m = delta(S, larg)
    cor = gradiente(S, S, VIOLETA, GELO).convert("RGBA")
    halo = Image.new("RGBA", (S, S), GELO + (0,))
    halo.putalpha(m.filter(ImageFilter.GaussianBlur(S * 0.03)).point(lambda v: v * 0.55))
    fundo = Image.alpha_composite(fundo, halo)
    fundo.paste(cor, (0, 0), m)

    if not simples:
        # numa camada à parte: desenhar com alfa direto no fundo deixaria a pílula transparente no ícone final
        camada = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        d = ImageDraw.Draw(camada)
        y0, y1 = S * 0.745, S * 0.835
        d.rounded_rectangle((S * 0.25, y0, S * 0.75, y1), (y1 - y0) / 2, fill=(255, 255, 255, 30), outline=(255, 255, 255, 46), width=max(1, S // 256))
        cy, r = (y0 + y1) / 2, S * 0.022
        for i, x in enumerate((S * 0.37, S * 0.5, S * 0.63)):
            c = GELO + (255,) if i == 1 else APAGADO + (200,)
            d.ellipse((x - r, cy - r, x + r, cy + r), fill=c)
        fundo = Image.alpha_composite(fundo, camada)

    # contorno de luz de 1 px no topo, como o vidro da barra
    borda = Image.new("L", (S, S), 0)
    ImageDraw.Draw(borda).rounded_rectangle((0, 0, S - 1, S - 1), raio, outline=70, width=max(2, S // 128))
    borda = ImageChops.multiply(borda, gradiente(S, S, (255,) * 3, (40,) * 3, diagonal=False).convert("L"))
    fundo = Image.alpha_composite(fundo, Image.merge("RGBA", (*Image.new("RGB", (S, S), (255, 255, 255)).split(), borda)))

    fundo.putalpha(ImageChops.multiply(fundo.getchannel("A"), forma))
    return fundo.resize((s, s), Image.LANCZOS)


def fonte(nome, tam):
    return ImageFont.truetype(str(FONTES / nome), tam)


def lateral(w, h):
    """Imagem grande das páginas de boas-vindas e de conclusão (coluna da esquerda)."""
    img = gradiente(w, h, (30, 29, 39), (16, 16, 21), diagonal=False).convert("RGBA")
    img = Image.alpha_composite(img, brilho(w, h, w * 0.05, h * 0.10, w * 0.9, VIOLETA, 0.45))
    img = Image.alpha_composite(img, brilho(w, h, w * 0.95, h * 0.92, w * 0.9, GELO, 0.35))
    ic = icone(round(w * 0.56))
    img.alpha_composite(ic, (round((w - ic.width) / 2), round(h * 0.17)))
    d = ImageDraw.Draw(img)
    u = w / 202
    for texto, f, cor, y in (
        ("WinRust", fonte("seguisb.ttf", round(26 * u)), TEXTO, 0.56),
        ("DELPHOS", fonte("segoeuil.ttf", round(15 * u)), GELO, 0.635),
    ):
        tw = d.textlength(texto, font=f)
        if texto == "DELPHOS":  # letras espaçadas
            esp = 4 * u
            x = (w - (tw + esp * (len(texto) - 1))) / 2
            for ch in texto:
                d.text((x, h * y), ch, font=f, fill=cor)
                x += d.textlength(ch, font=f) + esp
        else:
            d.text(((w - tw) / 2, h * y), texto, font=f, fill=cor)
    # a barra, embaixo, com a linha fina do tema
    d.rounded_rectangle((w * 0.2, h * 0.88, w * 0.8, h * 0.88 + 3 * u), 2 * u, fill=GELO + (110,))
    return img.convert("RGB")


if __name__ == "__main__":
    grandes = [icone(s) for s in (256, 128, 64, 48)]
    pequenos = [icone(s, simples=True) for s in (32, 24, 16)]
    grandes[0].save(AQUI / "icone.ico", sizes=[(i.width, i.height) for i in grandes + pequenos], append_images=grandes[1:] + pequenos)
    grandes[0].save(AQUI / "icone.png")
    for esc, sufixo in ((1, ""), (2, "@2x")):
        lateral(202 * esc, 386 * esc).save(AQUI / f"lateral{sufixo}.png")
        icone(58 * esc).save(AQUI / f"pequeno{sufixo}.png")
    print("ok:", ", ".join(sorted(p.name for p in AQUI.glob("*.png"))), "icone.ico")
