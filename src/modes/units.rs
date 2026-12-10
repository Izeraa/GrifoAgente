//! Divisão sem perdas de um texto em unidades numeradas.
//!
//! Heurística independente de linguagem: uma unidade termina depois de uma sequência de linhas
//! em branco quando a próxima linha com conteúdo começa na coluna 0 e não é um fechamento
//! (`}`, `)`, `]`). Linhas em branco ficam coladas ao fim da unidade anterior. Funciona para
//! Rust, JS, C, Python e texto comum.
//!
//! Propriedade essencial: **sem perdas** — concatenar os trechos devolve o texto original,
//! byte a byte. Se a heurística errar uma fronteira, nada se perde; as operações que usam
//! unidades conferem hash e recusam quando a referência não bate.

use sha2::{Digest, Sha256};

/// Tamanho do hash curto exibido nos mapas.
pub const SHORT_HASH_LEN: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Número da unidade, começando em 1.
    pub n: usize,
    /// Intervalo em bytes dentro do texto original.
    pub start: usize,
    pub end: usize,
    /// Primeira linha da unidade (1-based) e quantidade de linhas.
    pub first_line: usize,
    pub line_count: usize,
    /// Primeira linha com conteúdo, aparada e limitada, para identificar a unidade.
    pub label: String,
    /// SHA-256 (hex curto) do trecho da unidade.
    pub hash: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn short_hash(text: &str) -> String {
    sha256_hex(text.as_bytes())[..SHORT_HASH_LEN].to_string()
}

fn indentation_zero(line: &str) -> bool {
    !line.starts_with([' ', '\t'])
}

fn is_closing(line: &str) -> bool {
    line.starts_with(['}', ')', ']'])
}

fn label_of(chunk: &str) -> String {
    let line = chunk
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    line.chars().take(80).collect()
}

/// Divide `text` em unidades. Texto vazio resulta em nenhuma unidade.
pub fn split_units(text: &str) -> Vec<Unit> {
    // (início em bytes, conteúdo da linha incluindo '\n')
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        lines.push((offset, line));
        offset += line.len();
    }

    let mut cuts = vec![0usize]; // índices de linha onde uma unidade começa
    let mut i = 0;
    while i < lines.len() {
        if lines[i].1.trim().is_empty() {
            // percorre a sequência de linhas em branco
            let mut j = i;
            while j < lines.len() && lines[j].1.trim().is_empty() {
                j += 1;
            }
            if j < lines.len() && i > 0 {
                let next = lines[j].1;
                if indentation_zero(next) && !is_closing(next) {
                    cuts.push(j);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }

    let mut units = Vec::with_capacity(cuts.len());
    for (k, &first) in cuts.iter().enumerate() {
        let last_exclusive = cuts.get(k + 1).copied().unwrap_or(lines.len());
        if first >= lines.len() {
            break;
        }
        let start = lines[first].0;
        let end = if last_exclusive < lines.len() {
            lines[last_exclusive].0
        } else {
            text.len()
        };
        let chunk = &text[start..end];
        units.push(Unit {
            n: k + 1,
            start,
            end,
            first_line: first + 1,
            line_count: last_exclusive - first,
            label: label_of(chunk),
            hash: short_hash(chunk),
        });
    }
    units
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str =
        "use std::fmt;\n\nfn a() {\n    let x = 1;\n\n    x\n}\n\nfn b() {\n}\n\n// fim\n";

    fn rebuild(text: &str) -> String {
        split_units(text)
            .iter()
            .map(|u| &text[u.start..u.end])
            .collect()
    }

    #[test]
    fn splitting_is_lossless() {
        for text in [
            SAMPLE,
            "",
            "\n\n\n",
            "sem quebra no fim",
            "a\r\n\r\nb\r\n",
            "x\n\n\n\ny\n",
            "\n\nfn a() {}\n",
            "é ñ 日本\n\nfn ã() {}\n",
        ] {
            assert_eq!(rebuild(text), text, "falhou para {text:?}");
        }
    }

    #[test]
    fn splits_top_level_items_but_not_blank_lines_inside_bodies() {
        let units = split_units(SAMPLE);
        let labels: Vec<_> = units.iter().map(|u| u.label.as_str()).collect();
        assert_eq!(labels, ["use std::fmt;", "fn a() {", "fn b() {", "// fim"]);
        assert_eq!(units[1].first_line, 3);
        assert_eq!(units[1].line_count, 6); // fn a ... } + linha em branco
    }

    #[test]
    fn blank_line_before_closing_brace_does_not_split() {
        let text = "fn a() {\n    x\n\n}\n\nfn b() {}\n";
        let units = split_units(text);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].label, "fn a() {");
    }

    #[test]
    fn python_style_indentation() {
        let text = "def a():\n    x = 1\n\n    return x\n\ndef b():\n    pass\n";
        assert_eq!(split_units(text).len(), 2);
    }

    #[test]
    fn hashes_identify_content_and_numbers_are_sequential() {
        let units = split_units(SAMPLE);
        assert_eq!(
            units.iter().map(|u| u.n).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        assert_ne!(units[0].hash, units[1].hash);
        assert_eq!(units[0].hash.len(), SHORT_HASH_LEN);
        assert_eq!(split_units(SAMPLE), split_units(SAMPLE));
    }
}
