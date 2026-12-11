//! Catálogo declarativo dos bancos do Grifo Agent.
//!
//! Este catálogo descreve responsabilidades e políticas. Ele não abre bancos, não migra dados
//! e não cria schemas de domínio. O ciclo de vida deve refletir o backend efetivamente ativo,
//! distinguindo bancos implementados, planejados, por workspace e em quarentena.
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    Active,
    Planned,
    PerWorkspace,
    Quarantine,
}

#[derive(Clone, Copy, Debug)]
pub struct DatabaseSpec {
    pub id: &'static str,
    pub file_name: &'static str,
    pub responsibility: &'static str,
    pub owns: &'static str,
    pub lifecycle: Lifecycle,
    pub rebuildable: bool,
    pub writer: &'static str,
    pub reader: &'static str,
}

pub const DATABASES: &[DatabaseSpec] = &[
    DatabaseSpec {
        id: "grifo-core",
        file_name: "grifo.sqlite3",
        responsibility: "Banco central legado desativado. Preservado sem uso operacional.",
        owns: "Estruturas históricas antigas; não é proprietário de nenhum domínio ativo.",
        lifecycle: Lifecycle::Quarantine,
        rebuildable: false,
        writer: "Nenhum módulo ativo.",
        reader: "Nenhum módulo ativo; não abrir nem inspecionar.",
    },
    DatabaseSpec {
        id: "projects",
        file_name: "projects.sqlite3",
        responsibility: "Catálogo e inventário dos workspaces.",
        owns: "projects, project_files e project_symbols.",
        lifecycle: Lifecycle::Active,
        rebuildable: true,
        writer: "system/workspace/projects.rs",
        reader: "Workspace Manager e ant_hat.rs",
    },
    DatabaseSpec {
        id: "scheduler",
        file_name: "tasks.sqlite3",
        responsibility: "Fila persistente de jobs internos do executor.",
        owns: "tasks e task_evidence.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "storage/task_repository.rs e core/scheduler.rs",
        reader: "core/scheduler.rs durante restauração e acompanhamento",
    },
    DatabaseSpec {
        id: "trees",
        file_name: "trees/<workspace>.sqlite",
        responsibility: "Conhecimento visual e semântico de um subprojeto.",
        owns: "tree_nodes, tree_arrows, tree_functions e tree_meta.",
        lifecycle: Lifecycle::PerWorkspace,
        rebuildable: false,
        writer: "system/tree.rs e editor web/grifo",
        reader: "system/tree.rs, octopus_hat::git_impact e ant_hat.rs",
    },
    DatabaseSpec {
        id: "lego",
        file_name: "lego/<arquivo>.sqlite",
        responsibility: "Arquivo de código como sequência de blocos com ID permanente (Modo LEGO).",
        owns: "lego_blocks e lego_meta.",
        lifecycle: Lifecycle::PerWorkspace,
        rebuildable: false,
        writer: "modes/lego.rs",
        reader: "modes/lego.rs, modes/tools.rs e modes/routes.rs",
    },
    DatabaseSpec {
        id: "conversation-memory",
        file_name: "memory.sqlite3",
        responsibility: "Histórico operacional de conversas e memória relacional do agente.",
        owns: "chat_history.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "database.rs — persistência do histórico operacional.",
        reader: "database.rs — carregamento e substituição do histórico recente.",
    },
    DatabaseSpec {
        id: "git-history",
        file_name: "git.sqlite3",
        responsibility: "Histórico Git indexado por repositório.",
        owns: "git_repositories, git_commits e git_commit_files.",
        lifecycle: Lifecycle::Active,
        rebuildable: true,
        writer: "system/git_history.rs — sincronização explícita do histórico.",
        reader: "system/git.rs e octopus_hat::git_impact por API proprietária.",
    },
    DatabaseSpec {
        id: "providers",
        file_name: "providers.sqlite3",
        responsibility: "Cadastro de provedores, endpoints, modelos e referências a segredos.",
        owns: "provider_connections.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "intelligence/providers/store.rs — CRUD explícito e referências de segredo.",
        reader: "intelligence/providers/runtime.rs e server.rs por API proprietária.",
    },
    DatabaseSpec {
        id: "logical-indices",
        file_name: "logical_indices.sqlite3",
        responsibility: "Classificação lógica e relações § entre áreas dos projetos.",
        owns: "logical_indices, logical_index_nodes, logical_index_files e logical_index_relations.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "indices.rs — catálogo, associações e relações §.",
        reader: "indices.rs, octopus_hat::git_impact e ant_hat.rs por API proprietária.",
    },
    DatabaseSpec {
        id: "code-symbols",
        file_name: "symbols.sqlite3",
        responsibility: "Índice técnico derivado de símbolos e chamadas encontradas no código.",
        owns: "code_symbols e code_calls.",
        lifecycle: Lifecycle::Active,
        rebuildable: true,
        writer: "system/symbols.rs — indexação lexical sob demanda.",
        reader: "system/symbols.rs — análise de impacto e símbolos alterados; consumidores adicionais devem usar a API do módulo.",
    },
    DatabaseSpec {
        id: "work-tasks",
        file_name: "work_tasks.sqlite3",
        responsibility: "Missões e tarefas solicitadas pelo usuário, com critérios e handoffs.",
        owns: "work_tasks, work_task_status_history e work_task_handoffs.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "ant_hat.rs — criação, estados e handoffs.",
        reader: "ant_hat.rs e sentinel.rs por API proprietária.",
    },
    DatabaseSpec {
        id: "sentinel",
        file_name: "sentinel.sqlite3",
        responsibility: "Auditoria de execução, evidências e propostas de conhecimento da Sentinela.",
        owns: "sentinel_missions, sentinel_events, sentinel_artifacts, sentinel_settings e sentinel_proposals.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "sentinel.rs — eventos, evidências, missões e propostas.",
        reader: "sentinel.rs e APIs de continuidade de tarefas.",
    },
    DatabaseSpec {
        id: "colmeia",
        file_name: "colmeia.sqlite3",
        responsibility: "Modo Colmeia: células de trabalho, redes, conexões tipadas, IAs associadas, conversa por célula e registro do que circulou entre células.",
        owns: "colmeia_ambientes, colmeia_celulas, colmeia_celula_layout, colmeia_celula_funcoes, colmeia_celula_ias, colmeia_redes, colmeia_rede_celulas, colmeia_conexoes, colmeia_compartilhamentos e colmeia_mensagens.",
        lifecycle: Lifecycle::Active,
        rebuildable: false,
        writer: "colmeia/store.rs — células, redes, conexões, compartilhamentos e mensagens.",
        reader: "colmeia/store.rs e colmeia/routes.rs; o Orquestrador deve usar a API do módulo.",
    },
];

