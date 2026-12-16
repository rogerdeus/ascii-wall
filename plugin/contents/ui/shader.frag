#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 res;        // tamanho da tela em pixels
    vec4 area;       // x, y, largura, altura da arte
    vec2 grade;      // colunas e linhas de cada quadro
    vec2 folha;      // quantos quadros cabem na folha (colunas, linhas)
    float escala;    // revelação: tamanho do caractere (1 = final)
    float tempo;
    float vida;      // % aproximada de caracteres que trocam por quadro
    float onda;      // deslocamento da onda, em pixels
    float glitchY;
    float glitchOn;
    float crt;       // 1 liga o efeito de TV
    float nchars;
    float quadro;    // quadro atual do GIF
};
layout(binding = 1) uniform sampler2D brilho;
layout(binding = 2) uniform sampler2D cor;
layout(binding = 3) uniform sampler2D atlas;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 p = qt_TexCoord0 * res;
    if (crt > 0.5) {
        float banda = mod(tempo * 250.0, res.y + 400.0) - 200.0;
        float d = p.y - banda;
        p.x -= onda * exp(-d * d / 7200.0) * sin(p.y * 0.08 + tempo * 14.0);
        if (glitchOn > 0.5 && p.y >= glitchY && p.y < glitchY + 24.0)
            p.x += (mod(floor(p.y / 6.0), 2.0) < 1.0) ? -40.0 : 24.0;
    }
    vec2 q = (p - area.xy) / area.zw;
    vec3 c = vec3(0.0);
    if (q.x >= 0.0 && q.x < 1.0 && q.y >= 0.0 && q.y < 1.0) {
        vec2 total = grade / escala;
        vec2 cc = q * total;
        vec2 id = floor(cc);
        vec2 f = clamp(fract(cc), 0.001, 0.999);
        vec2 uv = (vec2(mod(quadro, folha.x), floor(quadro / folha.x)) + (id + 0.5) / total) / folha;
        float b = texture(brilho, uv).r;
        vec3 cl = texture(cor, uv).rgb;
        // vida: cada caractere sorteia um desvio de tom a cada tantos instantes
        float t = tempo * vida * 0.2 + hash(id) * 50.0;
        float desvio = floor(hash(id + floor(t) * 17.3) * 7.0) - 3.0;
        float idx = floor(b * nchars) + (b > 0.05 ? desvio : 0.0);
        idx = clamp(idx, 0.0, nchars - 1.0);
        float g = texture(atlas, vec2((idx + f.x) / nchars, f.y)).r;
        c = cl * clamp(g * 1.8, 0.0, 1.0);
    }
    if (crt > 0.5 && mod(floor(p.y), 3.0) >= 2.0) c *= 0.7;
    fragColor = vec4(c, 1.0) * qt_Opacity;
}
