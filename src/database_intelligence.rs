//! Database Intelligence: documentação física e funcional verificável dos bancos SQLite.
//!
//! O SQLite é a fonte de verdade do schema. A documentação é derivada, privada e regenerável.
//! A inspeção é somente leitura; bancos sem versão reconhecida nunca são promovidos a ativos.

use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::{Path, PathBuf};

const REGISTRY: &str = "DATABASE-REGISTRY.txt";
const RULES: &str = "DATABASE-RULES.txt";
fn supported_schema_version(path: &Path) -> i64 {
    match path.file_name().and_then(|name| name.to_str()) {
        Some(name) if name == crate::storage::paths::DB_WORK_TASKS => 2,
        _ => 1,
    }
}
/// Primeira linha dos arquivos `+regras.txt` e `+FUNCOES.txt` GERADOS por este módulo. Um arquivo
/// cuja primeira linha seja outra (documentação curada ou verificada à mão) nunca é sobrescrito.
const GENERATED_RULES_HEADER: &str = "GRIFO AGENT — REGRAS DO BANCO";
const GENERATED_FUNCTIONS_HEADER: &str = "GRIFO AGENT — FUNÇÕES E FLUXOS DO BANCO";

fn private_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn private_write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        private_dir(parent)?;
    }
    fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn collect_sqlite(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{}: {error}", dir.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if matches!(name.as_str(), "backups" | "bkp" | ".git" | "specs") {
                continue;
            }
            collect_sqlite(&path, out)?;
        } else if path.file_name().and_then(|v| v.to_str()) == Some(crate::storage::paths::DB_MAIN)
        {
            // Banco monolítico legado: nunca abrir nem inspecionar.
            continue;
        } else if matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("sqlite") | Some("sqlite3") | Some("db")
        ) {
            out.push(path);
        }
    }
    Ok(())
}

fn open_read_only(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn user_version(path: &Path) -> Result<i64, String> {
    let conn = open_read_only(path)?;
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("user_version: {e}"))
}

fn quote_identifier(value: &str) -> String {
    format!("{0}{1}{0}", '"', value.replace('"', "\"\""))
}

fn now_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    format!("unix:{seconds}")
}

fn safe_component(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .collect()
}

/// Documentação versionada no repositório: docs/verdades/Database/<caminho relativo>/.
fn documentation_dir(database_dir: &Path, documentation_root: &Path, path: &Path) -> PathBuf {
    let relative = path.strip_prefix(database_dir).unwrap_or(path);
    let mut output = documentation_root.to_path_buf();
    if let Some(parent) = relative.parent() {
        for component in parent.components() {
            output.push(safe_component(&component.as_os_str().to_string_lossy()));
        }
    }
    output
}

fn semantic_spec(
    database_dir: &Path,
    path: &Path,
) -> Option<&'static crate::storage::catalog::DatabaseSpec> {
    let relative = path.strip_prefix(database_dir).ok()?;
    let file_name = relative.file_name()?.to_str()?;
    let parent = relative.parent()?;
    let is_central =
        database_dir == crate::storage::paths::data_dir() || database_dir == Path::new("Database");
    crate::storage::catalog::DATABASES.iter().find(|spec| {
        (is_central && parent.as_os_str().is_empty() && spec.file_name == file_name)
            || (spec.lifecycle == crate::storage::catalog::Lifecycle::PerWorkspace
                && ((spec.id == "trees" && parent == Path::new("trees"))
                    || (spec.id == "lego" && parent == Path::new("lego")))
                && file_name.ends_with(&format!(".{}", crate::storage::paths::TREE_EXTENSION)))
    })
}

fn lifecycle_text(spec: &crate::storage::catalog::DatabaseSpec) -> &'static str {
    match spec.lifecycle {
        crate::storage::catalog::Lifecycle::Active => "ATIVO",
        crate::storage::catalog::Lifecycle::Planned => "PLANEJADO",
        crate::storage::catalog::Lifecycle::PerWorkspace => "POR WORKSPACE",
        crate::storage::catalog::Lifecycle::Quarantine => "QUARENTENA",
    }
}

