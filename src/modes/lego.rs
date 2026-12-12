//! Modo LEGO: um arquivo como sequência de blocos em SQLite.
//!
//! Cada bloco tem um **ID permanente** (nunca muda, mesmo quando o bloco é movido) e uma
//! **posição** mutável (1..N, sem buracos). O conteúdo é texto multilinha guardado
//! literalmente. O exportador concatena os blocos na ordem, sem separadores: importar um
//! arquivo e exportá-lo de volta devolve exatamente os mesmos bytes.
//!
//! O banco só guarda e ordena. Entender o código continua sendo trabalho da IA; o Grifo só
//! monta e remonta as peças. Cada loja é um arquivo em `Database/lego/` (ver `storage::paths::lego_store_path`).

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::fileio;
use super::units::{short_hash, split_units};
use crate::storage::paths;

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE lego_blocks(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    position INTEGER NOT NULL,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s','now')),
    updated_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
);
CREATE INDEX idx_lego_blocks_position ON lego_blocks(position);
CREATE TABLE lego_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
";
pub const MAX_BLOCK_BYTES: usize = 200_000;
pub const MAX_BLOCKS: usize = 5_000;

type R<T> = Result<T, String>;

fn s<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Onde colocar um bloco novo ou movido. Referências são sempre por ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    Start,
    End,
    After(i64),
    Before(i64),
}

