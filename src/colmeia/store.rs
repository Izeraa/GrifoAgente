//! Banco do Modo Colmeia (`Database/colmeia.sqlite3`): células, redes, conexões, IAs associadas,
//! conversas por célula e o registro do que circulou entre células.
//!
//! Regras do contrato (detalhadas em docs/verdades/Database/colmeia+regras.txt):
//! - `PRAGMA user_version=1`, criação transacional, `foreign_keys=ON`, `busy_timeout=5s`.
//! - Journal padrão do SQLite (sem WAL): política explícita deste banco.
//! - Banco de outra versão, ou não vazio e sem versão, é recusado sem ser alterado.
//! - Tudo que pertence a uma Colmeia aponta para ela por `ambiente_id`; chaves compostas
//!   `(id, ambiente_id)` impedem que uma conexão ou rede misture células de Colmeias diferentes.
//! - IAs são referências lógicas: `provider_id` aponta para `providers.sqlite3` sem FK (SQLite não
//!   cria FK entre arquivos) e hoje não é validado aqui; `rotulo` é o nome mostrado ao usuário.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::time::Duration;

use crate::storage::paths;

const SCHEMA_VERSION: i64 = 1;

const SCHEMA_SQL: &str = "
CREATE TABLE colmeia_ambientes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nome TEXT NOT NULL UNIQUE CHECK(length(trim(nome)) BETWEEN 1 AND 120),
    descricao TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    updated_at TEXT NOT NULL DEFAULT(datetime('now'))
);
CREATE TABLE colmeia_celulas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ambiente_id INTEGER NOT NULL,
    indice TEXT CHECK(indice IS NULL OR length(indice) BETWEEN 1 AND 32),
    titulo TEXT NOT NULL CHECK(length(trim(titulo)) BETWEEN 1 AND 120),
    funcao TEXT NOT NULL DEFAULT '',
    estado TEXT NOT NULL DEFAULT 'ativa' CHECK(estado IN ('ativa','arquivada')),
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    updated_at TEXT NOT NULL DEFAULT(datetime('now')),
    UNIQUE(id, ambiente_id),
    FOREIGN KEY(ambiente_id) REFERENCES colmeia_ambientes(id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX idx_colmeia_celulas_indice ON colmeia_celulas(ambiente_id, indice) WHERE indice IS NOT NULL;
CREATE INDEX idx_colmeia_celulas_ambiente ON colmeia_celulas(ambiente_id, estado);
CREATE TABLE colmeia_celula_layout (
    celula_id INTEGER PRIMARY KEY,
    x REAL NOT NULL DEFAULT 0,
    y REAL NOT NULL DEFAULT 0,
    largura REAL NOT NULL DEFAULT 220 CHECK(largura > 0),
    altura REAL NOT NULL DEFAULT 190 CHECK(altura > 0),
    cor TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(celula_id) REFERENCES colmeia_celulas(id) ON DELETE CASCADE
);
CREATE TABLE colmeia_celula_funcoes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    celula_id INTEGER NOT NULL,
    funcao TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(celula_id) REFERENCES colmeia_celulas(id) ON DELETE CASCADE
);
CREATE INDEX idx_colmeia_celula_funcoes_celula ON colmeia_celula_funcoes(celula_id, id);
CREATE TABLE colmeia_celula_ias (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    celula_id INTEGER NOT NULL,
    provider_id INTEGER,
    rotulo TEXT NOT NULL CHECK(length(trim(rotulo)) BETWEEN 1 AND 80),
    papel TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(celula_id) REFERENCES colmeia_celulas(id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX idx_colmeia_celula_ias_unica ON colmeia_celula_ias(celula_id, rotulo, papel);
CREATE TABLE colmeia_redes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ambiente_id INTEGER NOT NULL,
    nome TEXT NOT NULL CHECK(length(trim(nome)) BETWEEN 1 AND 80),
    descricao TEXT NOT NULL DEFAULT '',
    cor TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    UNIQUE(id, ambiente_id),
    UNIQUE(ambiente_id, nome),
    FOREIGN KEY(ambiente_id) REFERENCES colmeia_ambientes(id) ON DELETE CASCADE
);
CREATE TABLE colmeia_rede_celulas (
    rede_id INTEGER NOT NULL,
    celula_id INTEGER NOT NULL,
    ambiente_id INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    PRIMARY KEY(rede_id, celula_id),
    FOREIGN KEY(rede_id, ambiente_id) REFERENCES colmeia_redes(id, ambiente_id) ON DELETE CASCADE,
    FOREIGN KEY(celula_id, ambiente_id) REFERENCES colmeia_celulas(id, ambiente_id) ON DELETE CASCADE
);
CREATE INDEX idx_colmeia_rede_celulas_celula ON colmeia_rede_celulas(celula_id);
CREATE TABLE colmeia_conexoes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ambiente_id INTEGER NOT NULL,
    origem_id INTEGER NOT NULL,
    destino_id INTEGER NOT NULL,
    tipo TEXT NOT NULL CHECK(tipo IN ('recebe','envia','depende_de','revisa','colabora_com')),
    compartilha TEXT NOT NULL DEFAULT 'nada' CHECK(compartilha IN ('nada','mensagem','resumo','artefato','resultado','referencia','selecao')),
    rotulo TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    updated_at TEXT NOT NULL DEFAULT(datetime('now')),
    CHECK(origem_id <> destino_id),
    UNIQUE(id, ambiente_id),
    UNIQUE(ambiente_id, origem_id, destino_id, tipo),
    FOREIGN KEY(origem_id, ambiente_id) REFERENCES colmeia_celulas(id, ambiente_id) ON DELETE CASCADE,
    FOREIGN KEY(destino_id, ambiente_id) REFERENCES colmeia_celulas(id, ambiente_id) ON DELETE CASCADE
);
CREATE INDEX idx_colmeia_conexoes_origem ON colmeia_conexoes(origem_id);
CREATE INDEX idx_colmeia_conexoes_destino ON colmeia_conexoes(destino_id);
CREATE TABLE colmeia_compartilhamentos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ambiente_id INTEGER NOT NULL,
    conexao_id INTEGER,
    de_celula_id INTEGER NOT NULL,
    para_celula_id INTEGER NOT NULL,
    tipo TEXT NOT NULL CHECK(tipo IN ('mensagem','resumo','artefato','resultado','referencia','selecao')),
    conteudo TEXT NOT NULL,
    origem_ref TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(ambiente_id) REFERENCES colmeia_ambientes(id) ON DELETE CASCADE,
    FOREIGN KEY(conexao_id) REFERENCES colmeia_conexoes(id) ON DELETE SET NULL,
    FOREIGN KEY(de_celula_id, ambiente_id) REFERENCES colmeia_celulas(id, ambiente_id) ON DELETE RESTRICT,
    FOREIGN KEY(para_celula_id, ambiente_id) REFERENCES colmeia_celulas(id, ambiente_id) ON DELETE RESTRICT
);
CREATE INDEX idx_colmeia_compartilhamentos_ambiente ON colmeia_compartilhamentos(ambiente_id, id);
CREATE TABLE colmeia_mensagens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    celula_id INTEGER NOT NULL,
    papel TEXT NOT NULL CHECK(papel IN ('usuario','ia','sistema')),
    ia_id INTEGER,
    conteudo TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(celula_id) REFERENCES colmeia_celulas(id) ON DELETE CASCADE,
    FOREIGN KEY(ia_id) REFERENCES colmeia_celula_ias(id) ON DELETE SET NULL
);
CREATE INDEX idx_colmeia_mensagens_celula ON colmeia_mensagens(celula_id, id);
";

const TABELAS: [&str; 10] = [
    "colmeia_ambientes",
    "colmeia_celulas",
    "colmeia_celula_layout",
    "colmeia_celula_funcoes",
    "colmeia_celula_ias",
    "colmeia_redes",
    "colmeia_rede_celulas",
    "colmeia_conexoes",
    "colmeia_compartilhamentos",
    "colmeia_mensagens",
];

/// Tipos de conexão. `origem <tipo> destino`: "Planejamento envia Programação",
/// "Auditoria revisa Programação".
pub const TIPOS_CONEXAO: [&str; 5] = ["recebe", "envia", "depende_de", "revisa", "colabora_com"];
/// O que pode circular por uma conexão. `nada` (padrão) bloqueia qualquer compartilhamento.
pub const TIPOS_COMPARTILHAMENTO: [&str; 6] = [
    "mensagem",
    "resumo",
    "artefato",
    "resultado",
    "referencia",
    "selecao",
];

pub const MAX_CELULAS_POR_COLMEIA: i64 = 200;
pub const MAX_IAS_POR_CELULA: i64 = 16;
pub const MAX_CONTEUDO_BYTES: usize = 100_000;
const MAX_COORDENADA: f64 = 1_000_000.0;

type R<T> = Result<T, String>;

fn s<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Traduz violações de restrição do SQLite em mensagens compreensíveis. As regras principais são
/// checadas antes em Rust; isto é a rede de segurança caso o banco recuse algo.
fn db(e: rusqlite::Error) -> String {
    if let rusqlite::Error::SqliteFailure(err, _) = &e {
        if err.code == rusqlite::ErrorCode::ConstraintViolation {
            return match err.extended_code {
                rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                | rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY => {
                    "Já existe um registro igual.".into()
                }
                rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY => {
                    "Referência inválida ou registro ainda em uso.".into()
                }
                _ => "Valor não permitido pelas regras da Colmeia.".into(),
            };
        }
    }
    e.to_string()
}

/// Distingue campo ausente (`None`) de campo `null` (`Some(None)`) em atualizações parciais.
fn campo_opcional<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::deserialize(d)?))
}

