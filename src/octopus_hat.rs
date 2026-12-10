//! OctopusHAT: catálogo e organização de conhecimento para os módulos do Grifo.
//!
//! Fundação de domínio sem banco próprio. O módulo valida proveniência, limites e
//! identidade dos itens; os adaptadores futuros consultarão as fontes existentes
//! sem duplicar seus dados nem carregar todos os repositórios na memória.

use serde::{Deserialize, Serialize};

pub mod code_symbols;
pub mod database_docs;
pub mod database_inspection;
pub mod git_history_source;
pub mod git_impact;
pub mod logical_indices;
pub mod workspace_trees;

/// Fontes de onde uma afirmação pode ter sido obtida.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeSource {
    ProjectTree,
    LogicalIndex,
    CodeSymbolIndex,
    GitHistory,
    ConversationHistory,
    TaskRecord,
    SentinelEvidence,
    /// Documentação textual dos bancos e suas regras em docs/verdades/Database/.
    DatabaseDocumentation,
    /// Catálogo declarativo dos bancos mantido pelo código.
    DatabaseCatalog,
    /// Schema físico observado diretamente no SQLite.
    DatabaseSchema,
    /// Resultado de uma inspeção direta, como integrity_check ou foreign_key_check.
    DatabaseInspection,
    HumanInput,
    /// Declaração feita por um executor/modelo; não equivale a evidência observada.
    ExecutorDeclaration,
    /// Conclusão produzida pelo próprio Grifo a partir de outras informações.
    GrifoInference,
    Unknown,
}