pub fn database_dir() -> PathBuf {
    crate::storage::paths::data_dir()
}

pub fn quarantine_dir() -> PathBuf {
    database_dir().join("bkp")
}

/// Prepara apenas diretórios. Não move, abre, copia, migra ou apaga bancos existentes.
pub fn prepare_layout() -> std::io::Result<()> {
    let root = database_dir();
    fs::create_dir_all(&root)?;
    fs::create_dir_all(root.join("trees"))?;
    fs::create_dir_all(root.join("bkp"))?;
    fs::create_dir_all(root.join("specs"))?;
    Ok(())
}

fn lifecycle_name(value: Lifecycle) -> &'static str {
    match value {
        Lifecycle::Active => "ATIVO",
        Lifecycle::Planned => "PLANEJADO — ainda não separado no backend",
        Lifecycle::PerWorkspace => "UM BANCO POR WORKSPACE",
        Lifecycle::Quarantine => "QUARENTENA LÓGICA — fora do runtime; não abrir",
    }
}

/// Gera o catálogo humano sem inspecionar nem alterar o conteúdo dos bancos.
pub fn render_registry() -> String {
    let mut out = String::from(
        "GRIFO AGENT — DATABASE REGISTRY\nVersão do contrato: 1\n\n         Este arquivo descreve responsabilidades e estado real de implementação. Consulte Lifecycle de cada entrada.\n         Bancos em bkp/ nunca são inicializados como bancos ativos.\n\n"
    );
    for db in DATABASES {
        out.push_str(&format!(
            "ID: {}\nArquivo: {}\nEstado: {}\nResponsabilidade: {}\nDados proprietários: {}\n             Escritores: {}\nLeitores: {}\nReconstruível: {}\n\n",
            db.id, db.file_name, lifecycle_name(db.lifecycle), db.responsibility, db.owns,
            db.writer, db.reader, if db.rebuildable { "SIM — somente dados derivados" } else { "NÃO — preservar como dado permanente" }
        ));
    }
    out.push_str(
        "REGRA DE SEPARAÇÃO\nUm banco possui uma responsabilidade de domínio. A quantidade de          arquivos SQLite não é uma meta de otimização. Relações entre bancos devem ser explícitas,          documentadas e validadas pela camada Rust.\n\n         REGRA DE PRESERVAÇÃO\nNão mover, renomear, apagar, migrar ou recriar automaticamente          bancos existentes. Backup/quarentena requer operação explícita, backup consistente e          validação. Arquivos WAL/SHM pertencem ao ciclo de vida SQLite e não devem ser removidos          manualmente.\n"
    );
    out
}

/// Escreve o catálogo de responsabilidades em Database/DATABASE-CATALOG.txt.
pub fn write_catalog() -> std::io::Result<PathBuf> {
    prepare_layout()?;
    let path = database_dir().join("DATABASE-CATALOG.txt");
    fs::write(&path, render_registry())?;
    Ok(path)
}

/// Verifica se um caminho está dentro da quarentena.
pub fn is_quarantined(path: &Path) -> bool {
    path.starts_with(quarantine_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_unique_ids_and_files() {
        for (i, left) in DATABASES.iter().enumerate() {
            assert!(DATABASES
                .iter()
                .skip(i + 1)
                .all(|right| left.id != right.id));
        }
        assert!(DATABASES
            .iter()
            .any(|db| db.id == "trees" && db.lifecycle == Lifecycle::PerWorkspace));
        assert!(DATABASES
            .iter()
            .any(|db| db.id == "code-symbols" && db.rebuildable));
    }

    #[test]
    fn registry_marks_active_and_planned_databases_honestly() {
        let registry = render_registry();
        assert!(registry.contains("memory.sqlite3") && registry.contains("ATIVO"));
        assert!(!DATABASES
            .iter()
            .any(|db| db.lifecycle == Lifecycle::Planned));
        assert!(registry.contains("logical_indices.sqlite3"));
        assert!(registry.contains("Não mover, renomear, apagar"));
    }
}
