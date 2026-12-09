//! OctopusHAT: catálogo e organização de conhecimento para os módulos do Grifo.
//!
//! Fundação de domínio sem banco próprio nesta etapa. O módulo descreve conhecimento,
//! proveniência e referências; conectores com Árvore, índices, histórico e SQLite
//! serão adicionados depois, sem duplicar os repositórios existentes.

use serde::{Deserialize, Serialize};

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
    HumanInput,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeReliability {
    Confirmed,
    Observed,
    HistoricalUnverified,
    Inferred,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnowledgeBundle {
    pub items: Vec<KnowledgeItem>,
    #[serde(default)]
    pub omitted_reasons: Vec<String>,
}

impl KnowledgeBundle {
    pub fn validate(&self) -> Result<(), String> {
        if self.items.len() > 512 {
            return Err("O pacote de conhecimento excede 512 itens.".into());
        }
        for item in &self.items {
            if item.id.trim().is_empty() {
                return Err("Todo item de conhecimento precisa de ID.".into());
            }
            if item.subject.trim().is_empty() {
                return Err(format!("O item '{}' não possui assunto.", item.id));
            }
            if item.content.len() > 64 * 1024 {
                return Err(format!("O item '{}' excede 64 KiB.", item.id));
            }
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_bundle_is_valid() {
        assert!(KnowledgeBundle::default().validate().is_ok());
    }

    #[test]
    fn rejects_item_without_reference_identity() {
        let bundle = KnowledgeBundle {
            items: vec![KnowledgeItem {
                id: String::new(),
                subject: "Arquitetura".into(),
                content: "Descrição".into(),
                reliability: KnowledgeReliability::Observed,
                reference: KnowledgeReference {
                    source: KnowledgeSource::ProjectTree,
                    reference_id: "tree-1".into(),
                    path: None,
                    revision: None,
                },
                tags: vec![],
            }],
            omitted_reasons: vec![],
        };
        assert!(bundle.validate().is_err());
    }
}
