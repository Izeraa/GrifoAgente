//! Database Intelligence: inventário e documentação verificável dos bancos SQLite.
//!
//! Os bancos são a fonte técnica de verdade. Os arquivos TXT são relatórios derivados,
//! regeneráveis e nunca substituem os dados nem autorizam migrações.

use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::{Path, PathBuf};

const REGISTRY: &str = "DATABASE-REGISTRY.txt";
const RULES: &str = "DATABASE-RULES.txt";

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

fn collect_sqlite(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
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
            if name == "backups" || name == "bkp" || name == ".git" {
                continue;
            }
            collect_sqlite(&path, root, out)?;
        } else if path.file_name().and_then(|v| v.to_str()) == Some(crate::storage::paths::DB_MAIN) {
            // grifo.sqlite3 é legado desativado: nunca abrir nem inspecionar.
            continue;
        } else if matches!(path.extension().and_then(|v| v.to_str()), Some("sqlite") | Some("sqlite3") | Some("db")) {
            if path.starts_with(root) {
                // Apenas bancos com contrato versionado entram na inspeção completa.
                // Para os demais, lemos somente user_version; não enumeramos tabelas nem dados.
                let conn = Connection::open_with_flags(
                    &path,
                    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
                ).map_err(|e| format!("{}: {e}", path.display()))?;
                let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                drop(conn);
                if version == 1 {
                    out.push(path);
                }
            }
        }
    }
    Ok(())
}

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('\"', "\"\""))
}

/// Inspeciona um banco em modo somente leitura. Não cria tabelas, não executa migrações
/// e não modifica o arquivo analisado.
pub fn inspect_database(path: &Path) -> Result<String, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Não foi possível abrir {} em somente leitura: {e}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| format!("integrity_check: {e}"))?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("user_version: {e}"))?;
    let mut output = format!(
        "DATABASE INTELLIGENCE\nBanco: {}\nGerado: {}\nModo de inspeção: SOMENTE LEITURA\nuser_version: {}\nintegrity_check: {}\n\n",
        path.display(),
        now_utc(),
        version,
        integrity
    );
    let mut statement = conn.prepare(
        "SELECT type, name, tbl_name, COALESCE(sql, '') FROM sqlite_master
         WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name"
    ).map_err(|e| e.to_string())?;
    let objects = statement.query_map([], |row| Ok((
        row.get::<_, String>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, String>(2)?,
        row.get::<_, String>(3)?,
    ))).map_err(|e| e.to_string())?;
    for object in objects {
        let (kind, name, table, sql) = object.map_err(|e| e.to_string())?;
        output.push_str(&format!("## {kind}: {name}\nTabela associada: {table}\n"));
        if !sql.trim().is_empty() {
            output.push_str(&format!("SQL:\n{sql}\n"));
        }
        if kind == "table" {
            let pragma = format!("PRAGMA table_info({})", quote_identifier(&name));
            let mut columns = conn.prepare(&pragma).map_err(|e| e.to_string())?;
            let rows = columns.query_map([], |row| Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?,
            ))).map_err(|e| e.to_string())?;
            output.push_str("Colunas (nome | tipo | NOT NULL | padrão | PK):\n");
            for row in rows {
                let (column, ty, not_null, default, primary) = row.map_err(|e| e.to_string())?;
                output.push_str(&format!("- {column} | {ty} | {} | {} | {}\n",
                    if not_null != 0 { "sim" } else { "não" },
                    default.unwrap_or_else(|| "nenhum".into()),
                    if primary != 0 { "sim" } else { "não" }
                ));
            }
            let foreign = format!("PRAGMA foreign_key_list({})", quote_identifier(&name));
            let mut fk = conn.prepare(&foreign).map_err(|e| e.to_string())?;
            let rows = fk.query_map([], |row| Ok((
                row.get::<_, String>(2)?, row.get::<_, String>(3)?,
                row.get::<_, String>(4)?, row.get::<_, String>(5)?
            ))).map_err(|e| e.to_string())?;
            for row in rows {
                let (target, from, to, on_update) = row.map_err(|e| e.to_string())?;
                output.push_str(&format!("FK: {from} -> {target}.{to} (ON UPDATE {on_update})\n"));
            }
        }
        output.push('\n');
    }
    Ok(output)
}

fn now_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|v| v.as_secs()).unwrap_or(0);
    format!("unix:{seconds}")
}

fn doc_name(path: &Path) -> String {
    let stem = path.file_stem().and_then(|v| v.to_str()).unwrap_or("database");
    let safe: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    format!("DATABASE-{safe}.txt")
}