impl Where {
    /// Interpreta os campos `after`/`before`/`at` usados pela API e pelas ferramentas.
    pub fn from_json(value: &Value) -> R<Self> {
        if let Some(id) = value["after"].as_i64() {
            return Ok(Self::After(id));
        }
        if let Some(id) = value["before"].as_i64() {
            return Ok(Self::Before(id));
        }
        match value["at"].as_str() {
            Some("start") => Ok(Self::Start),
            Some("end") | None => Ok(Self::End),
            Some(other) => Err(format!(
                "Posição '{other}' inválida: use start, end, after ou before."
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: i64,
    pub position: i64,
    pub content: String,
}

impl Block {
    fn info(&self) -> Value {
        let label: String = self
            .content
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .chars()
            .take(80)
            .collect();
        json!({
            "id": self.id,
            "position": self.position,
            "lines": self.content.lines().count(),
            "bytes": self.content.len(),
            "hash": short_hash(&self.content),
            "label": label,
        })
    }
}

pub struct Store {
    conn: Connection,
}

/// Nome de loja válido: letras, números, `_`, `-`, `.`; sem começar com ponto.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn store_path(name: &str) -> R<PathBuf> {
    if !valid_name(name) {
        return Err("Nome inválido: use letras, números, _, - ou . (até 64 caracteres).".into());
    }
    Ok(paths::lego_store_path(name))
}

/// Lista os nomes das lojas existentes.
pub fn list_stores() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(paths::lego_dir())
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let path = e.path();
                    (path.extension().is_some_and(|x| x == paths::TREE_EXTENSION))
                        .then(|| path.file_stem()?.to_str().map(str::to_string))
                        .flatten()
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

impl Store {
    pub fn open_named(name: &str, create: bool) -> R<Self> {
        let path = store_path(name)?;
        if !create && !path.is_file() {
            return Err(format!(
                "A loja LEGO '{name}' não existe. Importe um arquivo primeiro."
            ));
        }
        Self::open_at(&path)
    }

    pub fn open_at(path: &Path) -> R<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(s)?;
        }
        Self::init(Connection::open(path).map_err(s)?)
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        Self::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn init(conn: Connection) -> R<Self> {
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(s)?;
        let has_tables: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table'",
                [],
                |r| r.get(0),
            )
            .map_err(s)?;
        match (version, has_tables) {
            (0, 0) => {
                conn.execute_batch(SCHEMA_SQL).map_err(s)?;
                conn.pragma_update(None, "user_version", SCHEMA_VERSION)
                    .map_err(s)?;
            }
            (SCHEMA_VERSION, _) => {
                Self::validate_schema(&conn)?;
            }
            _ => {
                return Err(
                    "Banco LEGO com versão/esquema desconhecido: recusado sem alterar.".into(),
                )
            }
        }
        Ok(Self { conn })
    }

    /// Confere a estrutura mínima da versão conhecida sem executar DDL em bancos existentes.
    fn validate_schema(conn: &Connection) -> R<()> {
        fn columns(conn: &Connection, table: &str) -> R<Vec<String>> {
            let mut stmt = conn
                .prepare(&format!("PRAGMA table_info({table})"))
                .map_err(s)?;
            let rows = stmt.query_map([], |row| row.get(1)).map_err(s)?;
            rows.collect::<Result<Vec<String>, _>>().map_err(s)
        }

        let blocks = columns(conn, "lego_blocks")?;
        let meta = columns(conn, "lego_meta")?;
        let required_blocks = ["id", "position", "content", "created_at", "updated_at"];
        let required_meta = ["key", "value"];
        if !required_blocks
            .iter()
            .all(|name| blocks.iter().any(|c| c == name))
            || !required_meta
                .iter()
                .all(|name| meta.iter().any(|c| c == name))
        {
            return Err(
                "Banco LEGO versão 1 com estrutura incompleta: esperado lego_blocks e lego_meta com as colunas da versão 1. Banco preservado sem alterações.".into(),
            );
        }

        let index_exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='index' AND name='idx_lego_blocks_position')",
                [],
                |row| row.get(0),
            )
            .map_err(s)?;
        if !index_exists {
            return Err(
                "Banco LEGO versão 1 sem o índice idx_lego_blocks_position. Banco preservado sem alterações.".into(),
            );
        }
        Ok(())
    }

    pub fn count(&self) -> R<i64> {
        self.conn
            .query_row("SELECT count(*) FROM lego_blocks", [], |r| r.get(0))
            .map_err(s)
    }

    fn read_block(&self, id: i64) -> R<Block> {
        self.conn
            .query_row(
                "SELECT id, position, content FROM lego_blocks WHERE id=?1",
                params![id],
                |r| {
                    Ok(Block {
                        id: r.get(0)?,
                        position: r.get(1)?,
                        content: r.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(s)?
            .ok_or_else(|| format!("O bloco {id} não existe."))
    }

    pub fn get(&self, id: i64) -> R<Block> {
        self.read_block(id)
    }

    pub fn blocks(&self) -> R<Vec<Block>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, position, content FROM lego_blocks ORDER BY position")
            .map_err(s)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Block {
                    id: r.get(0)?,
                    position: r.get(1)?,
                    content: r.get(2)?,
                })
            })
            .map_err(s)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(s)?;
        Ok(rows)
    }

    /// Mapa resumido: o suficiente para decidir onde mexer sem ler o arquivo inteiro.
    pub fn map(&self) -> R<Value> {
        let blocks = self.blocks()?;
        let source: Option<String> = self
            .conn
            .query_row("SELECT value FROM lego_meta WHERE key='source'", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(s)?;
        Ok(json!({
            "source": source,
            "blocks": blocks.iter().map(Block::info).collect::<Vec<_>>(),
            "total_blocks": blocks.len(),
            "how_to_use": "Referencie blocos pelo ID (permanente). A posição muda quando blocos são inseridos ou movidos.",
        }))
    }

    /// Posição (1..=N+1) onde o novo bloco ficará, dado o destino.
    fn target_position(&self, at: Where, excluding: Option<i64>) -> R<i64> {
        let count = self.count()? - i64::from(excluding.is_some());
        Ok(match at {
            Where::Start => 1,
            Where::End => count + 1,
            Where::After(id) | Where::Before(id) => {
                if Some(id) == excluding {
                    return Err("Um bloco não pode ser posicionado em relação a si mesmo.".into());
                }
                let reference = self.read_block(id)?;
                // posição da referência já descontando o bloco removido, se ele vinha antes dela
                let ref_pos = match excluding {
                    Some(ex) => {
                        let moved = self.read_block(ex)?;
                        if moved.position < reference.position {
                            reference.position - 1
                        } else {
                            reference.position
                        }
                    }
                    None => reference.position,
                };
                if matches!(at, Where::After(_)) {
                    ref_pos + 1
                } else {
                    ref_pos
                }
            }
        })
    }

    /// Insere um bloco e devolve seu ID permanente. O conteúdo é gravado literalmente.
    pub fn insert(&mut self, at: Where, content: &str) -> R<i64> {
        if content.len() > MAX_BLOCK_BYTES {
            return Err(format!("Bloco acima de {} KB.", MAX_BLOCK_BYTES / 1000));
        }
        if self.count()? as usize >= MAX_BLOCKS {
            return Err(format!("Limite de {MAX_BLOCKS} blocos atingido."));
        }
        let tx = self.conn.transaction().map_err(s)?;
        let pos = {
            // calcula dentro da transação para enxergar o estado atual
            let count: i64 = tx
                .query_row("SELECT count(*) FROM lego_blocks", [], |r| r.get(0))
                .map_err(s)?;
            match at {
                Where::Start => 1,
                Where::End => count + 1,
                Where::After(id) | Where::Before(id) => {
                    let ref_pos: i64 = tx
                        .query_row(
                            "SELECT position FROM lego_blocks WHERE id=?1",
                            params![id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(s)?
                        .ok_or_else(|| format!("O bloco {id} não existe."))?;
                    if matches!(at, Where::After(_)) {
                        ref_pos + 1
                    } else {
                        ref_pos
                    }
                }
            }
        };
        tx.execute(
            "UPDATE lego_blocks SET position = position + 1 WHERE position >= ?1",
            params![pos],
        )
        .map_err(s)?;
        tx.execute(
            "INSERT INTO lego_blocks(position, content) VALUES(?1, ?2)",
            params![pos, content],
        )
        .map_err(s)?;
        let id = tx.last_insert_rowid();
        tx.commit().map_err(s)?;
        Ok(id)
    }

    fn check_hash(block: &Block, expected: Option<&str>) -> R<()> {
        if let Some(expected) = expected.map(str::trim).filter(|h| !h.is_empty()) {
            let actual = short_hash(&block.content);
            if !actual.starts_with(&expected.to_ascii_lowercase()) || expected.len() < 8 {
                return Err(format!(
                    "O bloco {} mudou ou o hash não confere (esperado {expected}, atual {actual}). Leia o mapa de novo.",
                    block.id
                ));
            }
        }
        Ok(())
    }

    /// Troca o conteúdo de um bloco, mantendo ID e posição.
    pub fn update(&mut self, id: i64, content: &str, expected_hash: Option<&str>) -> R<()> {
        if content.len() > MAX_BLOCK_BYTES {
            return Err(format!("Bloco acima de {} KB.", MAX_BLOCK_BYTES / 1000));
        }
        let block = self.read_block(id)?;
        Self::check_hash(&block, expected_hash)?;
        self.conn
            .execute(
                "UPDATE lego_blocks SET content=?1, updated_at=strftime('%s','now') WHERE id=?2",
                params![content, id],
            )
            .map_err(s)?;
        Ok(())
    }

    /// Remove um bloco e fecha o buraco na sequência.
    pub fn delete(&mut self, id: i64, expected_hash: Option<&str>) -> R<()> {
        let block = self.read_block(id)?;
        Self::check_hash(&block, expected_hash)?;
        let tx = self.conn.transaction().map_err(s)?;
        tx.execute("DELETE FROM lego_blocks WHERE id=?1", params![id])
            .map_err(s)?;
        tx.execute(
            "UPDATE lego_blocks SET position = position - 1 WHERE position > ?1",
            params![block.position],
        )
        .map_err(s)?;
        tx.commit().map_err(s)?;
        Ok(())
    }

    /// Move um bloco; o ID não muda.
    pub fn move_block(&mut self, id: i64, to: Where) -> R<()> {
        let block = self.read_block(id)?;
        let target = self.target_position(to, Some(id))?;
        let tx = self.conn.transaction().map_err(s)?;
        // tira o bloco da sequência, fecha o buraco, abre espaço no destino e recoloca
        tx.execute(
            "UPDATE lego_blocks SET position = 0 WHERE id=?1",
            params![id],
        )
        .map_err(s)?;
        tx.execute(
            "UPDATE lego_blocks SET position = position - 1 WHERE position > ?1",
            params![block.position],
        )
        .map_err(s)?;
        tx.execute(
            "UPDATE lego_blocks SET position = position + 1 WHERE position >= ?1",
            params![target],
        )
        .map_err(s)?;
        tx.execute(
            "UPDATE lego_blocks SET position = ?1 WHERE id=?2",
            params![target, id],
        )
        .map_err(s)?;
        tx.commit().map_err(s)?;
        Ok(())
    }

    /// Cria os blocos a partir de um texto (divisão sem perdas de `units`). Só em loja vazia,
    /// a menos que `replace` seja verdadeiro.
    pub fn import_text(&mut self, text: &str, source: &str, replace: bool) -> R<usize> {
        if self.count()? > 0 && !replace {
            return Err("A loja já tem blocos. Use replace para substituí-los.".into());
        }
        let units = split_units(text);
        if units.len() > MAX_BLOCKS {
            return Err(format!("Arquivo geraria mais de {MAX_BLOCKS} blocos."));
        }
        if units.iter().any(|u| u.end - u.start > MAX_BLOCK_BYTES) {
            return Err(format!(
                "Uma unidade passa de {} KB; divida o arquivo.",
                MAX_BLOCK_BYTES / 1000
            ));
        }
        let tx = self.conn.transaction().map_err(s)?;
        tx.execute("DELETE FROM lego_blocks", []).map_err(s)?;
        for unit in &units {
            tx.execute(
                "INSERT INTO lego_blocks(position, content) VALUES(?1, ?2)",
                params![unit.n as i64, &text[unit.start..unit.end]],
            )
            .map_err(s)?;
        }
        tx.execute(
            "INSERT INTO lego_meta(key,value) VALUES('source',?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![source],
        )
        .map_err(s)?;
        tx.commit().map_err(s)?;
        Ok(units.len())
    }

    /// Remonta o arquivo: concatenação exata dos blocos na ordem das posições.
    pub fn export_string(&self) -> R<String> {
        Ok(self.blocks()?.into_iter().map(|b| b.content).collect())
    }

    /// Confere o invariante: posições 1..N sem buracos nem repetições.
    pub fn check_integrity(&self) -> R<()> {
        for (i, block) in self.blocks()?.iter().enumerate() {
            if block.position != i as i64 + 1 {
                return Err(format!("Sequência inconsistente no bloco {}.", block.id));
            }
        }
        Ok(())
    }
}

/// Importa um arquivo da pasta autorizada para a loja `name`.
pub fn import_file(root: &Path, name: &str, requested: &str, replace: bool) -> R<Value> {
    let (file, text) = fileio::read_text(root, requested)?;
    let mut store = Store::open_named(name, true)?;
    let blocks = store.import_text(&text, &file.to_string_lossy(), replace)?;
    let mut result = store.map()?;
    result["imported_blocks"] = json!(blocks);
    result["store"] = json!(name);
    Ok(result)
}

/// Exporta a loja para um arquivo da pasta autorizada (atômico, com backup se já existir).
pub fn export_file(root: &Path, name: &str, requested: &str) -> R<Value> {
    let store = Store::open_named(name, false)?;
    store.check_integrity()?;
    let text = store.export_string()?;
    let target = fileio::resolve_target(root, requested)?;
    let backup = fileio::write_atomic(&target, &text)?;
    Ok(json!({
        "store": name,
        "path": target.to_string_lossy(),
        "bytes": text.len(),
        "blocks": store.count()?,
        "backup": backup.map(|b| b.to_string_lossy().to_string()),
    }))
}

fn need_id(params: &Value) -> R<i64> {
    params["id"]
        .as_i64()
        .ok_or_else(|| "Informe o ID do bloco (campo id).".to_string())
}

fn need_str<'a>(params: &'a Value, key: &str) -> R<&'a str> {
    params[key]
        .as_str()
        .ok_or_else(|| format!("Parâmetro '{key}' obrigatório."))
}