/// Relatório físico exato extraído do sqlite_master e dos PRAGMAs, sem ler registros de domínio.
pub fn inspect_database(path: &Path) -> Result<String, String> {
    let conn = open_read_only(path)?;
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| format!("integrity_check: {e}"))?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("user_version: {e}"))?;
    let expected_version = supported_schema_version(path);
    if version != expected_version {
        return Err(format!(
            "Schema version {version} não reconhecida para este banco; versão documentável: {expected_version}. Nenhuma alteração foi feita."
        ));
    }

    let fk_violations: Vec<String> = {
        let mut statement = conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(format!(
                    "tabela={} rowid={:?} parent={} fk_id={}",
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?
                ))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    let mut output = format!(
        "GRIFO AGENT — CONTRATO FÍSICO SQLITE\nBanco: {}\nGerado: {}\nInspeção: SOMENTE LEITURA\nuser_version: {}\nintegrity_check: {}\nforeign_key_check: {}\n\n",
        path.display(),
        now_utc(),
        version,
        integrity,
        if fk_violations.is_empty() { "sem violações" } else { "VIOLAÇÕES ENCONTRADAS" }
    );
    for violation in fk_violations {
        output.push_str(&format!("FK VIOLATION: {violation}\n"));
    }

    let mut statement = conn
        .prepare(
            "SELECT type, name, tbl_name, COALESCE(sql, '')
             FROM sqlite_master
             WHERE name NOT LIKE 'sqlite_%'
             ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 WHEN 'view' THEN 2 ELSE 3 END, name",
        )
        .map_err(|e| e.to_string())?;
    let objects = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for object in objects {
        let (kind, name, table, sql) = object.map_err(|e| e.to_string())?;
        output.push_str(&format!("\n## {kind}: {name}\nObjeto associado: {table}\n"));
        if !sql.trim().is_empty() {
            output.push_str(&format!("DDL:\n{sql}\n"));
        }
        if kind == "table" {
            let pragma = format!("PRAGMA table_info({})", quote_identifier(&name));
            let mut columns = conn.prepare(&pragma).map_err(|e| e.to_string())?;
            let rows = columns
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, i64>(5)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            output.push_str("Colunas (nome | tipo | NOT NULL | padrão | PK):\n");
            for row in rows {
                let (column, kind, not_null, default, primary) = row.map_err(|e| e.to_string())?;
                output.push_str(&format!(
                    "- {column} | {kind} | {} | {} | {}\n",
                    if not_null != 0 { "sim" } else { "não" },
                    default.unwrap_or_else(|| "nenhum".into()),
                    if primary != 0 { "sim" } else { "não" }
                ));
            }
            let foreign = format!("PRAGMA foreign_key_list({})", quote_identifier(&name));
            let mut fk = conn.prepare(&foreign).map_err(|e| e.to_string())?;
            let rows = fk
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, String>(7)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (target, from, to, on_update, on_delete, match_type) =
                    row.map_err(|e| e.to_string())?;
                output.push_str(&format!(
                    "FK: {from} -> {target}.{to} | ON UPDATE {on_update} | ON DELETE {on_delete} | MATCH {match_type}\n"
                ));
            }
            let indexes = format!("PRAGMA index_list({})", quote_identifier(&name));
            let mut index_statement = conn.prepare(&indexes).map_err(|e| e.to_string())?;
            let index_rows = index_statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for index in index_rows {
                let (index_name, unique, origin) = index.map_err(|e| e.to_string())?;
                output.push_str(&format!(
                    "ÍNDICE: {index_name} | unique={} | origem={origin}\n",
                    unique != 0
                ));
            }
        }
    }
    Ok(output)
}