fn refresh_directory(database_dir: &Path) -> Result<usize, String> {
    private_dir(database_dir)?;
    let mut files = Vec::new();
    collect_sqlite(database_dir, database_dir, &mut files)?;
    files.sort();
    let mut registry = String::from(
        "GRIFO AGENT — REGISTRO DE BANCOS\n\n         Os bancos SQLite são a fonte técnica de verdade. Este registro é gerado automaticamente.\n         Não confunda histórico arquivado com estado operacional.\n         Bancos desconhecidos devem começar em somente leitura.\n\n",
    );
    let mut count = 0usize;
    for path in files {
        let relative = path.strip_prefix(database_dir).unwrap_or(&path);
        let label = relative.to_string_lossy();
        match inspect_database(&path) {
            Ok(report) => {
                registry.push_str(&format!("- {label} — INSPECIONADO\n"));
                private_write(&database_dir.join(doc_name(&path)), &report)?;
            }
            Err(error) => {
                registry.push_str(&format!("- {label} — FALHA NA INSPEÇÃO: {error}\n"));
                let report = format!(
                    "DATABASE INTELLIGENCE\nBanco: {}\nStatus: inspeção falhou\nModo tentado: somente leitura\nErro: {error}\n\nNão execute migrações ou alterações até investigar este arquivo.\n",
                    path.display()
                );
                private_write(&database_dir.join(doc_name(&path)), &report)?;
            }
        }
        count += 1;
    }
    registry.push_str(&format!("\nTotal inspecionado: {count}\n"));
    private_write(&database_dir.join(REGISTRY), &registry)?;
    private_write(&database_dir.join(RULES), RULES_TEXT)?;
    Ok(count)
}

const RULES_TEXT: &str = "GRIFO AGENT — REGRAS DE ACESSO A DATABASES\n\n1. Identificar o banco, projeto, finalidade e responsável antes de utilizá-lo.\n2. Bancos desconhecidos ou históricos começam em somente leitura.\n3. TXT de documentação é relatório derivado; o esquema SQLite real prevalece.\n4. Não executar migração sem backup consistente, verificado e plano de retorno.\n5. Não apagar bancos, tabelas, registros ou arquivos WAL/SHM por conveniência.\n6. Não tratar índices de código reconstruíveis como memória histórica permanente.\n7. Não misturar bancos de projetos diferentes sem relação explícita e autorizada.\n8. Histórico em Documentos/GrifoAgente é evidência antiga, não verdade atual.\n9. Consultar histórico não concede permissão para modificá-lo.\n10. Separar fatos observados, inferências, propostas e decisões confirmadas.\n";

/// Atualiza inventário e relatórios dos bancos centrais ativos.
pub fn initialize() -> Result<usize, String> {
    refresh_directory(&crate::storage::paths::data_dir())
}

/// Inspeciona a pasta Database de um workspace e grava os TXT ao lado dos bancos daquele projeto.
/// A pasta do projeto não é movida nem mesclada com o banco central.
pub fn refresh_project_databases(workspace: &Path) -> Result<usize, String> {
    let root = workspace.canonicalize().map_err(|e| format!("Workspace inválido: {e}"))?;
    refresh_directory(&root.join("Database"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        conn.execute_batch("CREATE TABLE sample(id INTEGER PRIMARY KEY, label TEXT NOT NULL); INSERT INTO sample(label) VALUES ('x');").unwrap();
        drop(conn);
        let before = fs::read(&path).unwrap();
        let report = inspect_database(&path).unwrap();
        let after = fs::read(&path).unwrap();
        assert!(report.contains("sample"));
        assert!(report.contains("label"));
        assert_eq!(before, after);
        let _ = fs::remove_dir_all(root);
    }    
    #[test]
    fn collection_skips_unversioned_legacy_databases() {
        let root = std::env::temp_dir().join(format!("grifo-db-version-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let legacy = root.join(format!("legacy.{}", "sqlite3"));
        let conn = Connection::open(&legacy).unwrap();
        conn.execute_batch("CREATE TABLE old_data(value TEXT);").unwrap();
        drop(conn);
        let active = root.join(format!("active.{}", "sqlite3"));
        let conn = Connection::open(&active).unwrap();
        conn.execute_batch("CREATE TABLE active_data(value TEXT); PRAGMA user_version=1;").unwrap();
        drop(conn);
        let mut files = Vec::new();
        collect_sqlite(&root, &root, &mut files).unwrap();
        assert_eq!(files, vec![active]);
        let _ = fs::remove_dir_all(root);
    }

}
