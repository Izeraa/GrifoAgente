//! Modo DIF: patches estruturados sobre unidades numeradas.
//!
//! A IA externa lê o mapa (`map_file`), decide e entrega um [`Patch`]. A aplicação é mecânica:
//! todas as referências são resolvidas contra a numeração ORIGINAL, cada uma é conferida por
//! hash de unidade, o arquivo inteiro é conferido por hash e, em qualquer dúvida, nada é
//! gravado. Não há adivinhação, aproximação nem "tentar o lugar mais parecido".

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

use super::fileio;
use super::units::{sha256_hex, split_units, Unit};

pub const MAX_OPS: usize = 100;
pub const MAX_CONTENT_BYTES: usize = 100_000;
/// Prefixo mínimo aceito para `file_hash`/hash de unidade (o mapa devolve o hash completo do
/// arquivo e o hash curto das unidades).
const MIN_HASH_PREFIX: usize = 8;

/// Referência a uma unidade do mapa: número + hash visto no mapa.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct UnitRef {
    pub n: usize,
    pub hash: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    InsertAfter { at: UnitRef, content: String },
    InsertBefore { at: UnitRef, content: String },
    Replace { at: UnitRef, content: String },
    Delete { at: UnitRef },
    InsertStart { content: String },
    InsertEnd { content: String },
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Patch {
    pub file_hash: String,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DifError {
    EmptyPatch,
    TooManyOps,
    ContentTooLarge,
    FileChanged,
    UnitNotFound(usize),
    UnitMismatch {
        n: usize,
        expected: String,
        found: String,
    },
    Conflict(String),
}

impl std::fmt::Display for DifError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyPatch => f.write_str("O patch não tem operações."),
            Self::TooManyOps => write!(f, "Patch com operações demais (máximo {MAX_OPS})."),
            Self::ContentTooLarge => write!(f, "Conteúdo de operação acima de {} KB.", MAX_CONTENT_BYTES / 1000),
            Self::FileChanged => f.write_str(
                "O arquivo mudou desde o mapa (file_hash não confere). Chame o mapa de novo e refaça o patch.",
            ),
            Self::UnitNotFound(n) => write!(f, "A unidade {n} não existe no arquivo atual."),
            Self::UnitMismatch { n, expected, found } => write!(
                f,
                "A unidade {n} não confere: o patch esperava o hash {expected}, mas ela tem {found}. Chame o mapa de novo."
            ),
            Self::Conflict(detail) => write!(f, "Operações em conflito: {detail}"),
        }
    }
}

impl std::error::Error for DifError {}

/// Resultado da aplicação em memória.
#[derive(Debug, Clone)]
pub struct Applied {
    pub text: String,
    /// Descrição curta de cada operação executada, na ordem do patch.
    pub steps: Vec<String>,
}

#[derive(Default)]
struct UnitPlan {
    before: Vec<String>,
    after: Vec<String>,
    replace: Option<String>,
    delete: bool,
}

fn hash_matches(full: &str, given: &str) -> bool {
    let given = given.trim();
    given.len() >= MIN_HASH_PREFIX && full.starts_with(&given.to_ascii_lowercase())
}

/// Ajusta quebras de linha do conteúdo ao estilo do arquivo (CRLF vs LF).
fn match_newlines(original: &str, content: &str) -> String {
    let unified = content.replace("\r\n", "\n");
    if original.contains("\r\n") {
        unified.replace('\n', "\r\n")
    } else {
        unified
    }
}

fn ensure_newline(mut text: String, newline: &str) -> String {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push_str(newline);
    }
    text
}

/// Parte final de uma unidade composta só de quebras de linha/espaços em branco (a quebra da
/// última linha de código mais as linhas em branco que a separam da próxima).
fn trailing_blank(unit_text: &str) -> &str {
    let code_end = unit_text.trim_end_matches(['\n', '\r', ' ', '\t']).len();
    &unit_text[code_end..]
}

fn plan_for(plans: &mut HashMap<usize, UnitPlan>, n: usize) -> &mut UnitPlan {
    plans.entry(n).or_default()
}

fn check_ref(units: &[Unit], at: &UnitRef) -> Result<(), DifError> {
    let unit = units
        .iter()
        .find(|u| u.n == at.n)
        .ok_or(DifError::UnitNotFound(at.n))?;
    if !hash_matches(&unit.hash, &at.hash) {
        return Err(DifError::UnitMismatch {
            n: at.n,
            expected: at.hash.clone(),
            found: unit.hash.clone(),
        });
    }
    Ok(())
}