fn render_rules(
    path: &Path,
    spec: Option<&crate::storage::catalog::DatabaseSpec>,
    version: Option<i64>,
) -> String {
    let mut out = format!(
        "GRIFO AGENT — REGRAS DO BANCO\nArquivo: {}\nGerado: {}\n",
        path.display(),
        now_utc()
    );
    if let Some(spec) = spec {
        out.push_str(&format!(
            "ID: {}\nEstado no catálogo: {}\nResponsabilidade declarada: {}\nDados proprietários declarados: {}\nReconstruível: {}\n",
            spec.id,
            lifecycle_text(spec),
            spec.responsibility,
            spec.owns,
            if spec.rebuildable { "SIM, dados derivados" } else { "NÃO, preservar" }
        ));
    } else {
        out.push_str("Estado: BANCO NÃO MAPEADO NO CATÁLOGO. Não presumir finalidade ou permissão de escrita.\n");
    }
    out.push_str(&format!(
        "user_version observada: {}\n\n",
        version.map_or_else(|| "indisponível".into(), |v| v.to_string())
    ));
    out.push_str(
        "REGRAS OPERACIONAIS\n\
         1. O banco é proprietário apenas dos dados explicitamente listados em seu contrato.\n\
         2. Usar o módulo Rust proprietário; não escrever diretamente em tabelas por conveniência.\n\
         3. Não inferir relações entre bancos como FKs físicas quando o SQLite não as declara.\n\
         4. Não migrar, apagar, renomear ou recriar banco existente sem backup consistente e plano aprovado.\n\
         5. Bancos desconhecidos, com versão não reconhecida ou inspeção incompleta permanecem bloqueados para escrita.\n\
         6. Bancos em Database/bkp e Database/backups não são bancos operacionais.\n\
         7. SQLite administra seus arquivos WAL/SHM; não removê-los manualmente.\n\
         8. TXT é documentação derivada; em divergência, registrar a diferença e validar o código antes de agir.\n\
         9. Distinguir dados permanentes de índices reconstruíveis; reconstruibilidade não autoriza apagamento automático.\n\
         10. Registrar separadamente fatos observados, inferências e decisões confirmadas.\n"
    );
    out
}

fn render_functions(path: &Path, spec: Option<&crate::storage::catalog::DatabaseSpec>) -> String {
    let mut out = format!(
        "GRIFO AGENT — FUNÇÕES E FLUXOS DO BANCO\nArquivo: {}\nGerado: {}\n\n",
        path.display(),
        now_utc()
    );
    if let Some(spec) = spec {
        out.push_str(&format!(
            "Módulo escritor declarado: {}\nMódulos leitores declarados: {}\n",
            spec.writer, spec.reader
        ));
        out.push_str(&format!(
            "Responsabilidade: {}\nTabelas proprietárias: {}\n\n",
            spec.responsibility, spec.owns
        ));
        out.push_str(
            "LIMITE DESTA DOCUMENTAÇÃO\n\
             Os módulos acima vêm do catálogo arquitetural. Esta lista não afirma que cada função interna foi rastreada individualmente.\n\
             Antes de uma alteração, conferir as funções públicas e privadas do módulo, seus chamadores, transações, endpoints e tratamento de erros no código Rust.\n\
             Relações por ID, caminho ou chave textual entre bancos devem ser descritas como referências lógicas, nunca como FK física sem confirmação no PRAGMA.\n"
        );
    } else {
        out.push_str(
            "Módulo responsável: NÃO IDENTIFICADO.\n\
             Não há mapeamento funcional confirmado para este banco. Identificar escritor, leitores e fluxos no código antes de utilizá-lo.\n"
        );
    }
    out
}

