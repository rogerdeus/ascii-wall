# ASCII Wall

Papel de parede animado em **arte ASCII colorida** para o **KDE Plasma 6**.
Transforma uma imagem, GIF ou vídeo em caracteres, desenhados pela placa de vídeo.

- **Revelação:** a imagem nasce com poucos caracteres grandes, que encolhem até a versão final.
- **Troca de caracteres:** o desenho "respira", mudando os símbolos sem perder a forma.
- **TV de tubo (CRT):** linhas de varredura, onda e glitch ocasional (só em imagens paradas).
- **GIF e vídeo** (MP4, WebM, MKV, MOV, AVI): viram uma animação em loop, sem os efeitos de CRT.
- **Leve:** a parte gráfica roda em um shader. Num Kubuntu com Plasma 6.6, o custo medido foi de
  cerca de 6% de um núcleo de CPU e ~22 MB de memória a mais que um papel de parede comum.

> Testado apenas no Kubuntu com Plasma 6.6 (Wayland). Outros ambientes não foram testados.

## Requisitos

```bash
sudo apt install python3-pil fonts-dejavu-core      # conversor
sudo apt install ffmpeg                             # só para vídeos
```

## Instalação

```bash
git clone <URL-DO-REPOSITORIO> ascii-wall && cd ascii-wall
python3 plugin/contents/code/converter.py exemplos/exemplo.png   # opcional: já vem um exemplo
./instalar.sh
systemctl --user restart plasma-plasmashell
```

Depois, clique com o botão direito na área de trabalho → **Configurar área de trabalho e papel de
parede** → em **Tipo de papel de parede** escolha **ASCII Wall**.

## Trocar a imagem

Pela janela de configurações (**Escolher imagem ou GIF**, depois **Aplicar a nova imagem**) ou
pelo terminal:

```bash
python3 plugin/contents/code/converter.py ~/Imagens/minha-imagem.png
./instalar.sh
systemctl --user restart plasma-plasmashell
```

Cuidado com nomes de arquivo com espaços ou caracteres especiais: use aspas ou renomeie.

| Opção | O que faz |
|---|---|
| `-l 240` | colunas de caracteres (mais = mais detalhe; padrão 240) |
| `-i` | para desenhos escuros em fundo claro |
| `-q 300` | máximo de quadros de GIF/vídeo |
| `--fps 12` | quadros por segundo ao ler vídeos |
| `--duracao 10` | segundos de vídeo a usar |

## Ajustes dos efeitos

Estão na janela de configurações: tempo da revelação, troca de caracteres, CRT, onda e glitch.

## Limitações

- Guarda **uma animação por vez**: converter outra substitui a anterior.
- GIFs e vídeos não têm CRT nem glitch, e não têm som.
- **Pausa em tela cheia (experimental):** há código para pausar a animação quando uma janela está em
  tela cheia, mas **ainda não foi confirmado que funcione**. Se o módulo do Plasma não carregar, o
  plugin segue normal, só sem a pausa.
- Vídeos longos geram uma folha de quadros grande; use `-l` menor e `--duracao` curta.

## Como funciona

`converter.py` gera três imagens e um arquivo de dados: `brilho.png` (um pixel por caractere),
`cor.png` (a cor de cada um), `atlas.png` (os símbolos ordenados do mais vazio ao mais cheio) e
`dados.js`. O shader `shader.frag` escolhe o símbolo de cada célula e aplica os efeitos.

Se você alterar o shader, recompile-o (ferramenta `qsb`, do pacote `qt6-shader-baker`):

```bash
cd plugin/contents/ui
qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o shader.frag.qsb shader.frag
```

## Motor em Rust (experimental)

A pasta `motor/` tem um programa independente em Rust que mostra a imagem na camada de fundo do
Wayland (`wlr-layer-shell`), com revelação, troca de caracteres e CRT. **No KDE ele cobre os widgets
e ícones da área de trabalho**, por isso o plugin é a opção recomendada ali. Pode funcionar melhor
em compositores como Sway ou Hyprland (não testado).

```bash
cd motor && cargo run --release -- imagem.png
```

## Windows (experimental)

A pasta `windows/` tem uma versão nativa para Windows 10/11, escrita em Rust: um `.exe` que
coloca a arte atrás dos ícones da área de trabalho, com revelação, troca de caracteres e CRT.
Ela reaproveita o código de `motor/` (conversão da imagem e efeitos) e desenha pela CPU.

- **Versão inicial, ainda não testada em um Windows real.** Mostra a imagem no monitor principal.
- Pausa sozinha quando há um programa em tela cheia (jogo, vídeo, apresentação).
- Ainda **não** tem ícone na bandeja, vários monitores, GIF/vídeo, nem janela de configurações.
- Para fechar: `Ctrl+C` na janela do terminal que o abriu, ou `taskkill /IM ascii-wall.exe`.

O `.exe` é compilado automaticamente pelo GitHub Actions (aba **Actions** → execução mais recente →
**Artifacts** → `ascii-wall-windows`). Para usar:

```powershell
.\ascii-wall.exe C:\caminho\da\imagem.png
```

As opções são as do motor em Rust: `--celula 8`, `--tempo 45`, `--vida 4`, `--fps 20`,
`--sem-crt`, `--onda 10`, `--glitch 3` e `--inverter`.

## Imagens e direitos autorais

O repositório traz só um desenho de exemplo próprio. Ao usar logos, vídeos ou artes de terceiros
como papel de parede, respeite os direitos de uso de cada um, principalmente se for publicar
capturas de tela.

## Licença

MIT. Veja [LICENSE](LICENSE).