/// Aplica o patch ao texto original. Tudo-ou-nada: qualquer erro devolve `Err` sem resultado.
pub fn apply(original: &str, patch: &Patch) -> Result<Applied, DifError> {
    if patch.ops.is_empty() {
        return Err(DifError::EmptyPatch);
    }
    if patch.ops.len() > MAX_OPS {
        return Err(DifError::TooManyOps);
    }
    let mut contents = patch.ops.iter().filter_map(|op| match op {
        Op::InsertAfter { content, .. }
        | Op::InsertBefore { content, .. }
        | Op::Replace { content, .. }
        | Op::InsertStart { content }
        | Op::InsertEnd { content } => Some(content),
        Op::Delete { .. } => None,
    });
    if contents.any(|c| c.len() > MAX_CONTENT_BYTES) {
        return Err(DifError::ContentTooLarge);
    }
    if !hash_matches(&sha256_hex(original.as_bytes()), &patch.file_hash) {
        return Err(DifError::FileChanged);
    }

    let units = split_units(original);
    let newline = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut plans: HashMap<usize, UnitPlan> = HashMap::new();
    let mut at_start: Vec<String> = Vec::new();
    let mut at_end: Vec<String> = Vec::new();
    let mut steps = Vec::new();

    for (index, op) in patch.ops.iter().enumerate() {
        let label = |n: usize| {
            units
                .iter()
                .find(|u| u.n == n)
                .map(|u| u.label.clone())
                .unwrap_or_default()
        };
        match op {
            Op::InsertAfter { at, content } => {
                check_ref(&units, at)?;
                plan_for(&mut plans, at.n)
                    .after
                    .push(match_newlines(original, content));
                steps.push(format!(
                    "{}: inserido depois da unidade {} ({})",
                    index + 1,
                    at.n,
                    label(at.n)
                ));
            }
            Op::InsertBefore { at, content } => {
                check_ref(&units, at)?;
                plan_for(&mut plans, at.n)
                    .before
                    .push(match_newlines(original, content));
                steps.push(format!(
                    "{}: inserido antes da unidade {} ({})",
                    index + 1,
                    at.n,
                    label(at.n)
                ));
            }
            Op::Replace { at, content } => {
                check_ref(&units, at)?;
                let plan = plan_for(&mut plans, at.n);
                if plan.replace.is_some() || plan.delete {
                    return Err(DifError::Conflict(format!(
                        "a unidade {} recebe mais de uma operação replace/delete",
                        at.n
                    )));
                }
                plan.replace = Some(match_newlines(original, content));
                steps.push(format!(
                    "{}: unidade {} substituída ({})",
                    index + 1,
                    at.n,
                    label(at.n)
                ));
            }
            Op::Delete { at } => {
                check_ref(&units, at)?;
                let plan = plan_for(&mut plans, at.n);
                if plan.replace.is_some() || plan.delete {
                    return Err(DifError::Conflict(format!(
                        "a unidade {} recebe mais de uma operação replace/delete",
                        at.n
                    )));
                }
                plan.delete = true;
                steps.push(format!(
                    "{}: unidade {} removida ({})",
                    index + 1,
                    at.n,
                    label(at.n)
                ));
            }
            Op::InsertStart { content } => {
                at_start.push(match_newlines(original, content));
                steps.push(format!("{}: inserido no início do arquivo", index + 1));
            }
            Op::InsertEnd { content } => {
                at_end.push(match_newlines(original, content));
                steps.push(format!("{}: inserido no fim do arquivo", index + 1));
            }
        }
    }

    // Montagem: tudo é copiado do original; só as unidades alvo mudam.
    let mut out = String::with_capacity(original.len());
    let push_block = |out: &mut String, block: &str| {
        // Se o que já existe não termina em quebra de linha, fecha a linha antes de continuar.
        if !out.is_empty() && !out.ends_with('\n') && !block.is_empty() {
            out.push_str(newline);
        }
        out.push_str(block);
    };
    for block in at_start {
        push_block(&mut out, &ensure_newline(block, newline));
    }
    for unit in &units {
        let body = &original[unit.start..unit.end];
        let plan = plans.remove(&unit.n).unwrap_or_default();
        for block in plan.before {
            push_block(&mut out, &ensure_newline(block, newline));
        }
        if plan.delete {
            // removida
        } else if let Some(new_body) = plan.replace {
            // Mantém o espaçamento (e a ausência de quebra final) da unidade original.
            let trailing = trailing_blank(body);
            let core = new_body.trim_end_matches(['\n', '\r']);
            push_block(&mut out, core);
            out.push_str(trailing);
        } else {
            push_block(&mut out, body);
        }
        for block in plan.after {
            push_block(&mut out, &ensure_newline(block, newline));
        }
    }
    for block in at_end {
        push_block(&mut out, &ensure_newline(block, newline));
    }

    Ok(Applied { text: out, steps })
}