/// Grau epistemológico da informação. Não é uma pontuação de qualidade do conteúdo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeReliability {
    /// Informação declarada em documentação; pode estar desatualizada e exige conferência.
    Documented,
    /// A fonte foi verificada e sustenta explicitamente o conteúdo registrado.
    Confirmed,
    /// O Grifo observou o evento diretamente por uma ferramenta ou mecanismo próprio.
    Observed,
    /// Registro antigo cuja validade atual ainda não foi revalidada.
    HistoricalUnverified,
    /// Interpretação ou hipótese derivada; não deve ser apresentada como fato.
    Inferred,
    /// A origem ou validade não pôde ser determinada.
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnowledgeReference {
    pub source: KnowledgeSource,
    pub reference_id: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnowledgeItem {
    pub id: String,
    pub subject: String,
    pub content: String,
    pub reliability: KnowledgeReliability,
    pub reference: KnowledgeReference,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl KnowledgeItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() || self.id.len() > 256 {
            return Err("O ID do conhecimento deve ter entre 1 e 256 bytes.".into());
        }
        if self.subject.trim().is_empty() || self.subject.len() > 1024 {
            return Err(format!(
                "O assunto do item '{}' deve ter entre 1 e 1.024 bytes.",
                self.id
            ));
        }
        if self.content.trim().is_empty() {
            return Err(format!("O item '{}' não pode ter conteúdo vazio.", self.id));
        }
        if self.content.len() > MAX_ITEM_CONTENT_BYTES {
            return Err(format!("O item '{}' excede 64 KiB.", self.id));
        }
        if self.reference.reference_id.trim().is_empty() || self.reference.reference_id.len() > 512
        {
            return Err(format!(
                "O item '{}' precisa de uma referência de origem válida.",
                self.id
            ));
        }
        if self
            .reference
            .path
            .as_ref()
            .is_some_and(|value| value.len() > 4096)
            || self
                .reference
                .revision
                .as_ref()
                .is_some_and(|value| value.len() > 256)
        {
            return Err(format!(
                "A referência do item '{}' excede o limite permitido.",
                self.id
            ));
        }
        if self.tags.len() > MAX_TAGS_PER_ITEM
            || self
                .tags
                .iter()
                .any(|tag| tag.trim().is_empty() || tag.len() > 128)
        {
            return Err(format!(
                "As tags do item '{}' são inválidas ou excedem o limite.",
                self.id
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnowledgeBundle {
    pub items: Vec<KnowledgeItem>,
    #[serde(default)]
    pub omitted_reasons: Vec<String>,
}

pub const MAX_BUNDLE_ITEMS: usize = 512;
pub const MAX_ITEM_CONTENT_BYTES: usize = 64 * 1024;
pub const MAX_BUNDLE_CONTENT_BYTES: usize = 1024 * 1024;
pub const MAX_TAGS_PER_ITEM: usize = 32;
pub const MAX_OMITTED_REASONS: usize = 128;

impl KnowledgeBundle {
    /// Valida o pacote completo antes de entregá-lo a outro módulo ou executor.
    pub fn validate(&self) -> Result<(), String> {
        if self.items.len() > MAX_BUNDLE_ITEMS {
            return Err(format!("O pacote excede {MAX_BUNDLE_ITEMS} itens."));
        }
        if self.omitted_reasons.len() > MAX_OMITTED_REASONS
            || self
                .omitted_reasons
                .iter()
                .any(|reason| reason.trim().is_empty() || reason.len() > 1024)
        {
            return Err("As justificativas de omissão são inválidas ou excedem o limite.".into());
        }

        let mut total_content_bytes = 0usize;
        for (index, item) in self.items.iter().enumerate() {
            item.validate()?;
            if self.items[..index]
                .iter()
                .any(|previous| previous.id == item.id)
            {
                return Err(format!("ID de conhecimento duplicado: '{}'.", item.id));
            }
            total_content_bytes = total_content_bytes
                .checked_add(item.content.len())
                .ok_or_else(|| "O tamanho do pacote excedeu o limite numérico.".to_string())?;
            if total_content_bytes > MAX_BUNDLE_CONTENT_BYTES {
                return Err("O conteúdo agregado do pacote excede 1 MiB.".into());
            }
        }
        Ok(())
    }

    /// Adiciona um item sem substituir silenciosamente conhecimento já registrado.
    pub fn push(&mut self, item: KnowledgeItem) -> Result<(), String> {
        item.validate()?;
        if self.items.iter().any(|existing| existing.id == item.id) {
            return Err(format!("O pacote já contém o ID '{}'.", item.id));
        }
        if self.items.len() >= MAX_BUNDLE_ITEMS {
            return Err(format!(
                "O pacote já atingiu o limite de {} itens.",
                MAX_BUNDLE_ITEMS
            ));
        }
        let current_bytes: usize = self
            .items
            .iter()
            .map(|existing| existing.content.len())
            .sum();
        if current_bytes.saturating_add(item.content.len()) > MAX_BUNDLE_CONTENT_BYTES {
            return Err("O conteúdo agregado do pacote excederia 1 MiB.".into());
        }
        self.items.push(item);
        Ok(())
    }

    /// Registra que uma fonte ou resultado ficou de fora, sem inventar conteúdo.
    pub fn record_omission(&mut self, reason: impl Into<String>) -> Result<(), String> {
        let reason = reason.into();
        if reason.trim().is_empty() || reason.len() > 1024 {
            return Err("A justificativa de omissão deve ter entre 1 e 1.024 bytes.".into());
        }
        if self.omitted_reasons.len() >= MAX_OMITTED_REASONS {
            return Err(format!(
                "O pacote já atingiu o limite de {} justificativas.",
                MAX_OMITTED_REASONS
            ));
        }
        self.omitted_reasons.push(reason);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, content: &str) -> KnowledgeItem {
        KnowledgeItem {
            id: id.into(),
            subject: "Arquitetura".into(),
            content: content.into(),
            reliability: KnowledgeReliability::Observed,
            reference: KnowledgeReference {
                source: KnowledgeSource::ProjectTree,
                reference_id: "tree-1".into(),
                path: Some("src/main.rs".into()),
                revision: None,
            },
            tags: vec!["rust".into()],
        }
    }

    #[test]
    fn empty_bundle_is_valid() {
        assert!(KnowledgeBundle::default().validate().is_ok());
    }

    #[test]
    fn rejects_item_without_reference_identity() {
        let mut invalid = item("k1", "Descrição");
        invalid.reference.reference_id.clear();
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn rejects_duplicate_knowledge_ids_without_overwriting() {
        let mut bundle = KnowledgeBundle::default();
        bundle.push(item("k1", "Primeira observação")).unwrap();
        assert!(bundle.push(item("k1", "Outra afirmação")).is_err());
        assert_eq!(bundle.items.len(), 1);
        assert_eq!(bundle.items[0].content, "Primeira observação");
    }

    #[test]
    fn rejects_bundle_over_memory_budget() {
        let items = (0..17)
            .map(|index| item(&format!("k{index}"), &"x".repeat(MAX_ITEM_CONTENT_BYTES)))
            .collect();
        let bundle = KnowledgeBundle {
            items,
            omitted_reasons: vec![],
        };
        assert!(bundle.validate().is_err());
    }

    #[test]
    fn records_omissions_explicitly() {
        let mut bundle = KnowledgeBundle::default();
        bundle
            .record_omission("Árvore não consultada: limite de tempo")
            .unwrap();
        assert_eq!(bundle.omitted_reasons.len(), 1);
        assert!(bundle.validate().is_ok());
    }

    #[test]
    fn rejects_empty_content() {
        assert!(item("k1", "  ").validate().is_err());
    }

    #[test]
    fn documentation_is_not_treated_as_observation() {
        let documented = KnowledgeItem {
            id: "db-rule-1".into(),
            subject: "Regra declarada do banco".into(),
            content: "A documentação declara que este módulo é o escritor.".into(),
            reliability: KnowledgeReliability::Documented,
            reference: KnowledgeReference {
                source: KnowledgeSource::DatabaseDocumentation,
                reference_id: "docs/verdades/Database/example+regras.txt".into(),
                path: Some("docs/verdades/Database/example+regras.txt".into()),
                revision: Some("commit-sha".into()),
            },
            tags: vec!["database".into(), "documentation".into()],
        };

        assert!(documented.validate().is_ok());
        assert_eq!(
            serde_json::to_string(&documented.reliability).unwrap(),
            "\"documented\""
        );
        assert_eq!(
            serde_json::to_string(&documented.reference.source).unwrap(),
            "\"database_documentation\""
        );
        assert_ne!(documented.reliability, KnowledgeReliability::Observed);
        assert_ne!(documented.reliability, KnowledgeReliability::Confirmed);
    }
}