#[derive(Debug, Default, Deserialize)]
pub struct NovaCelula {
    pub titulo: String,
    #[serde(default)]
    pub funcao: String,
    #[serde(default)]
    pub indice: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub largura: Option<f64>,
    pub altura: Option<f64>,
    #[serde(default)]
    pub cor: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct AtualizaCelula {
    pub titulo: Option<String>,
    pub funcao: Option<String>,
    /// Ausente = não mexe; `null` = remove o índice; texto = define o índice.
    #[serde(default, deserialize_with = "campo_opcional")]
    pub indice: Option<Option<String>>,
    pub estado: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct AtualizaLayout {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub largura: Option<f64>,
    pub altura: Option<f64>,
    pub cor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NovaIa {
    pub provider_id: Option<i64>,
    pub rotulo: String,
    #[serde(default)]
    pub papel: String,
}

#[derive(Debug, Deserialize)]
pub struct NovaConexao {
    pub origem_id: i64,
    pub destino_id: i64,
    pub tipo: String,
    #[serde(default)]
    pub compartilha: Option<String>,
    #[serde(default)]
    pub rotulo: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct AtualizaConexao {
    pub compartilha: Option<String>,
    pub rotulo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NovoCompartilhamento {
    pub de_celula_id: i64,
    pub tipo: String,
    pub conteudo: String,
    #[serde(default)]
    pub origem_ref: String,
}

#[derive(Debug, Deserialize)]
pub struct PedidoRevisao {
    /// A célula que solicita a revisão (destino da conexão "revisa").
    pub de_celula_id: i64,
    pub instrucao: String,
    pub contexto: String,
    #[serde(default)]
    pub origem_ref: String,
}

#[derive(Debug, Deserialize)]
pub struct RespostaRevisao {
    pub ia_id: i64,
    pub conteudo: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct AvaliacaoRevisao {
    #[serde(default)]
    pub comentario: String,
}

#[derive(Debug, Deserialize)]
pub struct NovaMensagem {
    pub papel: String,
    pub ia_id: Option<i64>,
    pub conteudo: String,
}

/// Texto aparado, sem caracteres de controle, com limite de caracteres.
fn texto(valor: &str, campo: &str, max: usize, obrigatorio: bool) -> R<String> {
    let v = valor.trim();
    if v.is_empty() {
        return if obrigatorio {
            Err(format!("{campo} é obrigatório."))
        } else {
            Ok(String::new())
        };
    }
    if v.chars().count() > max {
        return Err(format!("{campo} excede {max} caracteres."));
    }
    if v.chars().any(|c| c.is_control() && c != '\n') {
        return Err(format!("{campo} contém caracteres inválidos."));
    }
    Ok(v.to_string())
}

fn indice_valido(valor: &str) -> R<String> {
    let v = valor.trim();
    if v.chars().count() > 32 || v.chars().any(|c| c.is_control() || c == '\n') {
        return Err("O índice aceita até 32 caracteres, sem quebras de linha.".into());
    }
    Ok(v.to_string())
}

fn cor_valida(valor: &str) -> R<String> {
    let v = valor.trim();
    if v.is_empty() {
        return Ok(String::new());
    }
    let ok = v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(v.to_ascii_lowercase())
    } else {
        Err("A cor deve estar no formato #rrggbb.".into())
    }
}

fn numero(valor: f64, campo: &str, min: f64, max: f64) -> R<f64> {
    if !valor.is_finite() || valor < min || valor > max {
        return Err(format!("{campo} deve estar entre {min} e {max}."));
    }
    Ok(valor)
}

fn conteudo_valido(valor: &str, campo: &str) -> R<String> {
    if valor.trim().is_empty() {
        return Err(format!("{campo} não pode ficar vazio."));
    }
    if valor.len() > MAX_CONTEUDO_BYTES {
        return Err(format!("{campo} excede {} KB.", MAX_CONTEUDO_BYTES / 1000));
    }
    Ok(valor.to_string())
}

/// Quem fornece e quem consome a informação em uma conexão `origem <tipo> destino`.
/// `envia`: a origem fornece. `recebe`, `revisa` e `depende_de`: o destino fornece.
/// `colabora_com` é bilateral (devolve a ordem armazenada).
pub fn fornecedor_consumidor(tipo: &str, origem: i64, destino: i64) -> (i64, i64) {
    match tipo {
        "recebe" | "revisa" | "depende_de" => (destino, origem),
        _ => (origem, destino),
    }
}

pub struct Store {
    conn: Connection,
}

/// Cria (se faltar) e valida `Database/colmeia.sqlite3`. Chamado na inicialização do Grifo.
pub fn initialize() -> R<()> {
    Store::open().map(|_| ())
}

impl Store {
    pub fn open() -> R<Self> {
        Self::open_at(&paths::data_file(paths::DB_COLMEIA))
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
        conn.busy_timeout(Duration::from_secs(5)).map_err(s)?;
        conn.execute_batch("PRAGMA foreign_keys=ON;").map_err(s)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(s)?;
        if version == SCHEMA_VERSION {
            validar_schema(&conn)?;
        } else if version == 0 {
            let objetos: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )
                .map_err(s)?;
            if objetos != 0 {
                return Err(
                    "Banco da Colmeia não vazio e sem versão: recusado sem alterar.".into(),
                );
            }
            conn.execute_batch(&format!(
                "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
            ))
            .map_err(s)?;
            validar_schema(&conn)?;
        } else {
            return Err(format!(
                "Banco da Colmeia com versão {version} desconhecida: recusado sem alterar."
            ));
        }
        Ok(Self { conn })
    }
}

fn validar_schema(conn: &Connection) -> R<()> {
    for tabela in TABELAS {
        let existe: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [tabela],
                |r| r.get(0),
            )
            .map_err(s)?;
        if existe != 1 {
            return Err(format!(
                "Banco da Colmeia sem a tabela {tabela}: recusado sem alterar."
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Colmeias (ambientes)
// ---------------------------------------------------------------------------------------------
impl Store {
    fn exigir_ambiente(&self, id: i64) -> R<()> {
        let existe: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_ambientes WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if existe == 0 {
            return Err(format!("A Colmeia {id} não existe."));
        }
        Ok(())
    }

    fn ambientes_json(&self, so: Option<i64>) -> R<Vec<Value>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT a.id, a.nome, a.descricao, a.created_at, a.updated_at,
                        (SELECT COUNT(*) FROM colmeia_celulas c WHERE c.ambiente_id=a.id),
                        (SELECT COUNT(*) FROM colmeia_redes r WHERE r.ambiente_id=a.id),
                        (SELECT COUNT(*) FROM colmeia_conexoes x WHERE x.ambiente_id=a.id)
                 FROM colmeia_ambientes a WHERE (?1 IS NULL OR a.id=?1) ORDER BY a.id",
            )
            .map_err(db)?;
        let linhas = stmt
            .query_map(params![so], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "nome": r.get::<_, String>(1)?,
                    "descricao": r.get::<_, String>(2)?,
                    "created_at": r.get::<_, String>(3)?,
                    "updated_at": r.get::<_, String>(4)?,
                    "celulas": r.get::<_, i64>(5)?,
                    "redes": r.get::<_, i64>(6)?,
                    "conexoes": r.get::<_, i64>(7)?,
                }))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(linhas)
    }

    pub fn listar_ambientes(&self) -> R<Value> {
        Ok(json!({ "ambientes": self.ambientes_json(None)? }))
    }

    pub fn ambiente(&self, id: i64) -> R<Value> {
        self.ambientes_json(Some(id))?
            .into_iter()
            .next()
            .ok_or_else(|| format!("A Colmeia {id} não existe."))
    }

    pub fn criar_ambiente(&mut self, nome: &str, descricao: &str) -> R<Value> {
        let nome = texto(nome, "O nome", 120, true)?;
        let descricao = texto(descricao, "A descrição", 2000, false)?;
        let repetido: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_ambientes WHERE nome=?1",
                [&nome],
                |r| r.get(0),
            )
            .map_err(db)?;
        if repetido > 0 {
            return Err("Já existe uma Colmeia com esse nome.".into());
        }
        self.conn
            .execute(
                "INSERT INTO colmeia_ambientes(nome, descricao) VALUES(?1, ?2)",
                params![nome, descricao],
            )
            .map_err(db)?;
        self.ambiente(self.conn.last_insert_rowid())
    }

    pub fn atualizar_ambiente(
        &mut self,
        id: i64,
        nome: Option<&str>,
        descricao: Option<&str>,
    ) -> R<Value> {
        self.exigir_ambiente(id)?;
        if let Some(n) = nome {
            let n = texto(n, "O nome", 120, true)?;
            let repetido: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM colmeia_ambientes WHERE nome=?1 AND id<>?2",
                    params![n, id],
                    |r| r.get(0),
                )
                .map_err(db)?;
            if repetido > 0 {
                return Err("Já existe uma Colmeia com esse nome.".into());
            }
            self.conn
                .execute(
                    "UPDATE colmeia_ambientes SET nome=?2, updated_at=datetime('now') WHERE id=?1",
                    params![id, n],
                )
                .map_err(db)?;
        }
        if let Some(d) = descricao {
            let d = texto(d, "A descrição", 2000, false)?;
            self.conn
                .execute(
                    "UPDATE colmeia_ambientes SET descricao=?2, updated_at=datetime('now') WHERE id=?1",
                    params![id, d],
                )
                .map_err(db)?;
        }
        self.ambiente(id)
    }

    /// Exclui a Colmeia e tudo que ela contém, inclusive o registro de compartilhamentos.
    pub fn excluir_ambiente(&mut self, id: i64) -> R<()> {
        self.exigir_ambiente(id)?;
        let tx = self.conn.transaction().map_err(db)?;
        tx.execute(
            "DELETE FROM colmeia_compartilhamentos WHERE ambiente_id=?1",
            [id],
        )
        .map_err(db)?;
        tx.execute("DELETE FROM colmeia_ambientes WHERE id=?1", [id])
            .map_err(db)?;
        tx.commit().map_err(db)
    }
}

// ---------------------------------------------------------------------------------------------
// Células, layout, função e IAs
// ---------------------------------------------------------------------------------------------
impl Store {
    /// (ambiente_id, estado, função atual) da célula.
    fn celula_basica(&self, id: i64) -> R<(i64, String, String)> {
        self.conn
            .query_row(
                "SELECT ambiente_id, estado, funcao FROM colmeia_celulas WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| format!("A célula {id} não existe."))
    }

    fn exigir_indice_livre(&self, ambiente_id: i64, indice: &str, exceto: Option<i64>) -> R<()> {
        let em_uso: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_celulas WHERE ambiente_id=?1 AND indice=?2 AND (?3 IS NULL OR id<>?3)",
                params![ambiente_id, indice, exceto],
                |r| r.get(0),
            )
            .map_err(db)?;
        if em_uso > 0 {
            return Err(format!("O índice '{indice}' já está em uso nesta Colmeia."));
        }
        Ok(())
    }

    /// Células (com layout, IAs e redes) de uma Colmeia; `so` restringe a uma célula.
    fn celulas_json(&self, ambiente_id: i64, so: Option<i64>) -> R<Vec<Value>> {
        let mut ias: HashMap<i64, Vec<Value>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT i.id, i.celula_id, i.provider_id, i.rotulo, i.papel
                     FROM colmeia_celula_ias i JOIN colmeia_celulas c ON c.id=i.celula_id
                     WHERE c.ambiente_id=?1 AND (?2 IS NULL OR c.id=?2) ORDER BY i.id",
                )
                .map_err(db)?;
            let linhas = stmt
                .query_map(params![ambiente_id, so], |r| {
                    Ok((
                        r.get::<_, i64>(1)?,
                        json!({
                            "id": r.get::<_, i64>(0)?,
                            "provider_id": r.get::<_, Option<i64>>(2)?,
                            "rotulo": r.get::<_, String>(3)?,
                            "papel": r.get::<_, String>(4)?,
                        }),
                    ))
                })
                .map_err(db)?;
            for linha in linhas {
                let (celula, ia) = linha.map_err(db)?;
                ias.entry(celula).or_default().push(ia);
            }
        }
        let mut redes: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT celula_id, rede_id FROM colmeia_rede_celulas
                     WHERE ambiente_id=?1 AND (?2 IS NULL OR celula_id=?2) ORDER BY rede_id",
                )
                .map_err(db)?;
            let linhas = stmt
                .query_map(params![ambiente_id, so], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(db)?;
            for linha in linhas {
                let (celula, rede) = linha.map_err(db)?;
                redes.entry(celula).or_default().push(rede);
            }
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT c.id, c.indice, c.titulo, c.funcao, c.estado, c.created_at, c.updated_at,
                        l.x, l.y, l.largura, l.altura, l.cor,
                        (SELECT substr(m.conteudo, 1, 180) FROM colmeia_mensagens m
                         WHERE m.celula_id=c.id AND m.papel='usuario' ORDER BY m.id DESC LIMIT 1),
                        (SELECT substr(m.conteudo, 1, 180) FROM colmeia_mensagens m
                         WHERE m.celula_id=c.id AND m.papel='ia' ORDER BY m.id DESC LIMIT 1)
                 FROM colmeia_celulas c JOIN colmeia_celula_layout l ON l.celula_id=c.id
                 WHERE c.ambiente_id=?1 AND (?2 IS NULL OR c.id=?2) ORDER BY c.id",
            )
            .map_err(db)?;
        let linhas = stmt
            .query_map(params![ambiente_id, so], |r| {
                let id: i64 = r.get(0)?;
                Ok((
                    id,
                    json!({
                        "id": id,
                        "ambiente_id": ambiente_id,
                        "indice": r.get::<_, Option<String>>(1)?,
                        "titulo": r.get::<_, String>(2)?,
                        "funcao": r.get::<_, String>(3)?,
                        "estado": r.get::<_, String>(4)?,
                        "created_at": r.get::<_, String>(5)?,
                        "updated_at": r.get::<_, String>(6)?,
                        "layout": {
                            "x": r.get::<_, f64>(7)?,
                            "y": r.get::<_, f64>(8)?,
                            "largura": r.get::<_, f64>(9)?,
                            "altura": r.get::<_, f64>(10)?,
                            "cor": r.get::<_, String>(11)?,
                        },
                        "ultima_mensagem_usuario": r.get::<_, Option<String>>(12)?,
                        "ultima_mensagem_ia": r.get::<_, Option<String>>(13)?,
                    }),
                ))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(linhas
            .into_iter()
            .map(|(id, mut celula)| {
                celula["ias"] = json!(ias.remove(&id).unwrap_or_default());
                celula["redes"] = json!(redes.remove(&id).unwrap_or_default());
                celula
            })
            .collect())
    }

    pub fn celula(&self, id: i64) -> R<Value> {
        let (ambiente_id, _, _) = self.celula_basica(id)?;
        self.celulas_json(ambiente_id, Some(id))?
            .into_iter()
            .next()
            .ok_or_else(|| format!("A célula {id} não existe."))
    }

    pub fn criar_celula(&mut self, ambiente_id: i64, nova: NovaCelula) -> R<Value> {
        self.exigir_ambiente(ambiente_id)?;
        let titulo = texto(&nova.titulo, "O título", 120, true)?;
        let funcao = texto(&nova.funcao, "A função", 2000, false)?;
        let indice = match nova.indice.as_deref() {
            Some(v) => Some(indice_valido(v)?).filter(|v| !v.is_empty()),
            None => None,
        };
        let cor = cor_valida(&nova.cor)?;
        let total: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_celulas WHERE ambiente_id=?1",
                [ambiente_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if total >= MAX_CELULAS_POR_COLMEIA {
            return Err(format!(
                "Limite de {MAX_CELULAS_POR_COLMEIA} células por Colmeia atingido."
            ));
        }
        if let Some(i) = &indice {
            self.exigir_indice_livre(ambiente_id, i, None)?;
        }
        // Sem posição informada, distribui em grade (4 por linha) só para não empilhar células.
        let x = numero(
            nova.x.unwrap_or(40.0 + (total % 4) as f64 * 260.0),
            "x",
            -MAX_COORDENADA,
            MAX_COORDENADA,
        )?;
        let y = numero(
            nova.y.unwrap_or(40.0 + (total / 4) as f64 * 220.0),
            "y",
            -MAX_COORDENADA,
            MAX_COORDENADA,
        )?;
        let largura = numero(nova.largura.unwrap_or(220.0), "largura", 80.0, 2000.0)?;
        let altura = numero(nova.altura.unwrap_or(190.0), "altura", 60.0, 2000.0)?;

        let tx = self.conn.transaction().map_err(db)?;
        tx.execute(
            "INSERT INTO colmeia_celulas(ambiente_id, indice, titulo, funcao) VALUES(?1, ?2, ?3, ?4)",
            params![ambiente_id, indice, titulo, funcao],
        )
        .map_err(db)?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO colmeia_celula_layout(celula_id, x, y, largura, altura, cor) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, x, y, largura, altura, cor],
        )
        .map_err(db)?;
        if !funcao.is_empty() {
            tx.execute(
                "INSERT INTO colmeia_celula_funcoes(celula_id, funcao) VALUES(?1, ?2)",
                params![id, funcao],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)?;
        self.celula(id)
    }

    pub fn atualizar_celula(&mut self, id: i64, patch: AtualizaCelula) -> R<Value> {
        let (ambiente_id, _, funcao_atual) = self.celula_basica(id)?;
        let titulo = patch
            .titulo
            .as_deref()
            .map(|t| texto(t, "O título", 120, true))
            .transpose()?;
        let funcao = patch
            .funcao
            .as_deref()
            .map(|f| texto(f, "A função", 2000, false))
            .transpose()?;
        let indice = match &patch.indice {
            None => None,
            Some(None) => Some(None),
            Some(Some(v)) => {
                let v = indice_valido(v)?;
                if v.is_empty() {
                    Some(None)
                } else {
                    self.exigir_indice_livre(ambiente_id, &v, Some(id))?;
                    Some(Some(v))
                }
            }
        };
        if let Some(e) = &patch.estado {
            if e != "ativa" && e != "arquivada" {
                return Err("Estado inválido: use ativa ou arquivada.".into());
            }
        }
        let tx = self.conn.transaction().map_err(db)?;
        if let Some(t) = titulo {
            tx.execute(
                "UPDATE colmeia_celulas SET titulo=?2 WHERE id=?1",
                params![id, t],
            )
            .map_err(db)?;
        }
        if let Some(f) = funcao {
            if f != funcao_atual {
                tx.execute(
                    "UPDATE colmeia_celulas SET funcao=?2 WHERE id=?1",
                    params![id, f],
                )
                .map_err(db)?;
                tx.execute(
                    "INSERT INTO colmeia_celula_funcoes(celula_id, funcao) VALUES(?1, ?2)",
                    params![id, f],
                )
                .map_err(db)?;
            }
        }
        if let Some(i) = indice {
            tx.execute(
                "UPDATE colmeia_celulas SET indice=?2 WHERE id=?1",
                params![id, i],
            )
            .map_err(db)?;
        }
        if let Some(e) = &patch.estado {
            tx.execute(
                "UPDATE colmeia_celulas SET estado=?2 WHERE id=?1",
                params![id, e],
            )
            .map_err(db)?;
        }
        tx.execute(
            "UPDATE colmeia_celulas SET updated_at=datetime('now') WHERE id=?1",
            [id],
        )
        .map_err(db)?;
        tx.commit().map_err(db)?;
        self.celula(id)
    }

    /// Exclui a célula (e conexões, redes, IAs e conversa dela). Recusa se ela já participou de
    /// compartilhamentos: o registro do que circulou não pode ficar sem origem/destino; arquive.
    pub fn excluir_celula(&mut self, id: i64) -> R<()> {
        self.celula_basica(id)?;
        let usos: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_compartilhamentos WHERE de_celula_id=?1 OR para_celula_id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if usos > 0 {
            return Err(
                "A célula já participou de compartilhamentos registrados; arquive-a em vez de excluir."
                    .into(),
            );
        }
        self.conn
            .execute("DELETE FROM colmeia_celulas WHERE id=?1", [id])
            .map_err(db)?;
        Ok(())
    }

    /// Só aparência: toca apenas `colmeia_celula_layout`, nunca conexões, redes ou IAs.
    pub fn definir_layout(&mut self, id: i64, patch: AtualizaLayout) -> R<Value> {
        self.celula_basica(id)?;
        let x = patch
            .x
            .map(|v| numero(v, "x", -MAX_COORDENADA, MAX_COORDENADA))
            .transpose()?;
        let y = patch
            .y
            .map(|v| numero(v, "y", -MAX_COORDENADA, MAX_COORDENADA))
            .transpose()?;
        let largura = patch
            .largura
            .map(|v| numero(v, "largura", 80.0, 2000.0))
            .transpose()?;
        let altura = patch
            .altura
            .map(|v| numero(v, "altura", 60.0, 2000.0))
            .transpose()?;
        let cor = patch.cor.as_deref().map(cor_valida).transpose()?;
        self.conn
            .execute(
                "UPDATE colmeia_celula_layout
                 SET x=COALESCE(?2,x), y=COALESCE(?3,y), largura=COALESCE(?4,largura),
                     altura=COALESCE(?5,altura), cor=COALESCE(?6,cor), updated_at=datetime('now')
                 WHERE celula_id=?1",
                params![id, x, y, largura, altura, cor],
            )
            .map_err(db)?;
        Ok(self.celula(id)?["layout"].clone())
    }

    pub fn historico_funcoes(&self, celula_id: i64) -> R<Value> {
        self.celula_basica(celula_id)?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, funcao, created_at FROM colmeia_celula_funcoes WHERE celula_id=?1 ORDER BY id DESC",
            )
            .map_err(db)?;
        let funcoes = stmt
            .query_map([celula_id], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "funcao": r.get::<_, String>(1)?,
                    "created_at": r.get::<_, String>(2)?,
                }))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(json!({ "funcoes": funcoes }))
    }

    pub fn adicionar_ia(&mut self, celula_id: i64, nova: NovaIa) -> R<Value> {
        self.celula_basica(celula_id)?;
        let rotulo = texto(&nova.rotulo, "O nome da IA", 80, true)?;
        let papel = texto(&nova.papel, "O papel", 80, false)?;
        if nova.provider_id.is_some_and(|p| p <= 0) {
            return Err("provider_id deve ser positivo.".into());
        }
        let (total, repetida): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(rotulo=?2 AND papel=?3), 0) FROM colmeia_celula_ias WHERE celula_id=?1",
                params![celula_id, rotulo, papel],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db)?;
        if repetida > 0 {
            return Err("Esta IA já está na célula com esse mesmo papel.".into());
        }
        if total >= MAX_IAS_POR_CELULA {
            return Err(format!(
                "Limite de {MAX_IAS_POR_CELULA} IAs por célula atingido."
            ));
        }
        self.conn
            .execute(
                "INSERT INTO colmeia_celula_ias(celula_id, provider_id, rotulo, papel) VALUES(?1, ?2, ?3, ?4)",
                params![celula_id, nova.provider_id, rotulo, papel],
            )
            .map_err(db)?;
        Ok(json!({
            "id": self.conn.last_insert_rowid(),
            "celula_id": celula_id,
            "provider_id": nova.provider_id,
            "rotulo": rotulo,
            "papel": papel,
        }))
    }

    pub fn remover_ia(&mut self, ia_id: i64) -> R<()> {
        let removidas = self
            .conn
            .execute("DELETE FROM colmeia_celula_ias WHERE id=?1", [ia_id])
            .map_err(db)?;
        if removidas == 0 {
            return Err(format!("A IA {ia_id} não existe."));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Redes
// ---------------------------------------------------------------------------------------------
impl Store {
    fn redes_json(&self, ambiente_id: i64, so: Option<i64>) -> R<Vec<Value>> {
        let mut membros: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT rede_id, celula_id FROM colmeia_rede_celulas
                     WHERE ambiente_id=?1 AND (?2 IS NULL OR rede_id=?2) ORDER BY celula_id",
                )
                .map_err(db)?;
            let linhas = stmt
                .query_map(params![ambiente_id, so], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(db)?;
            for linha in linhas {
                let (rede, celula) = linha.map_err(db)?;
                membros.entry(rede).or_default().push(celula);
            }
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, nome, descricao, cor, created_at FROM colmeia_redes
                 WHERE ambiente_id=?1 AND (?2 IS NULL OR id=?2) ORDER BY id",
            )
            .map_err(db)?;
        let redes = stmt
            .query_map(params![ambiente_id, so], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(redes
            .into_iter()
            .map(|(id, nome, descricao, cor, created_at)| {
                json!({
                    "id": id,
                    "ambiente_id": ambiente_id,
                    "nome": nome,
                    "descricao": descricao,
                    "cor": cor,
                    "created_at": created_at,
                    "celulas": membros.remove(&id).unwrap_or_default(),
                })
            })
            .collect())
    }

    fn rede_ambiente(&self, rede_id: i64) -> R<i64> {
        self.conn
            .query_row(
                "SELECT ambiente_id FROM colmeia_redes WHERE id=?1",
                [rede_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| format!("A rede {rede_id} não existe."))
    }

    pub fn rede(&self, rede_id: i64) -> R<Value> {
        let ambiente_id = self.rede_ambiente(rede_id)?;
        self.redes_json(ambiente_id, Some(rede_id))?
            .into_iter()
            .next()
            .ok_or_else(|| format!("A rede {rede_id} não existe."))
    }

    fn exigir_nome_de_rede_livre(
        &self,
        ambiente_id: i64,
        nome: &str,
        exceto: Option<i64>,
    ) -> R<()> {
        let repetida: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_redes WHERE ambiente_id=?1 AND nome=?2 AND (?3 IS NULL OR id<>?3)",
                params![ambiente_id, nome, exceto],
                |r| r.get(0),
            )
            .map_err(db)?;
        if repetida > 0 {
            return Err(format!(
                "Já existe uma rede chamada '{nome}' nesta Colmeia."
            ));
        }
        Ok(())
    }

    pub fn criar_rede(
        &mut self,
        ambiente_id: i64,
        nome: &str,
        descricao: &str,
        cor: &str,
    ) -> R<Value> {
        self.exigir_ambiente(ambiente_id)?;
        let nome = texto(nome, "O nome da rede", 80, true)?;
        let descricao = texto(descricao, "A descrição", 2000, false)?;
        let cor = cor_valida(cor)?;
        self.exigir_nome_de_rede_livre(ambiente_id, &nome, None)?;
        self.conn
            .execute(
                "INSERT INTO colmeia_redes(ambiente_id, nome, descricao, cor) VALUES(?1, ?2, ?3, ?4)",
                params![ambiente_id, nome, descricao, cor],
            )
            .map_err(db)?;
        self.rede(self.conn.last_insert_rowid())
    }

    pub fn atualizar_rede(
        &mut self,
        rede_id: i64,
        nome: Option<&str>,
        descricao: Option<&str>,
        cor: Option<&str>,
    ) -> R<Value> {
        let ambiente_id = self.rede_ambiente(rede_id)?;
        let nome = nome
            .map(|n| texto(n, "O nome da rede", 80, true))
            .transpose()?;
        let descricao = descricao
            .map(|d| texto(d, "A descrição", 2000, false))
            .transpose()?;
        let cor = cor.map(cor_valida).transpose()?;
        if let Some(n) = &nome {
            self.exigir_nome_de_rede_livre(ambiente_id, n, Some(rede_id))?;
        }
        self.conn
            .execute(
                "UPDATE colmeia_redes SET nome=COALESCE(?2,nome), descricao=COALESCE(?3,descricao), cor=COALESCE(?4,cor) WHERE id=?1",
                params![rede_id, nome, descricao, cor],
            )
            .map_err(db)?;
        self.rede(rede_id)
    }

    /// Excluir uma rede só desfaz o agrupamento: as células e conexões continuam existindo.
    pub fn excluir_rede(&mut self, rede_id: i64) -> R<()> {
        self.rede_ambiente(rede_id)?;
        self.conn
            .execute("DELETE FROM colmeia_redes WHERE id=?1", [rede_id])
            .map_err(db)?;
        Ok(())
    }

    /// Coloca a célula na rede. A mesma célula pode estar em quantas redes quiser (sem cópias).
    pub fn adicionar_celula_na_rede(&mut self, rede_id: i64, celula_id: i64) -> R<Value> {
        let ambiente_rede = self.rede_ambiente(rede_id)?;
        let (ambiente_celula, _, _) = self.celula_basica(celula_id)?;
        if ambiente_rede != ambiente_celula {
            return Err("A rede e a célula pertencem a Colmeias diferentes.".into());
        }
        self.conn
            .execute(
                "INSERT OR IGNORE INTO colmeia_rede_celulas(rede_id, celula_id, ambiente_id) VALUES(?1, ?2, ?3)",
                params![rede_id, celula_id, ambiente_rede],
            )
            .map_err(db)?;
        self.rede(rede_id)
    }

    pub fn remover_celula_da_rede(&mut self, rede_id: i64, celula_id: i64) -> R<Value> {
        self.rede_ambiente(rede_id)?;
        self.conn
            .execute(
                "DELETE FROM colmeia_rede_celulas WHERE rede_id=?1 AND celula_id=?2",
                params![rede_id, celula_id],
            )
            .map_err(db)?;
        self.rede(rede_id)
    }
}

// ---------------------------------------------------------------------------------------------
// Conexões e compartilhamento de contexto
// ---------------------------------------------------------------------------------------------
impl Store {
    fn conexoes_json(&self, ambiente_id: i64, so: Option<i64>) -> R<Vec<Value>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, origem_id, destino_id, tipo, compartilha, rotulo, created_at
                 FROM colmeia_conexoes WHERE ambiente_id=?1 AND (?2 IS NULL OR id=?2) ORDER BY id",
            )
            .map_err(db)?;
        let linhas = stmt
            .query_map(params![ambiente_id, so], |r| {
                let origem: i64 = r.get(1)?;
                let destino: i64 = r.get(2)?;
                let tipo: String = r.get(3)?;
                let (fornecedor, consumidor) = fornecedor_consumidor(&tipo, origem, destino);
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "ambiente_id": ambiente_id,
                    "origem_id": origem,
                    "destino_id": destino,
                    "bilateral": tipo == "colabora_com",
                    "tipo": tipo,
                    "compartilha": r.get::<_, String>(4)?,
                    "rotulo": r.get::<_, String>(5)?,
                    "created_at": r.get::<_, String>(6)?,
                    "fornecedor_id": fornecedor,
                    "consumidor_id": consumidor,
                }))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(linhas)
    }

    /// (ambiente, origem, destino, tipo, compartilha) da conexão.
    fn conexao_basica(&self, id: i64) -> R<(i64, i64, i64, String, String)> {
        self.conn
            .query_row(
                "SELECT ambiente_id, origem_id, destino_id, tipo, compartilha FROM colmeia_conexoes WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| format!("A conexão {id} não existe."))
    }

    pub fn conexao(&self, id: i64) -> R<Value> {
        let (ambiente_id, ..) = self.conexao_basica(id)?;
        self.conexoes_json(ambiente_id, Some(id))?
            .into_iter()
            .next()
            .ok_or_else(|| format!("A conexão {id} não existe."))
    }

    /// `true` se `de` já depende (direta ou indiretamente) de `para` por conexões `depende_de`.
    fn depende_ate(&self, ambiente_id: i64, de: i64, para: i64) -> R<bool> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT origem_id, destino_id FROM colmeia_conexoes WHERE ambiente_id=?1 AND tipo='depende_de'",
            )
            .map_err(db)?;
        let mut vizinhos: HashMap<i64, Vec<i64>> = HashMap::new();
        for linha in stmt
            .query_map([ambiente_id], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db)?
        {
            let (origem, destino) = linha.map_err(db)?;
            vizinhos.entry(origem).or_default().push(destino);
        }
        let mut visitadas = HashSet::from([de]);
        let mut fila = VecDeque::from([de]);
        while let Some(atual) = fila.pop_front() {
            if atual == para {
                return Ok(true);
            }
            for &proxima in vizinhos.get(&atual).into_iter().flatten() {
                if visitadas.insert(proxima) {
                    fila.push_back(proxima);
                }
            }
        }
        Ok(false)
    }

    pub fn criar_conexao(&mut self, ambiente_id: i64, nova: NovaConexao) -> R<Value> {
        self.exigir_ambiente(ambiente_id)?;
        if !TIPOS_CONEXAO.contains(&nova.tipo.as_str()) {
            return Err(format!(
                "Tipo de conexão inválido: use {}.",
                TIPOS_CONEXAO.join(", ")
            ));
        }
        let compartilha = nova.compartilha.as_deref().unwrap_or("nada");
        if compartilha != "nada" && !TIPOS_COMPARTILHAMENTO.contains(&compartilha) {
            return Err("Valor inválido em 'compartilha'.".into());
        }
        let rotulo = texto(&nova.rotulo, "O rótulo", 120, false)?;
        if nova.origem_id == nova.destino_id {
            return Err("Uma célula não pode se conectar a ela mesma.".into());
        }
        for celula in [nova.origem_id, nova.destino_id] {
            let (ambiente_celula, estado, _) = self.celula_basica(celula)?;
            if ambiente_celula != ambiente_id {
                return Err("As duas células precisam pertencer à mesma Colmeia.".into());
            }
            if estado != "ativa" {
                return Err("Células arquivadas não recebem novas conexões.".into());
            }
        }
        // `colabora_com` é simétrico: guarda sempre na mesma ordem para não duplicar A↔B / B↔A.
        let (origem, destino) = if nova.tipo == "colabora_com" && nova.origem_id > nova.destino_id {
            (nova.destino_id, nova.origem_id)
        } else {
            (nova.origem_id, nova.destino_id)
        };
        let repetida: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM colmeia_conexoes WHERE ambiente_id=?1 AND origem_id=?2 AND destino_id=?3 AND tipo=?4",
                params![ambiente_id, origem, destino, nova.tipo],
                |r| r.get(0),
            )
            .map_err(db)?;
        if repetida > 0 {
            return Err("Essas células já têm uma conexão desse tipo.".into());
        }
        if nova.tipo == "depende_de" && self.depende_ate(ambiente_id, destino, origem)? {
            return Err(
                "Dependência circular: o destino já depende (direta ou indiretamente) da origem."
                    .into(),
            );
        }
        self.conn
            .execute(
                "INSERT INTO colmeia_conexoes(ambiente_id, origem_id, destino_id, tipo, compartilha, rotulo) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                params![ambiente_id, origem, destino, nova.tipo, compartilha, rotulo],
            )
            .map_err(db)?;
        self.conexao(self.conn.last_insert_rowid())
    }

    /// Só o que circula (`compartilha`) e o rótulo mudam; para mudar o tipo, recrie a conexão.
    pub fn atualizar_conexao(&mut self, id: i64, patch: AtualizaConexao) -> R<Value> {
        self.conexao_basica(id)?;
        if let Some(c) = &patch.compartilha {
            if c != "nada" && !TIPOS_COMPARTILHAMENTO.contains(&c.as_str()) {
                return Err("Valor inválido em 'compartilha'.".into());
            }
        }
        let rotulo = patch
            .rotulo
            .as_deref()
            .map(|r| texto(r, "O rótulo", 120, false))
            .transpose()?;
        self.conn
            .execute(
                "UPDATE colmeia_conexoes SET compartilha=COALESCE(?2,compartilha), rotulo=COALESCE(?3,rotulo), updated_at=datetime('now') WHERE id=?1",
                params![id, patch.compartilha, rotulo],
            )
            .map_err(db)?;
        self.conexao(id)
    }

    /// Remove a conexão; o histórico de compartilhamentos dela é mantido (sem a ligação).
    pub fn excluir_conexao(&mut self, id: i64) -> R<()> {
        self.conexao_basica(id)?;
        self.conn
            .execute("DELETE FROM colmeia_conexoes WHERE id=?1", [id])
            .map_err(db)?;
        Ok(())
    }

    /// Registra que um conteúdo circulou por uma conexão. Falha se a conexão não liberou aquele
    /// tipo de conteúdo (padrão `nada`) ou se a célula de origem não é quem fornece nessa relação.
    pub fn compartilhar(&mut self, conexao_id: i64, novo: NovoCompartilhamento) -> R<Value> {
        let (ambiente_id, origem, destino, tipo_conexao, liberado) =
            self.conexao_basica(conexao_id)?;
        if !TIPOS_COMPARTILHAMENTO.contains(&novo.tipo.as_str()) {
            return Err(format!(
                "Tipo de conteúdo inválido: use {}.",
                TIPOS_COMPARTILHAMENTO.join(", ")
            ));
        }
        if liberado == "nada" {
            return Err(
                "Esta conexão não libera compartilhamento. Defina o que pode circular antes."
                    .into(),
            );
        }
        if liberado != novo.tipo {
            return Err(format!(
                "Esta conexão só libera '{liberado}', não '{}'.",
                novo.tipo
            ));
        }
        let conteudo = conteudo_valido(&novo.conteudo, "O conteúdo")?;
        let origem_ref = texto(&novo.origem_ref, "A referência de origem", 200, false)?;
        // Estes prefixos identificam eventos de auditoria criados somente pelos fluxos próprios
        // de revisão. Compartilhamento comum não pode fabricar pedidos, respostas ou aceitações.
        if ["pedido_revisao", "resposta_revisao:", "avaliacao_revisao:"]
            .iter()
            .any(|prefixo| origem_ref.starts_with(prefixo))
        {
            return Err(
                "Esta referência é reservada aos eventos oficiais de revisão; use a ação correspondente."
                    .into(),
            );
        }
        let (fornecedor, consumidor) = fornecedor_consumidor(&tipo_conexao, origem, destino);
        let para = if tipo_conexao == "colabora_com" {
            if novo.de_celula_id == origem {
                destino
            } else if novo.de_celula_id == destino {
                origem
            } else {
                return Err("A célula de origem não faz parte desta conexão.".into());
            }
        } else if novo.de_celula_id == fornecedor {
            consumidor
        } else {
            return Err(format!(
                "Em uma conexão '{tipo_conexao}', quem fornece o conteúdo é a célula {fornecedor}."
            ));
        };
        for celula in [novo.de_celula_id, para] {
            if self.celula_basica(celula)?.1 != "ativa" {
                return Err("Células arquivadas não compartilham conteúdo.".into());
            }
        }
        self.conn
            .execute(
                "INSERT INTO colmeia_compartilhamentos(ambiente_id, conexao_id, de_celula_id, para_celula_id, tipo, conteudo, origem_ref) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![ambiente_id, conexao_id, novo.de_celula_id, para, novo.tipo, conteudo, origem_ref],
            )
            .map_err(db)?;
        let id = self.conn.last_insert_rowid();
        Ok(self
            .compartilhamentos_json(ambiente_id, None, Some(id), 1)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null))
    }

    /// Registra um pedido explícito de revisão. Em "Auditoria revisa Programação",
    /// Programação solicita (destino) e Auditoria recebe (origem). O pedido é apenas
    /// registrado como mensagem compartilhada; não dispara inferência automaticamente.
    pub fn solicitar_revisao(&mut self, conexao_id: i64, novo: PedidoRevisao) -> R<Value> {
        let (ambiente_id, revisor_id, solicitante_id, tipo_conexao, liberado) =
            self.conexao_basica(conexao_id)?;
        if tipo_conexao != "revisa" {
            return Err("Pedidos de revisão exigem uma conexão do tipo 'revisa'.".into());
        }
        if liberado != "mensagem" {
            return Err(
                "A conexão precisa liberar 'mensagem' para transportar o pedido de revisão.".into(),
            );
        }
        if novo.de_celula_id != solicitante_id {
            return Err(format!(
                "Nesta conexão, a célula {solicitante_id} é quem solicita a revisão."
            ));
        }
        let instrucao = texto(&novo.instrucao, "A instrução", 4_000, true)?;
        let contexto = conteudo_valido(&novo.contexto, "O contexto")?;
        let origem_ref = texto(&novo.origem_ref, "A referência de origem", 200, false)?;
        for celula in [solicitante_id, revisor_id] {
            if self.celula_basica(celula)?.1 != "ativa" {
                return Err("Células arquivadas não participam de pedidos de revisão.".into());
            }
        }
        let conteudo = format!(
            "PEDIDO DE REVISÃO\nInstrução: {instrucao}\n\nContexto compartilhado:\n{contexto}"
        );
        let conteudo = conteudo_valido(&conteudo, "O pedido de revisão")?;
        let origem_ref = if origem_ref.is_empty() {
            "pedido_revisao".to_string()
        } else {
            format!("pedido_revisao: {origem_ref}")
        };
        self.conn
            .execute(
                "INSERT INTO colmeia_compartilhamentos(ambiente_id, conexao_id, de_celula_id, para_celula_id, tipo, conteudo, origem_ref) VALUES(?1, ?2, ?3, ?4, 'mensagem', ?5, ?6)",
                params![ambiente_id, conexao_id, solicitante_id, revisor_id, conteudo, origem_ref],
            )
            .map_err(db)?;
        let id = self.conn.last_insert_rowid();
        Ok(self
            .compartilhamentos_json(ambiente_id, None, Some(id), 1)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null))
    }

    /// Conclui um pedido de revisão de forma atômica: registra a resposta no chat
    /// da célula revisora e a compartilha de volta com a célula solicitante.
    /// A IA precisa estar associada à célula revisora; uma resposta por pedido.
    pub fn responder_revisao(&mut self, pedido_id: i64, ia_id: i64, conteudo: &str) -> R<Value> {
        let conteudo = conteudo_valido(conteudo, "A resposta da revisão")?;
        let (
            ambiente_id,
            solicitante_id,
            revisor_id,
            conexao_id,
            origem_ref,
            tipo,
            conteudo_pedido,
        ) = self
            .conn
            .query_row(
                "SELECT ambiente_id, de_celula_id, para_celula_id, conexao_id, origem_ref, tipo, conteudo
                 FROM colmeia_compartilhamentos WHERE id=?1",
                [pedido_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| format!("O pedido de revisão {pedido_id} não existe."))?;
        if !origem_ref.starts_with("pedido_revisao")
            || tipo != "mensagem"
            || !conteudo_pedido.starts_with("PEDIDO DE REVISÃO\nInstrução:")
        {
            return Err("O compartilhamento informado não é um pedido de revisão válido.".into());
        }
        if let Some(conexao_id) = conexao_id {
            let conexao_valida: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM colmeia_conexoes
                     WHERE id=?1 AND ambiente_id=?2 AND origem_id=?3 AND destino_id=?4
                       AND tipo='revisa'",
                    params![conexao_id, ambiente_id, revisor_id, solicitante_id],
                    |r| r.get(0),
                )
                .map_err(db)?;
            if conexao_valida == 0 {
                return Err("A conexão original não corresponde a este pedido de revisão.".into());
            }
        }
        for celula in [solicitante_id, revisor_id] {
            if self.celula_basica(celula)?.1 != "ativa" {
                return Err("Células arquivadas não podem concluir pedidos de revisão.".into());
            }
        }
        // Reserva a escrita antes de conferir IA e duplicidade: duas respostas concorrentes
        // não podem concluir o mesmo pedido.
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db)?;
        let ia_valida: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM colmeia_celula_ias
                 WHERE id=?1 AND celula_id=?2 AND provider_id IS NOT NULL",
                params![ia_id, revisor_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if ia_valida == 0 {
            return Err(
                "A IA escolhida precisa estar associada à célula revisora e ter conexão de provedor."
                    .into(),
            );
        }
        let prefixo = format!("resposta_revisao:{pedido_id}:ia:");
        let ja_respondido: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM colmeia_compartilhamentos
                 WHERE ambiente_id=?1 AND substr(origem_ref, 1, length(?2))=?2",
                params![ambiente_id, prefixo],
                |r| r.get(0),
            )
            .map_err(db)?;
        if ja_respondido > 0 {
            return Err("Este pedido de revisão já recebeu uma resposta.".into());
        }
        tx.execute(
            "INSERT INTO colmeia_mensagens(celula_id, papel, ia_id, conteudo)
             VALUES(?1, 'ia', ?2, ?3)",
            params![revisor_id, ia_id, conteudo],
        )
        .map_err(db)?;
        let mensagem_id = tx.last_insert_rowid();
        let origem_ref = format!("{prefixo}{ia_id}");
        tx.execute(
            "INSERT INTO colmeia_compartilhamentos
             (ambiente_id, conexao_id, de_celula_id, para_celula_id, tipo, conteudo, origem_ref)
             VALUES(?1, ?2, ?3, ?4, 'mensagem', ?5, ?6)",
            params![
                ambiente_id,
                conexao_id,
                revisor_id,
                solicitante_id,
                conteudo,
                origem_ref
            ],
        )
        .map_err(db)?;
        let resposta_id = tx.last_insert_rowid();
        tx.commit().map_err(db)?;

        let mensagem = self
            .mensagens_json(revisor_id, mensagem_id - 1, 1)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null);
        let resposta = self
            .compartilhamentos_json(ambiente_id, None, Some(resposta_id), 1)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null);
        Ok(
            json!({ "mensagem": mensagem, "resposta": resposta, "pedido_id": pedido_id, "ia_id": ia_id }),
        )
    }
    /// Registra que a célula solicitante aceitou uma resposta de revisão.
    /// A avaliação é um evento de histórico, não altera nem apaga o pedido ou a resposta.
    pub fn aceitar_revisao(&mut self, resposta_id: i64, comentario: &str) -> R<Value> {
        let comentario = texto(comentario, "O comentário", 4_000, false)?;
        let (ambiente_id, revisor_id, solicitante_id, conexao_id, tipo_resposta, origem_ref) = self
            .conn
            .query_row(
                "SELECT ambiente_id, de_celula_id, para_celula_id, conexao_id, tipo, origem_ref
                 FROM colmeia_compartilhamentos WHERE id=?1",
                [resposta_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| format!("A resposta de revisão {resposta_id} não existe."))?;
        let partes: Vec<&str> = origem_ref.split(':').collect();
        if tipo_resposta != "mensagem"
            || partes.len() != 4
            || partes[0] != "resposta_revisao"
            || partes[2] != "ia"
            || partes[3].parse::<i64>().is_err()
        {
            return Err(
                "O compartilhamento informado não é uma resposta de revisão válida.".into(),
            );
        }
        let pedido_id = partes[1]
            .parse::<i64>()
            .map_err(|_| "A referência da resposta não contém um pedido válido.")?;
        let (
            ambiente_pedido,
            solicitante_pedido,
            revisor_pedido,
            conexao_pedido,
            tipo_pedido,
            origem_pedido,
            conteudo_pedido,
        ) = self
            .conn
            .query_row(
                "SELECT ambiente_id, de_celula_id, para_celula_id, conexao_id, tipo, origem_ref, conteudo
                 FROM colmeia_compartilhamentos WHERE id=?1",
                [pedido_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| format!("O pedido de revisão {pedido_id} não existe."))?;
        if ambiente_pedido != ambiente_id
            || solicitante_pedido != solicitante_id
            || revisor_pedido != revisor_id
            || conexao_pedido != conexao_id
            || tipo_pedido != "mensagem"
            || !origem_pedido.starts_with("pedido_revisao")
            || !conteudo_pedido.starts_with("PEDIDO DE REVISÃO\nInstrução:")
        {
            return Err("A resposta não corresponde ao pedido de revisão original.".into());
        }
        if let Some(conexao_id) = conexao_id {
            let conexao_valida: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM colmeia_conexoes
                     WHERE id=?1 AND ambiente_id=?2 AND origem_id=?3 AND destino_id=?4
                       AND tipo='revisa'",
                    params![conexao_id, ambiente_id, revisor_id, solicitante_id],
                    |r| r.get(0),
                )
                .map_err(db)?;
            if conexao_valida == 0 {
                return Err(
                    "A conexão original não corresponde a esta resposta de revisão.".into(),
                );
            }
        }
        for celula in [solicitante_id, revisor_id] {
            if self.celula_basica(celula)?.1 != "ativa" {
                return Err("Células arquivadas não podem avaliar pedidos de revisão.".into());
            }
        }

        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db)?;
        let origem_ref = format!("avaliacao_revisao:{pedido_id}:aceita");
        let ja_avaliada: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM colmeia_compartilhamentos
                 WHERE ambiente_id=?1 AND origem_ref=?2",
                params![ambiente_id, origem_ref],
                |r| r.get(0),
            )
            .map_err(db)?;
        if ja_avaliada > 0 {
            return Err("Esta resposta de revisão já foi aceita.".into());
        }
        let conteudo = if comentario.is_empty() {
            "AVALIAÇÃO DE REVISÃO\nStatus: aceita".to_string()
        } else {
            format!("AVALIAÇÃO DE REVISÃO\nStatus: aceita\nComentário: {comentario}")
        };
        tx.execute(
            "INSERT INTO colmeia_compartilhamentos
             (ambiente_id, conexao_id, de_celula_id, para_celula_id, tipo, conteudo, origem_ref)
             VALUES(?1, ?2, ?3, ?4, 'mensagem', ?5, ?6)",
            params![
                ambiente_id,
                conexao_id,
                solicitante_id,
                revisor_id,
                conteudo,
                origem_ref
            ],
        )
        .map_err(db)?;
        let avaliacao_id = tx.last_insert_rowid();
        tx.commit().map_err(db)?;

        Ok(self
            .compartilhamentos_json(ambiente_id, None, Some(avaliacao_id), 1)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null))
    }

    fn compartilhamentos_json(
        &self,
        ambiente_id: i64,
        celula_id: Option<i64>,
        so: Option<i64>,
        limite: i64,
    ) -> R<Vec<Value>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT k.id, k.conexao_id, k.de_celula_id, d.titulo, k.para_celula_id, p.titulo,
                        k.tipo, k.conteudo, k.origem_ref, k.created_at
                 FROM colmeia_compartilhamentos k
                 JOIN colmeia_celulas d ON d.id=k.de_celula_id
                 JOIN colmeia_celulas p ON p.id=k.para_celula_id
                 WHERE k.ambiente_id=?1
                   AND (?2 IS NULL OR k.de_celula_id=?2 OR k.para_celula_id=?2)
                   AND (?3 IS NULL OR k.id=?3)
                 ORDER BY k.id DESC LIMIT ?4",
            )
            .map_err(db)?;
        let linhas = stmt
            .query_map(params![ambiente_id, celula_id, so, limite], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "conexao_id": r.get::<_, Option<i64>>(1)?,
                    "de_celula_id": r.get::<_, i64>(2)?,
                    "de_titulo": r.get::<_, String>(3)?,
                    "para_celula_id": r.get::<_, i64>(4)?,
                    "para_titulo": r.get::<_, String>(5)?,
                    "tipo": r.get::<_, String>(6)?,
                    "conteudo": r.get::<_, String>(7)?,
                    "origem_ref": r.get::<_, String>(8)?,
                    "created_at": r.get::<_, String>(9)?,
                }))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(linhas)
    }

    /// O que já circulou na Colmeia (mais recente primeiro), opcionalmente só de uma célula.
    pub fn listar_compartilhamentos(
        &self,
        ambiente_id: i64,
        celula_id: Option<i64>,
        limite: Option<i64>,
    ) -> R<Value> {
        self.exigir_ambiente(ambiente_id)?;
        let limite = limite.unwrap_or(100).clamp(1, 500);
        Ok(json!({
            "compartilhamentos": self.compartilhamentos_json(ambiente_id, celula_id, None, limite)?
        }))
    }
}