fn unit_json(unit: &Unit) -> Value {
    json!({
        "n": unit.n,
        "hash": unit.hash,
        "first_line": unit.first_line,
        "lines": unit.line_count,
        "label": unit.label,
    })
}

/// Mapa numerado de um arquivo da pasta autorizada.
pub fn map_text(path_label: &str, text: &str) -> Value {
    let units = split_units(text);
    json!({
        "path": path_label,
        "file_hash": sha256_hex(text.as_bytes()),
        "total_lines": text.lines().count(),
        "units": units.iter().map(unit_json).collect::<Vec<_>>(),
        "how_to_use": "Cada operação do patch aponta {n, hash} de uma unidade deste mapa e vale para esta numeração.",
    })
}

pub fn map_file(root: &Path, requested: &str) -> Result<Value, String> {
    let (file, text) = fileio::read_text(root, requested)?;
    Ok(map_text(&file.to_string_lossy(), &text))
}

/// Aplica um patch a um arquivo. Com `dry_run` (ou sem `write`) nada é gravado.
pub fn apply_file(
    root: &Path,
    requested: &str,
    patch: &Patch,
    dry_run: bool,
    write: bool,
) -> Result<Value, String> {
    let (file, original) = fileio::read_text(root, requested)?;
    let applied = apply(&original, patch).map_err(|e| e.to_string())?;
    let new_units = split_units(&applied.text);
    let old_hashes: std::collections::HashSet<String> =
        split_units(&original).into_iter().map(|u| u.hash).collect();
    let preserved = new_units
        .iter()
        .filter(|u| old_hashes.contains(&u.hash))
        .count();
    let new_hash = sha256_hex(applied.text.as_bytes());

    let mut result = json!({
        "path": file.to_string_lossy(),
        "steps": applied.steps,
        "sha256_before": sha256_hex(original.as_bytes()),
        "sha256_after": new_hash,
        "units_before": split_units(&original).len(),
        "units_after": new_units.len(),
        "units_unchanged": preserved,
    });

    if dry_run {
        result["written"] = json!(false);
        result["message"] = json!("Simulação: nada foi gravado.");
        return Ok(result);
    }
    if !write {
        return Err("A escrita de arquivos está desligada. Use dry_run para simular.".into());
    }
    // Revalida imediatamente antes de gravar: o arquivo não pode ter mudado no meio.
    let current = std::fs::read(&file).map_err(|e| format!("Falha ao revalidar arquivo: {e}"))?;
    if sha256_hex(&current) != sha256_hex(original.as_bytes()) {
        return Err(DifError::FileChanged.to_string());
    }
    let backup = fileio::write_atomic(&file, &applied.text)?;
    result["written"] = json!(true);
    result["backup"] = json!(backup.map(|b| b.to_string_lossy().to_string()));
    result["units"] = json!(new_units.iter().map(unit_json).collect::<Vec<_>>());
    result["message"] =
        json!("Patch aplicado. Use o mapa devolvido (units) para os próximos patches.");
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::fileio::scratch_dir;

    const SRC: &str = "fn data_nascimento() {\n    println!(\"data\");\n}\n\nfn nome() {\n    println!(\"nome\");\n}\n";

    fn refs(text: &str) -> Vec<UnitRef> {
        split_units(text)
            .into_iter()
            .map(|u| UnitRef {
                n: u.n,
                hash: u.hash,
            })
            .collect()
    }

    fn patch(text: &str, ops: Vec<Op>) -> Patch {
        Patch {
            file_hash: sha256_hex(text.as_bytes()),
            ops,
        }
    }

    #[test]
    fn inserts_in_the_right_places_like_the_signo_example() {
        let r = refs(SRC);
        let p = patch(
            SRC,
            vec![
                Op::InsertAfter {
                    at: r[0].clone(),
                    content: "fn signo() {\n    println!(\"signo\");\n}\n\n".into(),
                },
                Op::InsertAfter {
                    at: r[1].clone(),
                    content: "\nfn mostrar_nome() {\n    println!(\"mostrar\");\n}\n".into(),
                },
            ],
        );
        let out = apply(SRC, &p).unwrap().text;
        let labels: Vec<_> = split_units(&out).into_iter().map(|u| u.label).collect();
        assert_eq!(
            labels,
            [
                "fn data_nascimento() {",
                "fn signo() {",
                "fn nome() {",
                "fn mostrar_nome() {"
            ]
        );
        // As unidades originais continuam idênticas, byte a byte.
        assert!(out.starts_with("fn data_nascimento() {\n    println!(\"data\");\n}\n\nfn signo"));
        assert!(out.contains("fn nome() {\n    println!(\"nome\");\n}\n"));
    }

    #[test]
    fn replace_keeps_surrounding_spacing_and_other_units() {
        let r = refs(SRC);
        let p = patch(
            SRC,
            vec![Op::Replace {
                at: r[0].clone(),
                content: "fn data_nascimento() {\n    println!(\"nova\");\n}".into(),
            }],
        );
        let out = apply(SRC, &p).unwrap().text;
        assert_eq!(
            out,
            "fn data_nascimento() {\n    println!(\"nova\");\n}\n\nfn nome() {\n    println!(\"nome\");\n}\n"
        );
    }

    #[test]
    fn delete_start_and_end_work() {
        let r = refs(SRC);
        let p = patch(
            SRC,
            vec![
                Op::Delete { at: r[0].clone() },
                Op::InsertStart {
                    content: "// topo".into(),
                },
                Op::InsertEnd {
                    content: "// fim".into(),
                },
            ],
        );
        let out = apply(SRC, &p).unwrap().text;
        assert_eq!(
            out,
            "// topo\nfn nome() {\n    println!(\"nome\");\n}\n// fim\n"
        );
    }

    #[test]
    fn references_use_original_numbering_even_after_inserts() {
        let r = refs(SRC);
        // Dois inserts antes da unidade 2 e uma troca da unidade 2: tudo na numeração original.
        let p = patch(
            SRC,
            vec![
                Op::InsertBefore {
                    at: r[1].clone(),
                    content: "// a\n".into(),
                },
                Op::InsertBefore {
                    at: r[1].clone(),
                    content: "// b\n".into(),
                },
                Op::Replace {
                    at: r[1].clone(),
                    content: "fn nome() {}".into(),
                },
            ],
        );
        let out = apply(SRC, &p).unwrap().text;
        assert!(out.contains("// a\n// b\nfn nome() {}\n"));
    }

    #[test]
    fn refuses_instead_of_guessing() {
        let r = refs(SRC);
        let ok_op = Op::InsertAfter {
            at: r[0].clone(),
            content: "x\n".into(),
        };

        // arquivo mudou
        let mut stale = patch(SRC, vec![ok_op.clone()]);
        stale.file_hash = sha256_hex(b"outro conteudo");
        assert_eq!(apply(SRC, &stale).unwrap_err(), DifError::FileChanged);

        // unidade inexistente
        let p = patch(
            SRC,
            vec![Op::Delete {
                at: UnitRef {
                    n: 9,
                    hash: r[0].hash.clone(),
                },
            }],
        );
        assert_eq!(apply(SRC, &p).unwrap_err(), DifError::UnitNotFound(9));

        // hash da unidade não confere
        let p = patch(
            SRC,
            vec![Op::Delete {
                at: UnitRef {
                    n: 1,
                    hash: "deadbeefdead".into(),
                },
            }],
        );
        assert!(matches!(
            apply(SRC, &p).unwrap_err(),
            DifError::UnitMismatch { n: 1, .. }
        ));

        // hash curto demais não é aceito
        let p = patch(
            SRC,
            vec![Op::Delete {
                at: UnitRef {
                    n: 1,
                    hash: r[0].hash[..3].into(),
                },
            }],
        );
        assert!(matches!(
            apply(SRC, &p).unwrap_err(),
            DifError::UnitMismatch { .. }
        ));

        // conflito replace + delete
        let p = patch(
            SRC,
            vec![
                Op::Replace {
                    at: r[0].clone(),
                    content: "a".into(),
                },
                Op::Delete { at: r[0].clone() },
            ],
        );
        assert!(matches!(apply(SRC, &p).unwrap_err(), DifError::Conflict(_)));

        // vazio e excesso
        assert_eq!(
            apply(SRC, &patch(SRC, vec![])).unwrap_err(),
            DifError::EmptyPatch
        );
        let many = vec![ok_op; MAX_OPS + 1];
        assert_eq!(
            apply(SRC, &patch(SRC, many)).unwrap_err(),
            DifError::TooManyOps
        );
        let big = Op::InsertEnd {
            content: "x".repeat(MAX_CONTENT_BYTES + 1),
        };
        assert_eq!(
            apply(SRC, &patch(SRC, vec![big])).unwrap_err(),
            DifError::ContentTooLarge
        );
    }

    #[test]
    fn crlf_files_stay_crlf_and_missing_final_newline_is_preserved() {
        let crlf = "fn a() {\r\n}\r\n\r\nfn b() {\r\n}\r\n";
        let r = refs(crlf);
        let p = patch(
            crlf,
            vec![Op::InsertAfter {
                at: r[0].clone(),
                content: "fn c() {\n}\n\n".into(),
            }],
        );
        let out = apply(crlf, &p).unwrap().text;
        assert!(
            !out.replace("\r\n", "").contains('\n'),
            "não pode sobrar LF solto"
        );

        let no_nl = "fn a() {\n}\n\nfn b() {}";
        let r = refs(no_nl);
        let p = patch(
            no_nl,
            vec![Op::Replace {
                at: r[1].clone(),
                content: "fn b() { 1 }\n\n".into(),
            }],
        );
        assert_eq!(
            apply(no_nl, &p).unwrap().text,
            "fn a() {\n}\n\nfn b() { 1 }"
        );
        let p = patch(
            no_nl,
            vec![Op::InsertEnd {
                content: "fn c() {}".into(),
            }],
        );
        assert_eq!(
            apply(no_nl, &p).unwrap().text,
            "fn a() {\n}\n\nfn b() {}\nfn c() {}\n"
        );
    }

    #[test]
    fn empty_file_accepts_inserts() {
        let p = patch(
            "",
            vec![Op::InsertEnd {
                content: "fn a() {}".into(),
            }],
        );
        assert_eq!(apply("", &p).unwrap().text, "fn a() {}\n");
    }

    #[test]
    fn json_patch_from_the_model_deserializes() {
        let json = r#"{"file_hash":"abcdef123456","ops":[
            {"op":"insert_after","at":{"n":2,"hash":"0123456789ab"},"content":"x"},
            {"op":"delete","at":{"n":1,"hash":"0123456789ab"}},
            {"op":"insert_end","content":"y"}]}"#;
        let p: Patch = serde_json::from_str(json).unwrap();
        assert_eq!(p.ops.len(), 3);
        assert!(
            serde_json::from_str::<Patch>(r#"{"file_hash":"a","ops":[{"op":"teleport"}]}"#)
                .is_err()
        );
    }

    #[test]
    fn apply_file_dry_run_write_and_conflict() {
        let dir = scratch_dir("dif");
        let file = dir.join("a.rs");
        std::fs::write(&file, SRC).unwrap();
        let map = map_file(&dir, "a.rs").unwrap();
        let file_hash = map["file_hash"].as_str().unwrap().to_string();
        let first = &map["units"][0];
        let p = Patch {
            file_hash: file_hash.clone(),
            ops: vec![Op::InsertAfter {
                at: UnitRef {
                    n: 1,
                    hash: first["hash"].as_str().unwrap().into(),
                },
                content: "fn novo() {}\n\n".into(),
            }],
        };

        // simulação não grava
        let dry = apply_file(&dir, "a.rs", &p, true, true).unwrap();
        assert_eq!(dry["written"], false);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SRC);

        // sem permissão de escrita, recusa
        assert!(apply_file(&dir, "a.rs", &p, false, false).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SRC);

        // grava com backup e devolve o novo mapa
        let done = apply_file(&dir, "a.rs", &p, false, true).unwrap();
        assert_eq!(done["written"], true);
        assert_eq!(done["units_after"], 3);
        assert_eq!(done["units_unchanged"], 2);
        let backup = done["backup"].as_str().unwrap();
        assert_eq!(std::fs::read_to_string(backup).unwrap(), SRC);
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .contains("fn novo() {}"));

        // reaplicar o mesmo patch (arquivo já mudou) é recusado
        assert!(apply_file(&dir, "a.rs", &p, false, true).is_err());

        // fora da pasta autorizada
        assert!(apply_file(&dir, "../a.rs", &p, true, true).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