/// Só pode ser reescrito o arquivo que não existe ou que este gerador criou (primeira linha igual
/// ao cabeçalho genérico). Qualquer outro conteúdo, ou arquivo ilegível, é preservado.
fn may_overwrite_generated(path: &Path, generated_header: &str) -> bool {
    match fs::read_to_string(path) {
        Ok(text) => text.lines().next() == Some(generated_header),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

fn write_triplet(
    database_dir: &Path,
    documentation_root: &Path,
    path: &Path,
    sql: &str,
    spec: Option<&crate::storage::catalog::DatabaseSpec>,
    version: Option<i64>,
) -> Result<PathBuf, String> {
    let directory = documentation_dir(database_dir, documentation_root, path);
    private_dir(&directory)?;
    let relative = path.strip_prefix(database_dir).unwrap_or(path);
    let stem = relative
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("database");
    let stem = safe_component(stem);
    private_write(&directory.join(format!("{stem}+sql.txt")), sql)?;
    // `+sql.txt` é o contrato físico medido no banco: sempre regenerado. `+regras.txt` e
    // `+FUNCOES.txt` só são reescritos se ainda forem o texto genérico gerado aqui.
    let rules_path = directory.join(format!("{stem}+regras.txt"));
    if may_overwrite_generated(&rules_path, GENERATED_RULES_HEADER) {
        private_write(&rules_path, &render_rules(path, spec, version))?;
    }
    let functions_path = directory.join(format!("{stem}+FUNCOES.txt"));
    if may_overwrite_generated(&functions_path, GENERATED_FUNCTIONS_HEADER) {
        private_write(&functions_path, &render_functions(path, spec))?;
    }
    Ok(directory)
}

fn refresh_directory(database_dir: &Path, documentation_root: &Path) -> Result<usize, String> {
    private_dir(database_dir)?;
    private_dir(documentation_root)?;
    let mut files = Vec::new();
    collect_sqlite(database_dir, &mut files)?;
    files.sort();

    let mut registry = String::from(
        "GRIFO AGENT — DATABASE REGISTRY\n\n\
         Os bancos SQLite são a fonte técnica de verdade. A documentação é derivada.\n\
         Schemas conhecidos: user_version=1 nos bancos gerais e user_version=2 em work_tasks.sqlite3.\n\
         Bancos em bkp/, backups/ e grifo.sqlite3 legado são excluídos.\n\
         Os TXT ficam em docs/verdades/Database/, espelhando subpastas de origem.\n\n",
    );
    let total_files = files.len();
    let mut inspected = 0usize;
    for path in files {
        let relative = path.strip_prefix(database_dir).unwrap_or(&path);
        let label = relative.to_string_lossy();
        let spec = semantic_spec(database_dir, &path);
        match user_version(&path) {
            Ok(version) if version == supported_schema_version(&path) => match inspect_database(&path) {
                Ok(sql) => {
                    let docs = write_triplet(
                        database_dir,
                        documentation_root,
                        &path,
                        &sql,
                        spec,
                        Some(version),
                    )?;
                    registry.push_str(&format!(
                            "- {label}\n  estado: INSPECIONADO\n  user_version: {version}\n  finalidade: {}\n  documentação: {}\n",
                            spec.map_or("não mapeada", |value| value.responsibility),
                            docs.strip_prefix(database_dir).unwrap_or(&docs).display()
                        ));
                    inspected += 1;
                }
                Err(error) => {
                    let report = format!("INSPEÇÃO FALHOU\nBanco: {}\nErro: {error}\nNenhuma alteração foi feita no banco.\n", path.display());
                    let docs = write_triplet(
                        database_dir,
                        documentation_root,
                        &path,
                        &report,
                        spec,
                        Some(version),
                    )?;
                    registry.push_str(&format!(
                            "- {label}\n  estado: FALHA NA INSPEÇÃO\n  erro: {error}\n  documentação: {}\n",
                            docs.strip_prefix(database_dir).unwrap_or(&docs).display()
                        ));
                }
            },
            Ok(version) => {
                let report = format!(
                    "SCHEMA NÃO RECONHECIDO\nBanco: {}\nuser_version: {version}\nVersão documentável para este banco: {}\n\nA Database Intelligence não enumerou tabelas nem dados. Não migrar ou escrever neste banco até identificar seu contrato.\n",
                    path.display(),
                    supported_schema_version(&path)
                );
                let docs = write_triplet(
                    database_dir,
                    documentation_root,
                    &path,
                    &report,
                    spec,
                    Some(version),
                )?;
                registry.push_str(&format!(
                    "- {label}\n  estado: BLOQUEADO — versão não reconhecida\n  user_version: {version}\n  documentação: {}\n",
                    docs.strip_prefix(database_dir).unwrap_or(&docs).display()
                ));
            }
            Err(error) => {
                let report = format!(
                    "BANCO NÃO INSPECIONÁVEL\nBanco: {}\nErro: {error}\nNenhuma migração ou correção foi tentada.\n",
                    path.display()
                );
                let docs =
                    write_triplet(database_dir, documentation_root, &path, &report, spec, None)?;
                registry.push_str(&format!(
                    "- {label}\n  estado: ERRO DE LEITURA\n  erro: {error}\n  documentação: {}\n",
                    docs.strip_prefix(database_dir).unwrap_or(&docs).display()
                ));
            }
        }
        registry.push('\n');
    }
    registry.push_str(&format!(
        "Total de arquivos SQLite encontrados: {}\nSchemas inspecionados: {inspected}\n",
        total_files
    ));
    private_write(&documentation_root.join(REGISTRY), &registry)?;
    private_write(&documentation_root.join(RULES), RULES_TEXT)?;
    Ok(inspected)
}

const RULES_TEXT: &str = "GRIFO AGENT — REGRAS GERAIS DE DATABASES\n\n\
1. Identificar banco, projeto, finalidade e módulo proprietário antes de utilizá-lo.\n\
2. Bancos desconhecidos ou históricos começam em somente leitura.\n\
3. TXT de documentação é relatório derivado; o schema SQLite real prevalece.\n\
4. Não executar migração sem backup consistente, verificado e plano de retorno.\n\
5. Não apagar bancos, tabelas, registros ou arquivos WAL/SHM por conveniência.\n\
6. Não tratar índices de código reconstruíveis como memória histórica permanente.\n\
7. Não misturar bancos de projetos diferentes sem relação explícita e autorizada.\n\
8. Histórico externo é evidência antiga, não verdade atual.\n\
9. Consultar histórico não concede permissão para modificá-lo.\n\
10. Separar fatos observados, inferências, propostas e decisões confirmadas.\n\
11. Diferenciar work_tasks (missões do usuário) de tasks (jobs internos do scheduler).\n\
12. Diferenciar project_symbols de code_symbols e tree_functions de símbolos encontrados no código.\n\
13. Referências entre bancos por ID, path ou chave textual não são FKs físicas automaticamente.\n";

/// Atualiza inventário e relatórios dos bancos centrais ativos.
pub fn initialize() -> Result<usize, String> {
    let documentation_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/verdades/Database");
    refresh_directory(&crate::storage::paths::data_dir(), &documentation_root)
}

/// Inspeciona Database de um workspace e grava em docs/verdades/Database/workspaces/<nome>/.
pub fn refresh_project_databases(workspace: &Path) -> Result<usize, String> {
    let root = workspace
        .canonicalize()
        .map_err(|e| format!("Workspace inválido: {e}"))?;
    let workspace_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("workspace");
    let documentation_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs/verdades/Database/workspaces")
        .join(safe_component(workspace_name));
    refresh_directory(&root.join("Database"), &documentation_root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_schema_versions_are_selected_per_database() {
        assert_eq!(
            supported_schema_version(Path::new(crate::storage::paths::DB_WORK_TASKS)),
            2
        );
        assert_eq!(supported_schema_version(Path::new("projects.sqlite3")), 1);
    }

    #[test]
    fn identifier_quoting_escapes_quotes() {
        assert_eq!(quote_identifier("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn inspection_does_not_modify_database() {
        let root = std::env::temp_dir().join(format!("grifo-db-intel-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join(format!("test.{}", "sqlite3"));
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE sample(id INTEGER PRIMARY KEY, label TEXT NOT NULL);
             INSERT INTO sample(label) VALUES ('x');
             PRAGMA user_version=1;",
        )
        .unwrap();
        drop(conn);
        let before = fs::read(&path).unwrap();
        let report = inspect_database(&path).unwrap();
        let after = fs::read(&path).unwrap();
        assert!(report.contains("sample"));
        assert!(report.contains("label"));
        assert!(report.contains("foreign_key_check"));
        assert_eq!(before, after);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn collection_finds_supported_and_unsupported_files_without_opening_them() {
        let root = std::env::temp_dir().join(format!("grifo-db-collect-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("trees")).unwrap();
        fs::create_dir_all(root.join("bkp")).unwrap();
        fs::write(
            root.join(format!("known.{}", "sqlite3")),
            b"not opened during collection",
        )
        .unwrap();
        fs::write(
            root.join("trees")
                .join(format!("Other.{}", crate::storage::paths::TREE_EXTENSION)),
            b"not opened during collection",
        )
        .unwrap();
        fs::write(
            root.join("bkp").join(format!("old.{}", "sqlite3")),
            b"quarantine",
        )
        .unwrap();
        fs::write(root.join(crate::storage::paths::DB_MAIN), b"legacy").unwrap();
        let mut files = Vec::new();
        collect_sqlite(&root, &mut files).unwrap();
        files.sort();
        assert_eq!(files.len(), 2);
        assert!(files.iter().any(|path| path
            .file_name()
            .is_some_and(|name| name == format!("known.{}", "sqlite3").as_str())));
        assert!(files.iter().any(|path| path.file_name().is_some_and(
            |name| name == format!("Other.{}", crate::storage::paths::TREE_EXTENSION).as_str()
        )));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn documentation_paths_do_not_collide_for_same_tree_filename() {
        let root = Path::new("/tmp/Grifo/Database");
        let docs = Path::new("/tmp/Grifo/docs/verdades/Database");
        let first = documentation_dir(
            root,
            docs,
            &root.join("trees").join(format!(
                "ProjetoA.{}",
                crate::storage::paths::TREE_EXTENSION
            )),
        );
        let second = documentation_dir(
            root,
            docs,
            &root.join("trees").join(format!(
                "ProjetoB.{}",
                crate::storage::paths::TREE_EXTENSION
            )),
        );
        assert_eq!(first, docs.join("trees"));
        assert_eq!(second, docs.join("trees"));
    }

    #[test]
    fn rules_and_functions_separate_observed_schema_from_semantics() {
        let root = Path::new("Database");
        let path = root.join(crate::storage::paths::DB_WORK_TASKS);
        let spec = semantic_spec(root, &path);
        let rules = render_rules(&path, spec, Some(1));
        let functions = render_functions(&path, spec);
        assert!(rules.contains("ATIVO"));
        assert!(functions.contains("ant_hat.rs"));
        assert!(functions.contains("não afirma que cada função interna foi rastreada"));

        let workspace_db = Path::new("/tmp/workspace/Database");
        assert!(semantic_spec(
            workspace_db,
            &workspace_db.join(crate::storage::paths::DB_TASKS)
        )
        .is_none());
        assert!(semantic_spec(
            Path::new("/tmp/grifo/Database"),
            &Path::new("/tmp/grifo/Database/trees")
                .join(format!("Projeto.{}", crate::storage::paths::TREE_EXTENSION))
        )
        .is_some());
    }

    #[test]
    fn only_generated_documentation_may_be_overwritten() {
        let root = std::env::temp_dir().join(format!("grifo-db-owner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let missing = root.join("nao-existe.txt");
        let generic = root.join("generico.txt");
        let curated = root.join("curado.txt");
        let binary = root.join("binario.txt");
        fs::write(&generic, format!("{GENERATED_RULES_HEADER}\nArquivo: x\n")).unwrap();
        fs::write(
            &curated,
            "GRIFO AGENT — REGRAS DO BANCO (VERDADES VERIFICADAS)\nconteudo\n",
        )
        .unwrap();
        fs::write(&binary, b"\xff\xfe\x00\x80").unwrap();
        assert!(may_overwrite_generated(&missing, GENERATED_RULES_HEADER));
        assert!(may_overwrite_generated(&generic, GENERATED_RULES_HEADER));
        assert!(!may_overwrite_generated(&curated, GENERATED_RULES_HEADER));
        assert!(!may_overwrite_generated(&binary, GENERATED_RULES_HEADER));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn triplet_refreshes_sql_but_preserves_curated_rules_and_functions() {
        let root = std::env::temp_dir().join(format!("grifo-db-triplet-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let data = root.join("Database");
        let docs = root.join("docs");
        fs::create_dir_all(&data).unwrap();
        let db = data.join(crate::storage::paths::DB_WORK_TASKS);

        let directory = write_triplet(&data, &docs, &db, "SQL 1", None, Some(1)).unwrap();
        let rules = directory.join("work_tasks+regras.txt");
        let functions = directory.join("work_tasks+FUNCOES.txt");
        assert!(fs::read_to_string(&rules)
            .unwrap()
            .starts_with(GENERATED_RULES_HEADER));
        assert!(fs::read_to_string(&functions)
            .unwrap()
            .starts_with(GENERATED_FUNCTIONS_HEADER));

        fs::write(
            &rules,
            "GRIFO AGENT — REGRAS DO BANCO (VERDADES VERIFICADAS)\ncurado\n",
        )
        .unwrap();
        fs::write(
            &functions,
            "GRIFO AGENT — FUNÇÕES E FLUXOS DO BANCO (VERDADES VERIFICADAS)\ncurado\n",
        )
        .unwrap();
        write_triplet(&data, &docs, &db, "SQL 2", None, Some(1)).unwrap();

        assert_eq!(
            fs::read_to_string(directory.join("work_tasks+sql.txt")).unwrap(),
            "SQL 2"
        );
        assert!(fs::read_to_string(&rules).unwrap().contains("curado"));
        assert!(fs::read_to_string(&functions).unwrap().contains("curado"));
        let _ = fs::remove_dir_all(root);
    }

    fn assert_verified_triplet(dir: &Path, stem: &str) {
        let sql_path = dir.join(format!("{stem}+sql.txt"));
        let rules_path = dir.join(format!("{stem}+regras.txt"));
        let functions_path = dir.join(format!("{stem}+FUNCOES.txt"));

        let sql = fs::read_to_string(&sql_path)
            .unwrap_or_else(|e| panic!("Falta {}: {e}", sql_path.display()));
        let documented_version = sql
            .lines()
            .find_map(|line| line.strip_prefix("user_version: "))
            .and_then(|value| value.parse::<i64>().ok());
        let expected_version = if stem == "work_tasks" { 2 } else { 1 };
        assert!(
            sql.starts_with("GRIFO AGENT — CONTRATO FÍSICO SQLITE")
                && documented_version == Some(expected_version)
                && sql.contains("integrity_check: ok"),
            "{} precisa conter contrato físico validado (user_version={} e integrity_check=ok)",
            sql_path.display(),
            expected_version
        );

        let rules = fs::read_to_string(&rules_path)
            .unwrap_or_else(|e| panic!("Falta {}: {e}", rules_path.display()));
        let rules_first = rules.lines().next().unwrap_or("");
        assert!(
            !rules.trim().is_empty() && rules_first != GENERATED_RULES_HEADER,
            "{} precisa estar verificado/curado (não pode ser apenas o cabeçalho genérico)",
            rules_path.display()
        );

        let functions = fs::read_to_string(&functions_path)
            .unwrap_or_else(|e| panic!("Falta {}: {e}", functions_path.display()));
        let functions_first = functions.lines().next().unwrap_or("");
        assert!(
            !functions.trim().is_empty() && functions_first != GENERATED_FUNCTIONS_HEADER,
            "{} precisa estar verificado/curado (não pode ser apenas o cabeçalho genérico)",
            functions_path.display()
        );
    }

    #[test]
    fn every_cataloged_database_has_verified_truth_triplet() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let docs_root = manifest.join("docs/verdades/Database");
        let trees_docs = docs_root.join("trees");

        for spec in crate::storage::catalog::DATABASES {
            match spec.lifecycle {
                crate::storage::catalog::Lifecycle::Active => {
                    if spec.file_name.contains("<arquivo>") {
                        // Coleções de bancos por arquivo usam um trio-modelo no subdiretório
                        // correspondente, não um trio por cada nome dinâmico de loja.
                        let relative = Path::new(spec.file_name);
                        let parent = relative.parent().unwrap_or_else(|| Path::new(""));
                        let docs_dir = docs_root.join(parent);
                        let model = format!(
                            "_modelo-{}-v1",
                            parent
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("database")
                        );
                        assert_verified_triplet(&docs_dir, &model);
                    } else {
                        let stem = Path::new(spec.file_name)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .expect("nome de banco inválido no catálogo");
                        assert_verified_triplet(&docs_root, stem);
                    }
                }
                crate::storage::catalog::Lifecycle::PerWorkspace => {
                    assert_verified_triplet(&trees_docs, "_modelo-tree-v1");
                }
                crate::storage::catalog::Lifecycle::Planned
                | crate::storage::catalog::Lifecycle::Quarantine => {}
            }
        }

        let db_dir = manifest.join("Database");
        if db_dir.is_dir() {
            for entry in fs::read_dir(&db_dir).unwrap().flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let ext = path.extension().and_then(|v| v.to_str());
                if !matches!(ext, Some("sqlite") | Some("sqlite3") | Some("db")) {
                    continue;
                }
                let file_name = path.file_name().and_then(|v| v.to_str()).unwrap_or("");
                if file_name == crate::storage::paths::DB_MAIN {
                    continue;
                }
                assert!(
                    crate::storage::catalog::DATABASES.iter().any(|spec| {
                        spec.lifecycle == crate::storage::catalog::Lifecycle::Active
                            && spec.file_name == file_name
                    }),
                    "Arquivo {} em Database/ não está cadastrado como ativo em catalog::DATABASES",
                    file_name
                );
            }
        }
    }
}