// ---------------------------------------------------------------------------------------------
// Conversa de cada célula e visão completa da Colmeia
// ---------------------------------------------------------------------------------------------
impl Store {
    pub fn adicionar_mensagem(&mut self, celula_id: i64, nova: NovaMensagem) -> R<Value> {
        self.celula_basica(celula_id)?;
        if !["usuario", "ia", "sistema"].contains(&nova.papel.as_str()) {
            return Err("Papel inválido: use usuario, ia ou sistema.".into());
        }
        if let Some(ia) = nova.ia_id {
            let pertence: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM colmeia_celula_ias WHERE id=?1 AND celula_id=?2",
                    params![ia, celula_id],
                    |r| r.get(0),
                )
                .map_err(db)?;
            if pertence == 0 {
                return Err("A IA informada não está associada a esta célula.".into());
            }
        }
        let conteudo = conteudo_valido(&nova.conteudo, "A mensagem")?;
        self.conn
            .execute(
                "INSERT INTO colmeia_mensagens(celula_id, papel, ia_id, conteudo) VALUES(?1, ?2, ?3, ?4)",
                params![celula_id, nova.papel, nova.ia_id, conteudo],
            )
            .map_err(db)?;
        let id = self.conn.last_insert_rowid();
        Ok(self
            .mensagens_json(celula_id, id - 1, 1)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null))
    }

    fn mensagens_json(&self, celula_id: i64, depois_de: i64, limite: i64) -> R<Vec<Value>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, papel, ia_id, conteudo, created_at FROM colmeia_mensagens
                 WHERE celula_id=?1 AND id>?2 ORDER BY id LIMIT ?3",
            )
            .map_err(db)?;
        let linhas = stmt
            .query_map(params![celula_id, depois_de, limite], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "celula_id": celula_id,
                    "papel": r.get::<_, String>(1)?,
                    "ia_id": r.get::<_, Option<i64>>(2)?,
                    "conteudo": r.get::<_, String>(3)?,
                    "created_at": r.get::<_, String>(4)?,
                }))
            })
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        Ok(linhas)
    }

    /// Conversa da célula em ordem cronológica; `depois_de` permite continuar de onde parou.
    pub fn listar_mensagens(
        &self,
        celula_id: i64,
        depois_de: Option<i64>,
        limite: Option<i64>,
    ) -> R<Value> {
        self.celula_basica(celula_id)?;
        let mensagens = self.mensagens_json(
            celula_id,
            depois_de.unwrap_or(0),
            limite.unwrap_or(200).clamp(1, 500),
        )?;
        Ok(json!({ "mensagens": mensagens }))
    }

    /// Tudo o que a tela precisa para desenhar uma Colmeia. O "modo" é derivado das IAs: uma
    /// única IA distinta em todas as células = `single_ia`; duas ou mais = `chat`.
    pub fn grafo(&self, ambiente_id: i64) -> R<Value> {
        let ambiente = self.ambiente(ambiente_id)?;
        let celulas = self.celulas_json(ambiente_id, None)?;
        let redes = self.redes_json(ambiente_id, None)?;
        let conexoes = self.conexoes_json(ambiente_id, None)?;
        let ias_distintas: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(DISTINCT COALESCE(i.provider_id, -1) || ':' || i.rotulo)
                 FROM colmeia_celula_ias i JOIN colmeia_celulas c ON c.id=i.celula_id
                 WHERE c.ambiente_id=?1",
                [ambiente_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        let modo = match ias_distintas {
            0 => "sem_ia",
            1 => "single_ia",
            _ => "chat",
        };
        Ok(json!({
            "ambiente": ambiente,
            "celulas": celulas,
            "redes": redes,
            "conexoes": conexoes,
            "resumo": {
                "celulas": celulas.len(),
                "redes": redes.len(),
                "conexoes": conexoes.len(),
                "ias_distintas": ias_distintas,
                "modo_derivado": modo,
            },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::fileio::scratch_dir;

    fn nova(titulo: &str) -> NovaCelula {
        NovaCelula {
            titulo: titulo.into(),
            ..Default::default()
        }
    }

    fn conexao(origem: i64, destino: i64, tipo: &str) -> NovaConexao {
        NovaConexao {
            origem_id: origem,
            destino_id: destino,
            tipo: tipo.into(),
            compartilha: None,
            rotulo: String::new(),
        }
    }

    fn id(valor: &Value) -> i64 {
        valor["id"].as_i64().unwrap()
    }

    /// Colmeia de desenvolvimento do documento conceitual: Planejamento, Programação, Auditoria
    /// e Documentação.
    struct Cena {
        s: Store,
        amb: i64,
        plan: i64,
        prog: i64,
        aud: i64,
        doc: i64,
    }

    fn cena() -> Cena {
        let mut s = Store::memory();
        let amb = id(&s.criar_ambiente("Desenvolvimento", "").unwrap());
        let mut celula = |titulo: &str, funcao: &str| {
            id(&s
                .criar_celula(
                    amb,
                    NovaCelula {
                        funcao: funcao.into(),
                        ..nova(titulo)
                    },
                )
                .unwrap())
        };
        let plan = celula("Planejamento", "decompor a missão");
        let prog = celula("Programação", "implementar");
        let aud = celula("Auditoria", "procurar erros");
        let doc = celula("Documentação", "registrar decisões");
        Cena {
            s,
            amb,
            plan,
            prog,
            aud,
            doc,
        }
    }

    #[test]
    fn creates_versioned_database_and_refuses_foreign_ones_without_changing_them() {
        let dir = scratch_dir("colmeia-schema");
        let path = dir.join("colmeia.sqlite3");
        Store::open_at(&path).unwrap();
        let version = |p: &Path| -> i64 {
            Connection::open(p)
                .unwrap()
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(version(&path), SCHEMA_VERSION);
        Store::open_at(&path).unwrap(); // reabrir valida e aceita

        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 7)
            .unwrap();
        let erro = Store::open_at(&path).err().unwrap();
        assert!(erro.contains("versão 7"), "{erro}");
        assert_eq!(version(&path), 7);

        let alheio = dir.join("alheio.db");
        Connection::open(&alheio)
            .unwrap()
            .execute_batch("CREATE TABLE preservar(v TEXT); INSERT INTO preservar VALUES('ok');")
            .unwrap();
        assert!(Store::open_at(&alheio).is_err());
        let valor: String = Connection::open(&alheio)
            .unwrap()
            .query_row("SELECT v FROM preservar", [], |r| r.get(0))
            .unwrap();
        assert_eq!(valor, "ok");
        assert_eq!(version(&alheio), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn declared_tables_match_the_real_schema_and_the_catalog() {
        let s = Store::memory();
        let mut reais: Vec<String> = s
            .conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        reais.sort();
        let mut declaradas: Vec<String> = TABELAS.iter().map(|t| t.to_string()).collect();
        declaradas.sort();
        assert_eq!(reais, declaradas);
        let catalogo = crate::storage::catalog::DATABASES
            .iter()
            .find(|d| d.file_name == paths::DB_COLMEIA)
            .expect("colmeia no catálogo");
        for tabela in TABELAS {
            assert!(catalogo.owns.contains(tabela), "{tabela} fora do catálogo");
        }
        let violacoes: i64 = s
            .conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(violacoes, 0);
    }

    #[test]
    fn moving_a_cell_changes_only_its_appearance() {
        let mut c = cena();
        let x = id(&c
            .s
            .criar_conexao(c.amb, conexao(c.plan, c.prog, "envia"))
            .unwrap());
        let rede = id(&c.s.criar_rede(c.amb, "Desenvolvimento", "", "").unwrap());
        c.s.adicionar_celula_na_rede(rede, c.prog).unwrap();
        c.s.adicionar_ia(
            c.prog,
            NovaIa {
                provider_id: None,
                rotulo: "IA B".into(),
                papel: "programar".into(),
            },
        )
        .unwrap();
        let antes = c.s.grafo(c.amb).unwrap();

        let layout =
            c.s.definir_layout(
                c.prog,
                AtualizaLayout {
                    x: Some(900.0),
                    y: Some(-300.0),
                    cor: Some("#FFAA00".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(layout["x"], 900.0);
        assert_eq!(layout["cor"], "#ffaa00");
        assert_eq!(
            layout["largura"], 220.0,
            "campos não informados ficam como estavam"
        );

        let depois = c.s.grafo(c.amb).unwrap();
        assert_eq!(antes["conexoes"], depois["conexoes"]);
        assert_eq!(antes["redes"], depois["redes"]);
        for chave in ["id", "titulo", "funcao", "indice", "estado", "ias", "redes"] {
            let a: Vec<_> = antes["celulas"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v[chave].clone())
                .collect();
            let d: Vec<_> = depois["celulas"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v[chave].clone())
                .collect();
            assert_eq!(a, d, "{chave} mudou ao arrastar");
        }
        assert_ne!(
            antes["celulas"][1]["layout"],
            depois["celulas"][1]["layout"]
        );
        assert_eq!(c.s.conexao(x).unwrap()["origem_id"], c.plan);
    }

    #[test]
    fn layout_rejects_garbage() {
        let mut c = cena();
        for patch in [
            AtualizaLayout {
                x: Some(f64::NAN),
                ..Default::default()
            },
            AtualizaLayout {
                x: Some(1e12),
                ..Default::default()
            },
            AtualizaLayout {
                largura: Some(0.0),
                ..Default::default()
            },
            AtualizaLayout {
                altura: Some(99999.0),
                ..Default::default()
            },
            AtualizaLayout {
                cor: Some("vermelho".into()),
                ..Default::default()
            },
        ] {
            assert!(c.s.definir_layout(c.plan, patch).is_err());
        }
        assert!(c.s.definir_layout(9999, AtualizaLayout::default()).is_err());
    }

    #[test]
    fn a_cell_can_belong_to_many_networks_without_copies() {
        let mut c = cena();
        let dev = id(&c
            .s
            .criar_rede(c.amb, "Desenvolvimento", "", "#3fd68f")
            .unwrap());
        let aud = id(&c.s.criar_rede(c.amb, "Auditoria", "", "").unwrap());
        let testes = id(&c.s.criar_rede(c.amb, "Testes", "", "").unwrap());
        for rede in [dev, aud, testes] {
            c.s.adicionar_celula_na_rede(rede, c.prog).unwrap();
            c.s.adicionar_celula_na_rede(rede, c.prog).unwrap(); // idempotente
        }
        c.s.adicionar_celula_na_rede(aud, c.aud).unwrap();

        let celula = c.s.celula(c.prog).unwrap();
        assert_eq!(celula["redes"], json!([dev, aud, testes]));
        let total: i64 =
            c.s.conn
                .query_row(
                    "SELECT COUNT(*) FROM colmeia_celulas WHERE titulo='Programação'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
        assert_eq!(total, 1, "a célula não foi duplicada");
        assert_eq!(c.s.rede(aud).unwrap()["celulas"], json!([c.prog, c.aud]));

        // excluir a rede desfaz o agrupamento, não a célula
        c.s.excluir_rede(testes).unwrap();
        assert_eq!(c.s.celula(c.prog).unwrap()["redes"], json!([dev, aud]));
        c.s.remover_celula_da_rede(aud, c.prog).unwrap();
        assert_eq!(c.s.rede(aud).unwrap()["celulas"], json!([c.aud]));
        // excluir a célula tira a participação
        c.s.excluir_celula(c.aud).unwrap();
        assert_eq!(c.s.rede(aud).unwrap()["celulas"], json!([]));
        assert!(c
            .s
            .criar_rede(c.amb, "Auditoria", "", "")
            .unwrap_err()
            .contains("Já existe"));
    }

    #[test]
    fn function_can_change_and_every_change_is_kept() {
        let mut c = cena();
        c.s.atualizar_celula(
            c.prog,
            AtualizaCelula {
                funcao: Some("revisar".into()),
                ..Default::default()
            },
        )
        .unwrap();
        c.s.atualizar_celula(
            c.prog,
            AtualizaCelula {
                funcao: Some("revisar".into()),
                ..Default::default()
            },
        )
        .unwrap(); // igual: sem novo registro
        c.s.atualizar_celula(
            c.prog,
            AtualizaCelula {
                funcao: Some("documentar".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(c.s.celula(c.prog).unwrap()["funcao"], "documentar");
        let h = c.s.historico_funcoes(c.prog).unwrap();
        let textos: Vec<_> = h["funcoes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["funcao"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(textos, ["documentar", "revisar", "implementar"]);
    }

    #[test]
    fn index_is_unique_per_hive_and_can_be_cleared() {
        let mut c = cena();
        c.s.atualizar_celula(
            c.plan,
            AtualizaCelula {
                indice: Some(Some("1.1".into())),
                ..Default::default()
            },
        )
        .unwrap();
        let erro =
            c.s.atualizar_celula(
                c.prog,
                AtualizaCelula {
                    indice: Some(Some(" 1.1 ".into())),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(erro.contains("já está em uso"), "{erro}");
        // outra Colmeia pode reutilizar o mesmo índice
        let outra = id(&c.s.criar_ambiente("Outra", "").unwrap());
        c.s.criar_celula(
            outra,
            NovaCelula {
                indice: Some("1.1".into()),
                ..nova("X")
            },
        )
        .unwrap();
        // null limpa; texto vazio também
        let limpa =
            c.s.atualizar_celula(
                c.plan,
                AtualizaCelula {
                    indice: Some(None),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(limpa["indice"].is_null());
        c.s.atualizar_celula(
            c.prog,
            AtualizaCelula {
                indice: Some(Some("1.1".into())),
                ..Default::default()
            },
        )
        .unwrap();
        let vazio =
            c.s.atualizar_celula(
                c.prog,
                AtualizaCelula {
                    indice: Some(Some("  ".into())),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(vazio["indice"].is_null());
        // ausente não mexe
        c.s.atualizar_celula(
            c.aud,
            AtualizaCelula {
                indice: Some(Some("1.3".into())),
                ..Default::default()
            },
        )
        .unwrap();
        let igual =
            c.s.atualizar_celula(
                c.aud,
                AtualizaCelula {
                    titulo: Some("Auditoria 2".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(igual["indice"], "1.3");
    }

    #[test]
    fn index_field_distinguishes_missing_from_null_in_json() {
        let ausente: AtualizaCelula = serde_json::from_str(r#"{"titulo":"a"}"#).unwrap();
        let nulo: AtualizaCelula = serde_json::from_str(r#"{"indice":null}"#).unwrap();
        let texto: AtualizaCelula = serde_json::from_str(r#"{"indice":"2"}"#).unwrap();
        assert_eq!(ausente.indice, None);
        assert_eq!(nulo.indice, Some(None));
        assert_eq!(texto.indice, Some(Some("2".into())));
    }

    #[test]
    fn connection_rules() {
        let mut c = cena();
        let (plan, prog, aud, doc) = (c.plan, c.prog, c.aud, c.doc);
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(plan, plan, "envia"))
            .unwrap_err()
            .contains("ela mesma"));
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(plan, prog, "adora"))
            .unwrap_err()
            .contains("Tipo de conexão"));

        let primeira =
            c.s.criar_conexao(c.amb, conexao(plan, prog, "envia"))
                .unwrap();
        assert_eq!(primeira["compartilha"], "nada", "nada circula por padrão");
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(plan, prog, "envia"))
            .unwrap_err()
            .contains("já têm"));
        // mesmo par, outro tipo, é permitido
        c.s.criar_conexao(c.amb, conexao(plan, prog, "colabora_com"))
            .unwrap();

        // colabora_com é simétrico: B↔A é a mesma relação que A↔B
        let invertida =
            c.s.criar_conexao(c.amb, conexao(prog, plan, "colabora_com"))
                .unwrap_err();
        assert!(invertida.contains("já têm"), "{invertida}");
        let normalizada =
            c.s.criar_conexao(c.amb, conexao(doc, aud, "colabora_com"))
                .unwrap();
        assert_eq!(
            (
                normalizada["origem_id"].as_i64().unwrap(),
                normalizada["destino_id"].as_i64().unwrap()
            ),
            (aud, doc)
        );
        assert_eq!(normalizada["bilateral"], true);

        // dependência circular, direta e indireta
        c.s.criar_conexao(c.amb, conexao(doc, aud, "depende_de"))
            .unwrap();
        c.s.criar_conexao(c.amb, conexao(aud, prog, "depende_de"))
            .unwrap();
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(aud, doc, "depende_de"))
            .unwrap_err()
            .contains("circular"));
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(prog, doc, "depende_de"))
            .unwrap_err()
            .contains("circular"));
        c.s.criar_conexao(c.amb, conexao(prog, plan, "depende_de"))
            .unwrap();
        // 'revisa' pode formar ciclo: só depende_de bloqueia execução
        c.s.criar_conexao(c.amb, conexao(aud, prog, "revisa"))
            .unwrap();
        c.s.criar_conexao(c.amb, conexao(prog, aud, "revisa"))
            .unwrap();

        // célula arquivada não recebe conexão nova
        c.s.atualizar_celula(
            plan,
            AtualizaCelula {
                estado: Some("arquivada".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(plan, aud, "envia"))
            .unwrap_err()
            .contains("arquivadas"));
    }

    #[test]
    fn connections_never_mix_hives() {
        let mut c = cena();
        let outra = id(&c.s.criar_ambiente("Outra", "").unwrap());
        let estranha = id(&c.s.criar_celula(outra, nova("Estranha")).unwrap());
        assert!(c
            .s
            .criar_conexao(c.amb, conexao(c.plan, estranha, "envia"))
            .unwrap_err()
            .contains("mesma Colmeia"));
        let rede = id(&c.s.criar_rede(c.amb, "R", "", "").unwrap());
        assert!(c
            .s
            .adicionar_celula_na_rede(rede, estranha)
            .unwrap_err()
            .contains("diferentes"));
        // mesmo contornando as checagens em Rust, o banco recusa (chave composta)
        let direto = c.s.conn.execute(
            "INSERT INTO colmeia_conexoes(ambiente_id, origem_id, destino_id, tipo) VALUES(?1, ?2, ?3, 'envia')",
            params![c.amb, c.plan, estranha],
        );
        assert!(direto.is_err());
        let direto = c.s.conn.execute(
            "INSERT INTO colmeia_rede_celulas(rede_id, celula_id, ambiente_id) VALUES(?1, ?2, ?3)",
            params![rede, estranha, c.amb],
        );
        assert!(direto.is_err());
    }

    #[test]
    fn review_request_uses_review_edge_in_reverse_and_records_explicit_context() {
        let mut c = cena();
        let revisa = id(&c
            .s
            .criar_conexao(
                c.amb,
                NovaConexao {
                    compartilha: Some("mensagem".into()),
                    ..conexao(c.aud, c.prog, "revisa")
                },
            )
            .unwrap());
        let pedido = PedidoRevisao {
            de_celula_id: c.prog,
            instrucao: "Revise a implementação e aponte riscos.".into(),
            contexto: "Trecho selecionado: fn processar() {}".into(),
            origem_ref: "mensagem 12".into(),
        };
        let salvo = c.s.solicitar_revisao(revisa, pedido).unwrap();
        assert_eq!(salvo["de_celula_id"], c.prog);
        assert_eq!(salvo["para_celula_id"], c.aud);
        assert_eq!(salvo["tipo"], "mensagem");
        assert_eq!(salvo["origem_ref"], "pedido_revisao: mensagem 12");
        assert!(salvo["conteudo"]
            .as_str()
            .unwrap()
            .contains("Revise a implementação"));
        assert!(salvo["conteudo"]
            .as_str()
            .unwrap()
            .contains("Trecho selecionado"));

        let recebidos =
            c.s.listar_compartilhamentos(c.amb, Some(c.aud), None)
                .unwrap();
        assert_eq!(recebidos["compartilhamentos"].as_array().unwrap().len(), 1);

        let ia_aud = id(&c
            .s
            .adicionar_ia(
                c.aud,
                NovaIa {
                    provider_id: Some(77),
                    rotulo: "IA Revisora".into(),
                    papel: "auditoria".into(),
                },
            )
            .unwrap());
        let ia_solicitante = id(&c
            .s
            .adicionar_ia(
                c.prog,
                NovaIa {
                    provider_id: Some(78),
                    rotulo: "IA da solicitante".into(),
                    papel: "programação".into(),
                },
            )
            .unwrap());
        assert!(c
            .s
            .responder_revisao(
                salvo["id"].as_i64().unwrap(),
                ia_solicitante,
                "Esta IA pertence à célula errada.",
            )
            .unwrap_err()
            .contains("associada à célula revisora"));

        let resposta =
            c.s.responder_revisao(
                salvo["id"].as_i64().unwrap(),
                ia_aud,
                "A implementação está correta, mas falta validar entrada vazia.",
            )
            .unwrap();
        assert_eq!(resposta["mensagem"]["papel"], "ia");
        assert_eq!(resposta["mensagem"]["ia_id"], ia_aud);
        assert_eq!(resposta["resposta"]["de_celula_id"], c.aud);
        assert_eq!(resposta["resposta"]["para_celula_id"], c.prog);
        assert_eq!(
            resposta["resposta"]["origem_ref"],
            format!("resposta_revisao:{}:ia:{ia_aud}", salvo["id"])
        );
        assert!(c
            .s
            .responder_revisao(
                salvo["id"].as_i64().unwrap(),
                ia_aud,
                "Uma segunda resposta não deve ser aceita.",
            )
            .unwrap_err()
            .contains("já recebeu uma resposta"));

        let devolvidas =
            c.s.listar_compartilhamentos(c.amb, Some(c.prog), None)
                .unwrap();
        assert!(devolvidas["compartilhamentos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["origem_ref"]
                == format!("resposta_revisao:{}:ia:{ia_aud}", salvo["id"])));

        let pedido_invertido = PedidoRevisao {
            de_celula_id: c.aud,
            instrucao: "Revisar".into(),
            contexto: "Contexto".into(),
            origem_ref: String::new(),
        };
        assert!(c
            .s
            .solicitar_revisao(revisa, pedido_invertido)
            .unwrap_err()
            .contains("quem solicita"));

        let envia = id(&c
            .s
            .criar_conexao(c.amb, conexao(c.plan, c.prog, "envia"))
            .unwrap());
        let pedido_na_conexao_errada = PedidoRevisao {
            de_celula_id: c.prog,
            instrucao: "Revisar".into(),
            contexto: "Contexto".into(),
            origem_ref: String::new(),
        };
        assert!(c
            .s
            .solicitar_revisao(envia, pedido_na_conexao_errada)
            .unwrap_err()
            .contains("tipo 'revisa'"));
    }

    #[test]
    fn nothing_is_shared_until_the_user_allows_it_and_direction_is_respected() {
        let mut c = cena();
        let envia = id(&c
            .s
            .criar_conexao(c.amb, conexao(c.plan, c.prog, "envia"))
            .unwrap());
        let novo = |de: i64, tipo: &str| NovoCompartilhamento {
            de_celula_id: de,
            tipo: tipo.into(),
            conteudo: "Especificação v1".into(),
            origem_ref: "msg 12".into(),
        };

        // padrão: bloqueado
        let erro = c.s.compartilhar(envia, novo(c.plan, "resumo")).unwrap_err();
        assert!(erro.contains("não libera"), "{erro}");
        // liberar só "resumo": outro tipo continua barrado
        c.s.atualizar_conexao(
            envia,
            AtualizaConexao {
                compartilha: Some("resumo".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(c
            .s
            .compartilhar(envia, novo(c.plan, "mensagem"))
            .unwrap_err()
            .contains("só libera 'resumo'"));
        // quem fornece em "plan envia prog" é plan, não prog
        assert!(c
            .s
            .compartilhar(envia, novo(c.prog, "resumo"))
            .unwrap_err()
            .contains("quem fornece"));
        let ok = c.s.compartilhar(envia, novo(c.plan, "resumo")).unwrap();
        assert_eq!(
            (
                ok["de_titulo"].as_str().unwrap(),
                ok["para_titulo"].as_str().unwrap()
            ),
            ("Planejamento", "Programação")
        );
        assert_eq!(ok["origem_ref"], "msg 12");

        // "aud revisa prog": o fornecedor é o destino (Programação entrega o trabalho)
        let revisa = id(&c
            .s
            .criar_conexao(
                c.amb,
                NovaConexao {
                    compartilha: Some("resultado".into()),
                    ..conexao(c.aud, c.prog, "revisa")
                },
            )
            .unwrap());
        assert!(c.s.compartilhar(revisa, novo(c.aud, "resultado")).is_err());
        let r = c.s.compartilhar(revisa, novo(c.prog, "resultado")).unwrap();
        assert_eq!(r["para_titulo"], "Auditoria");

        // colabora_com: qualquer ponta pode enviar, só os dois lados da conexão
        let colab = id(&c
            .s
            .criar_conexao(
                c.amb,
                NovaConexao {
                    compartilha: Some("selecao".into()),
                    ..conexao(c.doc, c.aud, "colabora_com")
                },
            )
            .unwrap());
        assert!(c.s.compartilhar(colab, novo(c.doc, "selecao")).is_ok());
        assert!(c.s.compartilhar(colab, novo(c.aud, "selecao")).is_ok());
        assert!(c
            .s
            .compartilhar(colab, novo(c.plan, "selecao"))
            .unwrap_err()
            .contains("não faz parte"));

        assert!(c
            .s
            .compartilhar(
                envia,
                NovoCompartilhamento {
                    conteudo: "  ".into(),
                    ..novo(c.plan, "resumo")
                }
            )
            .is_err());
        assert!(c
            .s
            .compartilhar(
                envia,
                NovoCompartilhamento {
                    conteudo: "x".repeat(MAX_CONTEUDO_BYTES + 1),
                    ..novo(c.plan, "resumo")
                }
            )
            .is_err());

        // o usuário consegue ver o que circulou, de onde veio e para onde foi
        let todos = c.s.listar_compartilhamentos(c.amb, None, None).unwrap();
        assert_eq!(todos["compartilhamentos"].as_array().unwrap().len(), 4);
        let da_plan =
            c.s.listar_compartilhamentos(c.amb, Some(c.plan), None)
                .unwrap();
        assert_eq!(da_plan["compartilhamentos"].as_array().unwrap().len(), 1);
        let limitado = c.s.listar_compartilhamentos(c.amb, None, Some(2)).unwrap();
        assert_eq!(limitado["compartilhamentos"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn shared_history_survives_connection_removal_and_blocks_cell_deletion() {
        let mut c = cena();
        let x = id(&c
            .s
            .criar_conexao(
                c.amb,
                NovaConexao {
                    compartilha: Some("artefato".into()),
                    ..conexao(c.plan, c.prog, "envia")
                },
            )
            .unwrap());
        c.s.compartilhar(
            x,
            NovoCompartilhamento {
                de_celula_id: c.plan,
                tipo: "artefato".into(),
                conteudo: "spec.md".into(),
                origem_ref: String::new(),
            },
        )
        .unwrap();

        c.s.excluir_conexao(x).unwrap();
        let historico = c.s.listar_compartilhamentos(c.amb, None, None).unwrap();
        let item = &historico["compartilhamentos"][0];
        assert!(
            item["conexao_id"].is_null(),
            "histórico fica, sem a ligação"
        );
        assert_eq!(item["conteudo"], "spec.md");

        let erro = c.s.excluir_celula(c.plan).unwrap_err();
        assert!(erro.contains("arquive"), "{erro}");
        let arquivada =
            c.s.atualizar_celula(
                c.plan,
                AtualizaCelula {
                    estado: Some("arquivada".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(arquivada["estado"], "arquivada");
        // célula sem histórico exclui normalmente
        c.s.excluir_celula(c.doc).unwrap();
    }

    #[test]
    fn deleting_a_hive_removes_everything_it_owns() {
        let mut c = cena();
        let x = id(&c
            .s
            .criar_conexao(
                c.amb,
                NovaConexao {
                    compartilha: Some("resumo".into()),
                    ..conexao(c.plan, c.prog, "envia")
                },
            )
            .unwrap());
        c.s.compartilhar(
            x,
            NovoCompartilhamento {
                de_celula_id: c.plan,
                tipo: "resumo".into(),
                conteudo: "r".into(),
                origem_ref: String::new(),
            },
        )
        .unwrap();
        let rede = id(&c.s.criar_rede(c.amb, "R", "", "").unwrap());
        c.s.adicionar_celula_na_rede(rede, c.prog).unwrap();
        c.s.adicionar_ia(
            c.prog,
            NovaIa {
                provider_id: None,
                rotulo: "IA".into(),
                papel: String::new(),
            },
        )
        .unwrap();
        c.s.adicionar_mensagem(
            c.prog,
            NovaMensagem {
                papel: "usuario".into(),
                ia_id: None,
                conteudo: "oi".into(),
            },
        )
        .unwrap();
        let outra = id(&c.s.criar_ambiente("Outra", "").unwrap());
        c.s.criar_celula(outra, nova("Fica")).unwrap();

        c.s.excluir_ambiente(c.amb).unwrap();
        let contar = |s: &Store, tabela: &str| -> i64 {
            s.conn
                .query_row(&format!("SELECT COUNT(*) FROM {tabela}"), [], |r| r.get(0))
                .unwrap()
        };
        for tabela in TABELAS {
            // só a célula "Fica" da outra Colmeia (e seu layout) pode sobrar
            let esperado = match tabela {
                "colmeia_ambientes" | "colmeia_celulas" | "colmeia_celula_layout" => 1,
                _ => 0,
            };
            assert_eq!(
                contar(&c.s, tabela),
                esperado,
                "{tabela} com linhas de sobra"
            );
        }
        assert_eq!(
            c.s.listar_ambientes().unwrap()["ambientes"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            c.s.grafo(outra).unwrap()["celulas"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(c.s.grafo(c.amb).is_err());
    }

    #[test]
    fn same_ai_can_work_in_many_cells_with_different_roles_and_cells_may_have_none() {
        let mut c = cena();
        let ia = |papel: &str| NovaIa {
            provider_id: Some(3),
            rotulo: "Claude".into(),
            papel: papel.into(),
        };
        c.s.adicionar_ia(c.prog, ia("programadora")).unwrap();
        c.s.adicionar_ia(c.aud, ia("revisora")).unwrap();
        c.s.adicionar_ia(c.prog, ia("testadora")).unwrap(); // mesma IA, outro papel, mesma célula
        assert!(c
            .s
            .adicionar_ia(c.prog, ia("testadora"))
            .unwrap_err()
            .contains("já está"));
        assert_eq!(
            c.s.celula(c.plan).unwrap()["ias"],
            json!([]),
            "célula pode ficar sem IA"
        );
        assert_eq!(
            c.s.celula(c.prog).unwrap()["ias"].as_array().unwrap().len(),
            2
        );

        let g = c.s.grafo(c.amb).unwrap();
        assert_eq!(g["resumo"]["ias_distintas"], 1);
        assert_eq!(g["resumo"]["modo_derivado"], "single_ia");

        c.s.adicionar_ia(
            c.plan,
            NovaIa {
                provider_id: None,
                rotulo: "Outra IA".into(),
                papel: String::new(),
            },
        )
        .unwrap();
        assert_eq!(c.s.grafo(c.amb).unwrap()["resumo"]["modo_derivado"], "chat");

        // remover IA não apaga a célula
        let ia_id = id(&c.s.celula(c.plan).unwrap()["ias"][0]);
        c.s.remover_ia(ia_id).unwrap();
        assert!(c.s.remover_ia(ia_id).is_err());
        assert_eq!(c.s.celula(c.plan).unwrap()["titulo"], "Planejamento");

        let mut s2 = Store::memory();
        let a = id(&s2.criar_ambiente("v", "").unwrap());
        assert_eq!(s2.grafo(a).unwrap()["resumo"]["modo_derivado"], "sem_ia");

        for ruim in [
            NovaIa {
                provider_id: Some(0),
                rotulo: "x".into(),
                papel: String::new(),
            },
            NovaIa {
                provider_id: None,
                rotulo: "  ".into(),
                papel: String::new(),
            },
        ] {
            assert!(c.s.adicionar_ia(c.aud, ruim).is_err());
        }
        for i in 0..MAX_IAS_POR_CELULA {
            let _ = c.s.adicionar_ia(
                c.doc,
                NovaIa {
                    provider_id: None,
                    rotulo: format!("IA {i}"),
                    papel: String::new(),
                },
            );
        }
        assert!(c
            .s
            .adicionar_ia(
                c.doc,
                NovaIa {
                    provider_id: None,
                    rotulo: "demais".into(),
                    papel: String::new()
                }
            )
            .unwrap_err()
            .contains("Limite"));
    }

    #[test]
    fn each_cell_keeps_its_own_conversation() {
        let mut c = cena();
        let ia = id(&c
            .s
            .adicionar_ia(
                c.prog,
                NovaIa {
                    provider_id: None,
                    rotulo: "IA".into(),
                    papel: String::new(),
                },
            )
            .unwrap());
        let m1 =
            c.s.adicionar_mensagem(
                c.prog,
                NovaMensagem {
                    papel: "usuario".into(),
                    ia_id: None,
                    conteudo: "implemente".into(),
                },
            )
            .unwrap();
        let m2 =
            c.s.adicionar_mensagem(
                c.prog,
                NovaMensagem {
                    papel: "ia".into(),
                    ia_id: Some(ia),
                    conteudo: "feito".into(),
                },
            )
            .unwrap();
        c.s.adicionar_mensagem(
            c.aud,
            NovaMensagem {
                papel: "usuario".into(),
                ia_id: None,
                conteudo: "outra conversa".into(),
            },
        )
        .unwrap();
        assert_eq!(m2["ia_id"], ia);

        let grafo = c.s.grafo(c.amb).unwrap();
        let celula_prog = grafo["celulas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|celula| celula["id"] == c.prog)
            .unwrap();
        assert_eq!(celula_prog["ultima_mensagem_usuario"], "implemente");
        assert_eq!(celula_prog["ultima_mensagem_ia"], "feito");
        let celula_aud = grafo["celulas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|celula| celula["id"] == c.aud)
            .unwrap();
        assert_eq!(celula_aud["ultima_mensagem_usuario"], "outra conversa");
        assert!(celula_aud["ultima_mensagem_ia"].is_null());

        let lista = c.s.listar_mensagens(c.prog, None, None).unwrap();
        let textos: Vec<_> = lista["mensagens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["conteudo"].as_str().unwrap())
            .collect();
        assert_eq!(textos, ["implemente", "feito"], "sem mistura entre células");
        let resto = c.s.listar_mensagens(c.prog, Some(id(&m1)), None).unwrap();
        assert_eq!(resto["mensagens"].as_array().unwrap().len(), 1);

        // IA de outra célula não pode "falar" aqui
        assert!(c
            .s
            .adicionar_mensagem(
                c.aud,
                NovaMensagem {
                    papel: "ia".into(),
                    ia_id: Some(ia),
                    conteudo: "x".into()
                }
            )
            .unwrap_err()
            .contains("não está associada"));
        assert!(c
            .s
            .adicionar_mensagem(
                c.prog,
                NovaMensagem {
                    papel: "robo".into(),
                    ia_id: None,
                    conteudo: "x".into()
                }
            )
            .is_err());
        assert!(c
            .s
            .adicionar_mensagem(
                c.prog,
                NovaMensagem {
                    papel: "usuario".into(),
                    ia_id: None,
                    conteudo: " ".into()
                }
            )
            .is_err());
        // remover a IA preserva a conversa
        c.s.remover_ia(ia).unwrap();
        let depois = c.s.listar_mensagens(c.prog, None, None).unwrap();
        assert_eq!(depois["mensagens"].as_array().unwrap().len(), 2);
        assert!(depois["mensagens"][1]["ia_id"].is_null());
    }

    #[test]
    fn input_limits_and_names() {
        let mut s = Store::memory();
        assert!(s.criar_ambiente("  ", "").is_err());
        assert!(s.criar_ambiente(&"a".repeat(121), "").is_err());
        let amb = id(&s.criar_ambiente(" Minha Colmeia ", "").unwrap());
        assert_eq!(s.ambiente(amb).unwrap()["nome"], "Minha Colmeia");
        assert!(s
            .criar_ambiente("Minha Colmeia", "")
            .unwrap_err()
            .contains("Já existe"));
        let outra = id(&s.criar_ambiente("Outra", "").unwrap());
        assert!(s
            .atualizar_ambiente(outra, Some("Minha Colmeia"), None)
            .is_err());
        assert_eq!(
            s.atualizar_ambiente(outra, Some("Renomeada"), Some("d"))
                .unwrap()["descricao"],
            "d"
        );

        assert!(s.criar_celula(amb, nova(" ")).is_err());
        assert!(s.criar_celula(amb, nova("a\u{0}b")).is_err());
        assert!(s
            .criar_celula(
                amb,
                NovaCelula {
                    cor: "azul".into(),
                    ..nova("ok")
                }
            )
            .is_err());
        assert!(s
            .criar_celula(
                amb,
                NovaCelula {
                    indice: Some("i".repeat(33)),
                    ..nova("ok")
                }
            )
            .is_err());
        assert!(s.criar_celula(999, nova("ok")).is_err());
        assert!(s
            .atualizar_celula(
                1,
                AtualizaCelula {
                    estado: Some("pausada".into()),
                    ..Default::default()
                }
            )
            .is_err());
        for _ in 0..MAX_CELULAS_POR_COLMEIA {
            s.criar_celula(amb, nova("c")).unwrap();
        }
        assert!(s
            .criar_celula(amb, nova("a mais"))
            .unwrap_err()
            .contains("Limite"));
    }

    #[test]
    fn new_cells_get_a_default_grid_position() {
        let mut s = Store::memory();
        let amb = id(&s.criar_ambiente("g", "").unwrap());
        let a = s.criar_celula(amb, nova("a")).unwrap();
        let b = s.criar_celula(amb, nova("b")).unwrap();
        assert_ne!(a["layout"]["x"], b["layout"]["x"]);
        let c = s
            .criar_celula(
                amb,
                NovaCelula {
                    x: Some(5.0),
                    y: Some(6.0),
                    ..nova("c")
                },
            )
            .unwrap();
        assert_eq!(
            (c["layout"]["x"].as_f64(), c["layout"]["y"].as_f64()),
            (Some(5.0), Some(6.0))
        );
    }

    #[test]
    fn supplier_follows_the_connection_type() {
        assert_eq!(fornecedor_consumidor("envia", 1, 2), (1, 2));
        assert_eq!(fornecedor_consumidor("recebe", 1, 2), (2, 1));
        assert_eq!(fornecedor_consumidor("revisa", 1, 2), (2, 1));
        assert_eq!(fornecedor_consumidor("depende_de", 1, 2), (2, 1));
    }
}
