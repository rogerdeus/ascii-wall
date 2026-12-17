//! Lógica do papel de parede, igual em qualquer sistema: prepara as etapas da revelação,
//! troca os caracteres e aplica o CRT. Quem mostra o resultado na tela é a "janela".
use crate::arte::{Grade, Opcoes};
use crate::efeitos;
use image::RgbaImage;

pub struct Cena {
    pub opcoes: Opcoes,
    imagem: RgbaImage,
    grades: Vec<Grade>, // da mais grossa para a final
    etapa: usize,
    vida: Vec<i8>,
    rng: u64,
    tempo: f32,
    glitch: u32, // quadros restantes
    glitch_y: u32,
    cena: Vec<u8>,
    tamanho: (u32, u32),
}

impl Cena {
    pub fn nova(imagem: RgbaImage, opcoes: Opcoes) -> Cena {
        Cena {
            opcoes,
            imagem,
            grades: Vec::new(),
            etapa: 0,
            vida: Vec::new(),
            rng: 0x9E37_79B9_7F4A_7C15,
            tempo: 0.0,
            glitch: 0,
            glitch_y: 0,
            cena: Vec::new(),
            tamanho: (0, 0),
        }
    }

    /// Prepara todas as etapas para uma tela de `w` x `h` pixels e reinicia a revelação.
    pub fn preparar(&mut self, w: u32, h: u32) {
        self.tamanho = (w, h);
        self.etapa = 0;
        self.vida.clear();
        self.grades = efeitos::tamanhos(self.opcoes.celula)
            .into_iter()
            .map(|celula| Grade::nova(&self.imagem, w, h, celula, &self.opcoes))
            .collect();
    }

    pub fn revelando(&self) -> bool {
        self.etapa + 1 < self.grades.len()
    }

    pub fn avancar(&mut self) {
        if self.revelando() {
            self.etapa += 1;
        }
    }

    /// Depois da revelação ainda há o que animar (troca de caracteres ou CRT)?
    pub fn animado(&self) -> bool {
        self.opcoes.vida > 0 || self.opcoes.crt
    }

    fn sorteio(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    /// Avança um quadro da animação: tempo, glitch e troca de caracteres.
    pub fn animar(&mut self) {
        let Some(fim) = self.grades.last() else { return };
        let total = (fim.colunas * fim.linhas) as usize;
        if self.vida.len() != total {
            self.vida = vec![0; total];
        }
        self.tempo += 1.0 / self.opcoes.fps as f32;
        if self.glitch > 0 {
            self.glitch -= 1;
        } else if self.sorteio() % 100 < self.opcoes.glitch {
            self.glitch = 4;
            self.glitch_y = (self.sorteio() % self.tamanho.1.max(1) as u64) as u32;
        }
        for i in 0..total {
            let r = self.sorteio();
            if r % 100 < self.opcoes.vida {
                self.vida[i] = ((r >> 8) % 7) as i8 - 3;
            }
        }
    }

    /// Desenha o quadro atual em `dest` (BGRA, `w * h * 4` bytes).
    pub fn desenhar(&mut self, dest: &mut [u8]) {
        let (w, h) = self.tamanho;
        let (Some(grade), Some(fim)) = (self.grades.get(self.etapa), self.grades.last()) else { return };
        let celula = self.opcoes.celula;
        let area = (fim.colunas * celula, fim.linhas * celula);
        if self.etapa + 1 == self.grades.len() {
            if self.opcoes.crt {
                let mut cena = std::mem::take(&mut self.cena);
                cena.resize(dest.len(), 0);
                efeitos::desenhar(grade, area, &self.vida, &mut cena, w, h);
                let falha = (self.glitch > 0).then_some((self.glitch_y, 24));
                efeitos::crt(&cena, dest, w, h, self.tempo, self.opcoes.onda as f32, falha);
                self.cena = cena;
            } else {
                efeitos::desenhar(grade, area, &self.vida, dest, w, h);
            }
        } else {
            efeitos::desenhar(grade, area, &[], dest, w, h);
        }
    }
}
