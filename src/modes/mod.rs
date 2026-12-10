//! Modos de chat estruturais do Grifo: DIF e LEGO.
//!
//! Cada modo é um módulo independente (sem IA dentro): a IA externa decide *o que* mudar e o
//! Grifo executa a parte mecânica de forma determinística, recusando em vez de adivinhar.
//!
//! - [`dif`]: patches estruturados que apontam unidades numeradas de um arquivo
//!   (`inserir depois da unidade 2`), conferidos por hash de arquivo e de unidade.
//! - [`lego`]: o arquivo vira uma sequência de blocos em SQLite, com ID permanente e posição
//!   mutável; um exportador remonta o arquivo byte a byte.
//! - [`units`]: divisão sem perdas de texto em unidades, usada pelos dois.
//! - [`tools`]: ferramentas expostas à IA (somente nos respectivos modos).
//! - [`routes`]: rotas HTTP `/api/dif/*` e `/api/lego/*`.

pub mod dif;
pub mod fileio;
pub mod lego;
pub mod routes;
pub mod tools;
pub mod units;

/// Modo de trabalho do chat. Valores desconhecidos caem em `Guided`, como antes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatMode {
    Guided,
    Free,
    Dif,
    Lego,
}

impl ChatMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "free" => Self::Free,
            "dif" => Self::Dif,
            "lego" => Self::Lego,
            _ => Self::Guided,
        }
    }

    #[cfg(test)]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Guided => "guided",
            Self::Free => "free",
            Self::Dif => "dif",
            Self::Lego => "lego",
        }
    }

    /// Modos em que a IA recebe ferramentas e orçamento de contexto ampliados.
    pub fn is_tool_driven(self) -> bool {
        !matches!(self, Self::Guided)
    }

    /// Texto acrescentado ao prompt de sistema do modo (vazio para guided/free).
    pub fn prompt_addendum(self) -> &'static str {
        match self {
            Self::Dif => DIF_PROMPT,
            Self::Lego => LEGO_PROMPT,
            _ => "",
        }
    }
}

const DIF_PROMPT: &str = "\n\nMODO DIF (patches estruturados)\n\
Você NÃO reescreve arquivos inteiros. Fluxo obrigatório:\n\
1. Chame dif_map para ver o arquivo como unidades numeradas (número, hash, rótulo, linhas).\n\
2. Decida as alterações e envie UM patch com dif_apply: file_hash do mapa + lista de operações \
(insert_after, insert_before, replace, delete, insert_start, insert_end). Cada operação aponta \
a unidade por {n, hash} exatamente como no mapa e traz o conteúdo completo a gravar.\n\
3. Use dry_run=true primeiro quando houver dúvida. Todas as referências valem para a numeração \
ORIGINAL do mapa; não renumere por conta própria.\n\
4. Se o Grifo recusar (arquivo mudou, hash de unidade diferente, conflito), chame dif_map de novo \
e refaça o patch. Nunca tente adivinhar posições. Não altere unidades que o pedido não menciona.";

const LEGO_PROMPT: &str = "\n\nMODO LEGO (arquivo como blocos)\n\
O arquivo é guardado como blocos em SQLite: cada bloco tem ID permanente e posição mutável.\n\
1. lego_edit action=import cria os blocos a partir de um arquivo da pasta autorizada.\n\
2. lego_map mostra só o mapa (ID, posição, rótulo, linhas, hash) — use-o para decidir onde mexer \
sem ler o arquivo inteiro. Peça o texto de um bloco com lego_get somente quando precisar dele.\n\
3. lego_edit insere, atualiza, move ou remove blocos; update e delete exigem o hash do mapa. \
Referencie blocos pelo ID, nunca pela posição.\n\
4. lego_edit action=export remonta o arquivo na ordem dos blocos. Conteúdo é preservado \
fielmente; o exportador não insere separadores.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modes_and_defaults_unknown_to_guided() {
        assert_eq!(ChatMode::parse("dif"), ChatMode::Dif);
        assert_eq!(ChatMode::parse(" LEGO "), ChatMode::Lego);
        assert_eq!(ChatMode::parse("free"), ChatMode::Free);
        assert_eq!(ChatMode::parse("guided"), ChatMode::Guided);
        assert_eq!(ChatMode::parse(""), ChatMode::Guided);
        assert_eq!(ChatMode::parse("qualquer coisa"), ChatMode::Guided);
        for mode in [
            ChatMode::Guided,
            ChatMode::Free,
            ChatMode::Dif,
            ChatMode::Lego,
        ] {
            assert_eq!(ChatMode::parse(mode.as_str()), mode);
        }
    }

    #[test]
    fn only_structural_modes_add_prompt_text() {
        assert!(ChatMode::Guided.prompt_addendum().is_empty());
        assert!(ChatMode::Free.prompt_addendum().is_empty());
        assert!(ChatMode::Dif.prompt_addendum().contains("dif_apply"));
        assert!(ChatMode::Lego.prompt_addendum().contains("lego_map"));
    }
}
