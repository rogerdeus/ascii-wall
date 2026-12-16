#!/usr/bin/env python3
"""Prepara uma imagem para o ASCII Wall: gera brilho.png, cor.png e atlas.png."""
import argparse, shutil, subprocess, tempfile
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFont, ImageOps, ImageSequence

CARACTERES = " .'`^\",:;-_~!i|l1()[]{}?+<>=*/\\trjfxnuvczXYUJCLQ0OZmwqpdbkhaoIT23456789$&8%B@#MWNR"
FONTES = ["/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
          "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
          "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
          "/usr/share/fonts/TTF/DejaVuSansMono.ttf"]
CW, CH = 16, 32   # tamanho de cada caractere no atlas

p = argparse.ArgumentParser()
p.add_argument("arquivo")
p.add_argument("-l", "--largura", type=int, default=240, help="colunas (padrão: 240)")
p.add_argument("-i", "--inverter", action="store_true", help="para desenhos escuros em fundo claro")
p.add_argument("-q", "--max-quadros", type=int, default=300, help="máximo de quadros de um GIF (padrão: 300)")
p.add_argument("--fps", type=int, default=12, help="quadros por segundo ao ler vídeos (padrão: 12)")
p.add_argument("--duracao", type=float, default=10, help="segundos do vídeo a usar (padrão: 10)")
p.add_argument("--saida", help="pasta de saída (padrão: contents/ui do plugin)")
a = p.parse_args()
saida = Path(a.saida) if a.saida else Path(__file__).resolve().parent.parent / "ui"
saida.mkdir(parents=True, exist_ok=True)

# --- atlas: caracteres ordenados do mais vazio ao mais cheio
fonte = next((ImageFont.truetype(f, 26) for f in FONTES if Path(f).exists()), None)
if fonte is None:
    raise SystemExit("fonte DejaVu Sans Mono não encontrada: sudo apt install fonts-dejavu-core")
glifos = []
for c in dict.fromkeys(CARACTERES):
    im = Image.new("L", (CW, CH), 0)
    ImageDraw.Draw(im).text((CW // 2, CH // 2), c, font=fonte, fill=255, anchor="mm")
    glifos.append((sum(im.tobytes()), c, im))
glifos.sort(key=lambda g: g[0])
atlas = Image.new("L", (CW * len(glifos), CH), 0)
for i, (_, _, im) in enumerate(glifos):
    atlas.paste(im, (i * CW, 0))
atlas.save(saida / "atlas.png")

# --- quadros: um pixel por caractere
MAX_TEX = 8192   # limite seguro de tamanho de textura
quadros, duracoes = [], []
VIDEOS = {".mp4", ".webm", ".mkv", ".mov", ".avi", ".m4v"}


def adicionar(q, duracao):
    duracoes.append(duracao)
    rgba = q.convert("RGBA")
    fundo = Image.new("RGBA", rgba.size, "white" if a.inverter else "black")
    quadros.append(Image.alpha_composite(fundo, rgba).convert("RGB"))


if Path(a.arquivo).suffix.lower() in VIDEOS:
    if not shutil.which("ffmpeg"):
        raise SystemExit("para vídeos é preciso o ffmpeg: sudo apt install ffmpeg")
    with tempfile.TemporaryDirectory() as tmp:
        r = subprocess.run(
            ["ffmpeg", "-v", "error", "-i", a.arquivo, "-t", str(a.duracao),
             "-vf", f"fps={a.fps},scale={a.largura * 3}:-2", f"{tmp}/%05d.png"],
            capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("o ffmpeg falhou: " + r.stderr.strip()[-300:])
        for f in sorted(Path(tmp).glob("*.png"))[:a.max_quadros]:
            with Image.open(f) as im:
                adicionar(im, round(1000 / a.fps))
else:
    with Image.open(a.arquivo) as img:
        for q in ImageSequence.Iterator(img):
            d = q.info.get("duration") or 100
            adicionar(q, 100 if d < 20 else d)
            if len(quadros) >= a.max_quadros:
                break

if not quadros:
    raise SystemExit("nenhum quadro foi lido do arquivo")

lar = a.largura
alt = max(1, round(quadros[0].height / quadros[0].width * lar * 0.5))
por_linha = max(1, min(len(quadros), MAX_TEX // lar))
linhas_folha_max = max(1, MAX_TEX // alt)
limite = por_linha * linhas_folha_max
if len(quadros) > limite:   # muitos quadros: pula alguns, juntando o tempo deles
    passo = -(-len(quadros) // limite)
    novos, novas = [], []
    for i in range(0, len(quadros), passo):
        novos.append(quadros[i]); novas.append(sum(duracoes[i:i + passo]))
    quadros, duracoes = novos, novas
n = len(quadros)
linhas_folha = -(-n // por_linha)

grays, cores = [], []
for rgb in quadros:
    rgb = rgb.resize((lar, alt), Image.LANCZOS)
    if a.inverter:
        cinza = ImageOps.invert(rgb.convert("L"))
    else:   # canal mais forte: azul e vermelho não somem
        r, g, b = rgb.split()
        cinza = ImageChops.lighter(ImageChops.lighter(r, g), b)
    grays.append(cinza)
    cores.append(ImageEnhance.Color(rgb).enhance(1.3).point(lambda v: int(((v / 255) ** 0.75) * 255)))

# contraste único para todos os quadros (senão a animação pisca)
todos = sorted(b for g in grays for b in g.tobytes())
lo, hi = todos[len(todos) // 100], todos[len(todos) * 99 // 100]
tabela = [0 if v <= lo else 255 if hi <= lo or v >= hi else (v - lo) * 255 // (hi - lo) for v in range(256)]

folha_b = Image.new("L", (lar * por_linha, alt * linhas_folha), 0)
folha_c = Image.new("RGB", folha_b.size, (0, 0, 0))
for i in range(n):
    pos = (i % por_linha * lar, i // por_linha * alt)
    folha_b.paste(grays[i].point(tabela), pos)
    folha_c.paste(cores[i], pos)
folha_b.save(saida / "brilho.png")
folha_c.save(saida / "cor.png")
(saida / "dados.js").write_text(
    ".pragma library\n"
    f"var colunas = {lar};\nvar linhas = {alt};\n"
    f"var folhaColunas = {por_linha};\nvar folhaLinhas = {linhas_folha};\n"
    f"var duracoes = {duracoes};\n")
print(f"{n} quadro(s) de {lar}x{alt} caracteres, {len(glifos)} símbolos em {saida}")