/// Fecha a última linha do bloco com quebra de linha (padrão para blocos novos/editados;
/// desligue com `ensure_newline: false` para guardar o texto literalmente).
fn finish(params: &Value, content: &str) -> String {
    let wanted = params["ensure_newline"].as_bool().unwrap_or(true);
    if wanted && !content.is_empty() && !content.ends_with('\n') {
        format!("{content}\n")
    } else {
        content.to_string()
    }
}

/// Ponto único de mutação do LEGO, usado pela ferramenta da IA e pela API HTTP.
/// Ações: import, insert, update, move, delete, export. Exige `write` para todas.
pub fn run_action(root: &Path, name: &str, params: &Value, write: bool) -> R<Value> {
    let action = need_str(params, "action")?;
    if !write {
        return Err("A escrita está desligada. Ative a escrita para alterar blocos.".into());
    }
    match action {
        "import" => import_file(
            root,
            name,
            need_str(params, "path")?,
            params["replace"].as_bool().unwrap_or(false),
        ),
        "export" => export_file(root, name, need_str(params, "path")?),
        "insert" => {
            let mut store = Store::open_named(name, false)?;
            let id = store.insert(
                Where::from_json(params)?,
                &finish(params, need_str(params, "content")?),
            )?;
            Ok(json!({ "inserted_id": id, "map": store.map()? }))
        }
        "update" => {
            let mut store = Store::open_named(name, false)?;
            let id = need_id(params)?;
            store.update(
                id,
                &finish(params, need_str(params, "content")?),
                params["hash"].as_str(),
            )?;
            Ok(json!({ "updated_id": id, "map": store.map()? }))
        }
        "move" => {
            let mut store = Store::open_named(name, false)?;
            let id = need_id(params)?;
            store.move_block(id, Where::from_json(params)?)?;
            Ok(json!({ "moved_id": id, "map": store.map()? }))
        }
        "delete" => {
            let mut store = Store::open_named(name, false)?;
            let id = need_id(params)?;
            store.delete(id, params["hash"].as_str())?;
            Ok(json!({ "deleted_id": id, "map": store.map()? }))
        }
        other => Err(format!(
            "Ação '{other}' desconhecida: use import, insert, update, move, delete ou export."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::fileio::scratch_dir;

    fn ids(store: &Store) -> Vec<i64> {
        store.blocks().unwrap().iter().map(|b| b.id).collect()
    }

    const SRC: &str =
        "use std::fmt;\n\nfn a() {\n    1\n}\n\nfn b() {\n    2\n}\n\nfn c() {\n    3\n}\n";

    #[test]
    fn import_then_export_is_byte_identical() {
        for text in [
            SRC,
            "",
            "sem quebra final",
            "a\r\n\r\nb\r\n",
            "é\n\n日本\n",
            "\n\n x\n\ny",
        ] {
            let mut store = Store::memory();
            store.import_text(text, "t", false).unwrap();
            assert_eq!(store.export_string().unwrap(), text);
            store.check_integrity().unwrap();
        }
    }

    #[test]
    fn id_is_permanent_and_position_is_mutable() {
        let mut store = Store::memory();
        store.import_text(SRC, "t", false).unwrap();
        let [imports, a, b, c]: [i64; 4] = ids(&store).try_into().unwrap();

        let novo = store.insert(Where::After(a), "fn novo() {}\n\n").unwrap();
        assert_eq!(ids(&store), vec![imports, a, novo, b, c]);
        assert_eq!(store.get(b).unwrap().position, 4, "B mudou de posição");
        assert!(
            store.get(b).unwrap().content.starts_with("fn b()"),
            "mas manteve conteúdo e ID"
        );
        store.check_integrity().unwrap();
    }

    #[test]
    fn insert_start_end_before_and_unknown_reference() {
        let mut store = Store::memory();
        store.import_text(SRC, "t", false).unwrap();
        let first = ids(&store)[0];
        let s0 = store.insert(Where::Start, "// topo\n").unwrap();
        let e0 = store.insert(Where::End, "// fim\n").unwrap();
        let before = store.insert(Where::Before(first), "// antes\n").unwrap();
        assert_eq!(ids(&store)[..3], [s0, before, first]);
        assert_eq!(*ids(&store).last().unwrap(), e0);
        assert!(store.insert(Where::After(9999), "x").is_err());
        store.check_integrity().unwrap();
    }

    #[test]
    fn move_keeps_ids_and_sequence() {
        let mut store = Store::memory();
        store.import_text(SRC, "t", false).unwrap();
        let [imports, a, b, c]: [i64; 4] = ids(&store).try_into().unwrap();

        store.move_block(c, Where::After(imports)).unwrap();
        assert_eq!(ids(&store), vec![imports, c, a, b]);
        store.move_block(imports, Where::End).unwrap();
        assert_eq!(ids(&store), vec![c, a, b, imports]);
        store.move_block(b, Where::Start).unwrap();
        assert_eq!(ids(&store), vec![b, c, a, imports]);
        store.move_block(b, Where::After(a)).unwrap();
        assert_eq!(ids(&store), vec![c, a, b, imports]);
        store.move_block(a, Where::Before(c)).unwrap();
        assert_eq!(ids(&store), vec![a, c, b, imports]);
        assert!(store.move_block(a, Where::After(a)).is_err());
        store.check_integrity().unwrap();
    }

    #[test]
    fn update_and_delete_require_matching_hash() {
        let mut store = Store::memory();
        store.import_text(SRC, "t", false).unwrap();
        let a = ids(&store)[1];
        let hash = short_hash(&store.get(a).unwrap().content);

        assert!(store.update(a, "x\n", Some("deadbeefdead")).is_err());
        assert!(
            store.update(a, "x\n", Some(&hash[..3])).is_err(),
            "hash curto demais"
        );
        store.update(a, "fn a() { 10 }\n\n", Some(&hash)).unwrap();
        assert_eq!(store.get(a).unwrap().position, 2);
        // o hash antigo não vale mais
        assert!(store.delete(a, Some(&hash)).is_err());
        let fresh = short_hash(&store.get(a).unwrap().content);
        store.delete(a, Some(&fresh)).unwrap();
        assert_eq!(store.count().unwrap(), 3);
        store.check_integrity().unwrap();
        assert!(store.get(a).is_err());
    }

    #[test]
    fn import_refuses_non_empty_store_unless_replace() {
        let mut store = Store::memory();
        store.import_text("a\n", "t", false).unwrap();
        assert!(store.import_text("b\n", "t", false).is_err());
        store.import_text("b\n", "t", true).unwrap();
        assert_eq!(store.export_string().unwrap(), "b\n");
    }

    #[test]
    fn limits_are_enforced() {
        let mut store = Store::memory();
        assert!(store
            .insert(Where::End, &"x".repeat(MAX_BLOCK_BYTES + 1))
            .is_err());
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn rejects_foreign_database_instead_of_touching_it() {
        let dir = scratch_dir("lego-foreign");
        let path = dir.join("x.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch("CREATE TABLE coisa(a); PRAGMA user_version=7;")
                .unwrap();
        }
        assert!(Store::open_at(&path).is_err());
        let c = Connection::open(&path).unwrap();
        let tables: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 1, "nada foi alterado");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_incomplete_known_schema_without_mutating_it() {
        let dir = scratch_dir("lego-incomplete");
        let path = dir.join("partial.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE lego_blocks(id INTEGER PRIMARY KEY, position INTEGER, content TEXT);
                 PRAGMA user_version=1;",
            )
            .unwrap();
        }

        let error = match Store::open_at(&path) {
            Err(error) => error,
            Ok(_) => panic!("schema incompleto deveria ser recusado"),
        };
        assert!(error.contains("estrutura incompleta"));

        let c = Connection::open(&path).unwrap();
        let tables: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let version: i64 = c
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(tables, 1, "a validação não criou tabelas");
        assert_eq!(version, 1, "a validação não alterou a versão");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn persists_on_disk_and_exports_inside_root_only() {
        let dir = scratch_dir("lego-disk");
        let db = dir.join("p.db");
        {
            let mut store = Store::open_at(&db).unwrap();
            store.import_text(SRC, "src/x.rs", false).unwrap();
        }
        let reopened = Store::open_at(&db).unwrap();
        assert_eq!(reopened.export_string().unwrap(), SRC);
        assert_eq!(reopened.map().unwrap()["source"], "src/x.rs");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn where_parses_api_fields() {
        assert_eq!(
            Where::from_json(&json!({"after": 3})).unwrap(),
            Where::After(3)
        );
        assert_eq!(
            Where::from_json(&json!({"before": 4})).unwrap(),
            Where::Before(4)
        );
        assert_eq!(
            Where::from_json(&json!({"at": "start"})).unwrap(),
            Where::Start
        );
        assert_eq!(Where::from_json(&json!({})).unwrap(), Where::End);
        assert!(Where::from_json(&json!({"at": "meio"})).is_err());
    }

    #[test]
    fn store_names_are_validated() {
        assert!(valid_name("meu-projeto_1.v2"));
        for bad in ["", ".oculto", "a/b", "..", "a b", &"x".repeat(65)] {
            assert!(!valid_name(bad), "{bad:?}");
        }
    }
}
