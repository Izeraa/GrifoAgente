#!/usr/bin/env python3
"""Gera docs/verdades/Database/*: documentação dos bancos SQLite do Grifo derivada do CÓDIGO.

Princípio: nada é escrito de memória. Cada fato vem de uma destas fontes, e o documento diz qual:
  [CÓDIGO]    extraído do código-fonte Rust (DDL, constantes, pragmas, funções, SQL, rotas);
  [BANCO]     medido num banco SQLite criado de verdade a partir do DDL extraído do código;
  [VERIFICADO] conferência automática (regex) com arquivo:linha de evidência;
  [DOCUMENTO] regra declarada em docs/ (não é comportamento verificado).

Uso (na raiz do repositório):
  python3 scripts/gerar-verdades-database.py                 # gera/atualiza os TXT de verdades
  python3 scripts/gerar-verdades-database.py --create-dbs    # também cria os bancos em Database/
  python3 scripts/gerar-verdades-database.py --check         # só confere; não escreve nada

Somente biblioteca padrão do Python 3.
"""
import argparse
import os
import re
import sqlite3
import sys
import tempfile
import time
from collections import defaultdict

RUNTIME_MARK_SQL = "GRIFO AGENT — CONTRATO FÍSICO SQLITE"  # primeira linha do gerador em Rust
MARK_REGRAS = "GRIFO AGENT — REGRAS DO BANCO (VERDADES VERIFICADAS)"
MARK_FUNCOES = "GRIFO AGENT — FUNÇÕES E FLUXOS DO BANCO (VERDADES VERIFICADAS)"
MARK_LEIAME = "GRIFO AGENT — VERDADES: ACHADOS E MÉTODO"

# Bancos cujo DDL vem de `const SCHEMA_SQL`/`const SCHEMA` (arquivo Rust -> arquivo .sqlite).
OWNERS = {
    "src/database.rs": "memory.sqlite3",
    "src/system/git_history.rs": "git.sqlite3",
    "src/intelligence/providers/store.rs": "providers.sqlite3",
    "src/indices.rs": "logical_indices.sqlite3",
    "src/system/symbols.rs": "symbols.sqlite3",
    "src/ant_hat.rs": "work_tasks.sqlite3",
    "src/sentinel.rs": "sentinel.sqlite3",
    "src/system/workspace/projects.rs": "projects.sqlite3",
    "src/storage/task_repository.rs": "tasks.sqlite3",
    "src/colmeia/store.rs": "colmeia.sqlite3",
    "src/system/tree.rs": "trees/<nome>.sqlite",
    "src/modes/lego.rs": "lego/<nome>.sqlite",
}
# Tabelas criadas FORA do padrão (sem user_version) em grifo.sqlite3.
LEGACY_TABLE_SOURCES = {
    "src/intelligence/orchestrator.rs": ["orchestration_settings"],
    "src/intelligence/providers/catalog.rs": ["provider_models"],
}
# Quais bancos o runtime configura em WAL é DETECTADO no código; esta lista só dá a ordem.
ORDER = [
    "memory.sqlite3", "git.sqlite3", "providers.sqlite3", "logical_indices.sqlite3",
    "symbols.sqlite3", "work_tasks.sqlite3", "sentinel.sqlite3", "projects.sqlite3",
    "tasks.sqlite3", "colmeia.sqlite3", "trees/<nome>.sqlite", "lego/<nome>.sqlite",
]


# --------------------------------------------------------------------------------------
# Leitura e léxico mínimo de Rust
# --------------------------------------------------------------------------------------
def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def mask_rust(src):
    """Devolve (mascarado, literais). Comentários e conteúdo de strings viram espaços (mesmo
    comprimento, quebras de linha preservadas); literais = [(inicio, fim, texto)]."""
    out = list(src)
    literals = []
    i, n = 0, len(src)

    def blank(a, b):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
            continue
        if src.startswith("/*", i):
            j = src.find("*/", i + 2)
            j = n if j < 0 else j + 2
            blank(i, j)
            i = j
            continue
        prev_ok = i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")
        m = re.compile(r'(?:b?r)(#*)"').match(src, i) if prev_ok and c in "rb" else None
        if m:
            end = '"' + m.group(1)
            j = src.find(end, m.end())
            j = n if j < 0 else j
            literals.append((m.end(), j, src[m.end():j]))
            blank(m.end(), j)
            i = j + len(end)
            continue
        if c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            literals.append((i + 1, j, src[i + 1:j]))
            blank(i + 1, j)
            i = j + 1
            continue
        if c == "'":
            if i + 2 < n and src[i + 2] == "'" and src[i + 1] != "\\":
                i += 3
                continue
            if i + 3 < n and src[i + 1] == "\\" and src[i + 3] == "'":
                i += 4
                continue
        i += 1
    return "".join(out), literals


def line_of(src, index):
    return src.count("\n", 0, index) + 1


def match_brace(masked, open_index):
    depth = 0
    for k in range(open_index, len(masked)):
        if masked[k] == "{":
            depth += 1
        elif masked[k] == "}":
            depth -= 1
            if depth == 0:
                return k
    return len(masked) - 1

def match_delimiter(masked, open_index, opening="(", closing=")"):
    depth = 0
    for index in range(open_index, len(masked)):
        if masked[index] == opening:
            depth += 1
        elif masked[index] == closing:
            depth -= 1
            if depth == 0:
                return index
    return -1



class Fn:
    def __init__(self, file, name, start, body_start, body_end, vis, line, signature, is_test):
        self.file, self.name, self.start = file, name, start
        self.body_start, self.body_end = body_start, body_end
        self.vis, self.line, self.signature, self.is_test = vis, line, signature, is_test
        self.tables = defaultdict(set)  # tabela -> {'lê','grava','altera','apaga'}
        self.dynamic_sql = False
        self.creates_schema = False


def parse_functions(file, src):
    masked, literals = mask_rust(src)
    # regiões de teste: #[cfg(test)] seguido de `mod x {`
    test_spans = []
    for m in re.finditer(r"#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{", masked):
        open_i = m.end() - 1
        test_spans.append((m.start(), match_brace(masked, open_i)))
    fns = []
    for m in re.finditer(r"(?<![\w])fn\s+(\w+)", masked):
        name = m.group(1)
        j = m.end()
        depth = 0
        body = None
        while j < len(masked):
            ch = masked[j]
            if ch in "(<[":
                depth += 1
            elif ch in ")>]":
                # '->' não conta como fechamento
                if not (ch == ">" and masked[j - 1] == "-"):
                    depth -= 1
            elif ch == ";" and depth <= 0:
                break
            elif ch == "{" and depth <= 0:
                body = j
                break
            j += 1
        if body is None:
            continue
        end = match_brace(masked, body)
        head_start = masked.rfind("\n", 0, m.start()) + 1
        head = src[head_start:m.start()]
        vis = "privada"
        hv = re.search(r"pub(?:\(([^)]*)\))?\s*(?:async\s+)?(?:unsafe\s+)?$", head)
        if hv:
            vis = "pub" + (f"({hv.group(1)})" if hv.group(1) else "")
        in_test = any(a <= m.start() <= b for a, b in test_spans)
        pre = masked[max(0, head_start - 80):m.start()]
        if re.search(r"#\[(?:tokio::)?test\b", pre):
            in_test = True
        sig = " ".join(src[m.start():body].split())
        fn = Fn(file, name, m.start(), body, end, vis, line_of(src, m.start()), sig, in_test)
        # literais SQL dentro do corpo
        for a, b, text in literals:
            if body < a < end:
                fn_sql(fn, text)
        fns.append(fn)
    return fns, masked, literals


SQL_WORDS = re.compile(r"\b(SELECT|INSERT|UPDATE|DELETE|CREATE|PRAGMA|VACUUM|REPLACE)\b")


def fn_sql(fn, text):
    if not SQL_WORDS.search(text):
        return
    flat = " ".join(text.split())
    if re.search(r"BEGIN IMMEDIATE;\{SCHEMA", flat):
        fn.creates_schema = True
    if re.search(r"\{[^}]*\}", flat) and not re.search(r"BEGIN IMMEDIATE;\{SCHEMA", flat):
        fn.dynamic_sql = fn.dynamic_sql or bool(re.search(r"(FROM|INTO|UPDATE|JOIN)\s+\{", flat))
    fn.__dict__.setdefault("sql", []).append(flat)


def classify_tables(fn, known_tables):
    for flat in fn.__dict__.get("sql", []):
        scrub = re.sub(r"\bDELETE\s+FROM\s+(\w+)", lambda m: f"@DEL@ {m.group(1)}", flat, flags=re.I)
        for t in known_tables:
            if re.search(rf"\bINSERT\s+(?:OR\s+\w+\s+)?INTO\s+{t}\b", scrub, re.I) or re.search(
                rf"\bREPLACE\s+INTO\s+{t}\b", scrub, re.I
            ):
                fn.tables[t].add("grava")
            if re.search(rf"\bUPDATE\s+{t}\b", scrub, re.I):
                fn.tables[t].add("altera")
            if re.search(rf"@DEL@\s+{t}\b", scrub):
                fn.tables[t].add("apaga")
            if re.search(rf"\b(?:FROM|JOIN)\s+{t}\b", scrub, re.I):
                fn.tables[t].add("lê")
            if re.search(rf"\bCREATE\s+(?:UNIQUE\s+)?(?:TABLE|INDEX)\b[^;]*\b{t}\b", scrub, re.I) and re.search(
                r"IF NOT EXISTS", scrub, re.I
            ):
                fn.tables[t].add("cria (DDL)")


# --------------------------------------------------------------------------------------
# Extração do que vive no código
# --------------------------------------------------------------------------------------
def extract_consts(repo):
    text = read(os.path.join(repo, "src/storage/paths.rs"))
    return dict(re.findall(r'pub const (DB_[A-Z_]+): &str = "([^"]+)";', text))


def extract_ddl(repo):
    schemas = {}
    for rel, db in OWNERS.items():
        text = read(os.path.join(repo, rel))
        m = re.search(r'const (?:SCHEMA_SQL|SCHEMA): &str = "(.*?)";', text, re.S)
        if not m:
            sys.exit(f"ERRO: {rel} não declara SCHEMA/SCHEMA_SQL")
        if "\\" in m.group(1):
            sys.exit(f"ERRO: {rel}: DDL com escape Rust; o extrator não cobre este caso")
        v = re.search(r"const SCHEMA_VERSION: i64 = (\d+);", text)
        schemas[db] = {"file": rel, "ddl": m.group(1), "version": int(v.group(1)) if v else None}
    return schemas


def extract_legacy_ddl(repo):
    out = {}
    for rel, tables in LEGACY_TABLE_SOURCES.items():
        text = read(os.path.join(repo, rel))
        stmts = re.findall(r"CREATE (?:UNIQUE )?(?:TABLE|INDEX) IF NOT EXISTS .*?;", text, re.S)
        out[rel] = {"tables": tables, "ddl": "\n".join(" ".join(s.split()) if False else s for s in stmts)}
    return out


def extract_catalog(repo):
    text = read(os.path.join(repo, "src/storage/catalog.rs"))
    entries = []
    for block in re.findall(r"DatabaseSpec \{(.*?)\n    \},", text, re.S):
        fields = dict(re.findall(r'(\w+):\s*"((?:[^"\\]|\\.)*)"', block))
        fields["lifecycle"] = re.search(r"lifecycle: Lifecycle::(\w+)", block).group(1)
        fields["rebuildable"] = re.search(r"rebuildable: (\w+)", block).group(1) == "true"
        entries.append(fields)
    return entries


def create_database(path, ddl, version, wal):
    if os.path.exists(path):
        os.remove(path)
    conn = sqlite3.connect(path)
    conn.executescript(f"BEGIN IMMEDIATE;{ddl}PRAGMA user_version={version};COMMIT;")
    if wal:
        conn.execute("PRAGMA journal_mode=WAL").fetchone()
    conn.close()


def physical_report(path, label, version_expected=None):
    """Mesmo formato de `database_intelligence::inspect_database`, medido no banco."""
    conn = sqlite3.connect(f"file:{path}?immutable=1", uri=True)
    integrity = conn.execute("PRAGMA integrity_check").fetchone()[0]
    version = conn.execute("PRAGMA user_version").fetchone()[0]
    fk = conn.execute("PRAGMA foreign_key_check").fetchall()
    out = [
        RUNTIME_MARK_SQL,
        f"Banco: {label}",
        f"Gerado: unix:{int(time.time())}",
        "Inspeção: SOMENTE LEITURA",
        f"user_version: {version}",
        f"integrity_check: {integrity}",
        f"foreign_key_check: {'sem violações' if not fk else 'VIOLAÇÕES ENCONTRADAS'}",
        "",
    ]
    rows = conn.execute(
        "SELECT type, name, tbl_name, COALESCE(sql, '') FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' "
        "ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 WHEN 'view' THEN 2 ELSE 3 END, name"
    ).fetchall()
    for kind, name, table, sql in rows:
        out.append("")
        out.append(f"## {kind}: {name}")
        out.append(f"Objeto associado: {table}")
        if sql.strip():
            out.append("DDL:")
            out.append(sql)
        if kind == "table":
            q = '"' + name.replace('"', '""') + '"'
            out.append("Colunas (nome | tipo | NOT NULL | padrão | PK):")
            for _cid, col, typ, notnull, default, pk in conn.execute(f"PRAGMA table_info({q})"):
                out.append(
                    f"- {col} | {typ} | {'sim' if notnull else 'não'} | "
                    f"{default if default is not None else 'nenhum'} | {'sim' if pk else 'não'}"
                )
            for _id, _seq, target, frm, to, on_update, on_delete, match in conn.execute(
                f"PRAGMA foreign_key_list({q})"
            ):
                out.append(f"FK: {frm} -> {target}.{to} | ON UPDATE {on_update} | ON DELETE {on_delete} | MATCH {match}")
            for _seq, idx, unique, origin, _partial in conn.execute(f"PRAGMA index_list({q})"):
                out.append(f"ÍNDICE: {idx} | unique={'true' if unique else 'false'} | origem={origin}")
    conn.close()
    return "\n".join(out) + "\n", {"integrity": integrity, "version": version, "fk_violations": len(fk)}


def structure_facts(path):
    """Fatos de integridade medidos no banco: PK, UNIQUE, FK, CHECK, AUTOINCREMENT, colunas sem FK."""
    conn = sqlite3.connect(f"file:{path}?immutable=1", uri=True)
    facts = []
    tables = [r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")]
    for t in tables:
        q = '"' + t + '"'
        sql = conn.execute("SELECT sql FROM sqlite_master WHERE name=?", (t,)).fetchone()[0]
        cols = conn.execute(f"PRAGMA table_info({q})").fetchall()
        pk = [c[1] for c in sorted((c for c in cols if c[5]), key=lambda c: c[5])]
        fks = conn.execute(f"PRAGMA foreign_key_list({q})").fetchall()
        fk_cols = {f[3] for f in fks}
        grouped = {}
        for fk_id, _seq, target, frm, to, _on_update, on_delete, _match in fks:
            entry = grouped.setdefault(fk_id, {"from": [], "table": target, "to": [], "on_delete": on_delete})
            entry["from"].append(frm)
            entry["to"].append(to)
        uniques = []
        for _seq, idx, unique, origin, _p in conn.execute(f"PRAGMA index_list({q})"):
            if unique and origin == "u":
                cols_u = [r[2] for r in conn.execute(f"PRAGMA index_info('{idx}')")]
                uniques.append(cols_u)
        checks = re.findall(r"CHECK\s*\((?:[^()]|\([^()]*\))*\)", sql, re.I)
        facts.append(
            {
                "table": t,
                "pk": pk,
                "autoincrement": "AUTOINCREMENT" in sql.upper(),
                "uniques": uniques,
                "fks": [(e["from"], e["table"], e["to"], e["on_delete"]) for e in grouped.values()],
                "checks": [" ".join(c.split()) for c in checks],
                "columns": [(c[1], c[2], bool(c[3]), c[4]) for c in cols],
                "fk_cols": fk_cols,
            }
        )
    conn.close()
    return facts


# --------------------------------------------------------------------------------------
# Verificações automáticas (cada uma devolve (ok, evidência))
# --------------------------------------------------------------------------------------
class Evidence:
    def __init__(self, repo):
        self.repo = repo
        self.cache = {}

    def text(self, rel):
        if rel not in self.cache:
            self.cache[rel] = read(os.path.join(self.repo, rel))
        return self.cache[rel]

    def find(self, rel, pattern, flags=0):
        src = self.text(rel)
        m = re.search(pattern, src, flags)
        if not m:
            return None
        return f"{rel}:{line_of(src, m.start())}"


def connection_policy(ev, rel):
    """Política de conexão/inicialização detectada no arquivo: fato -> 'arquivo:linha' ou None."""
    src = ev.text(rel)
    body = src.split("#[cfg(test)]")[0]

    def loc(pattern):
        m = re.search(pattern, body)
        return f"{rel}:{line_of(src, m.start())}" if m else None

    return {
        "foreign_keys=ON": loc(r"foreign_keys\s*=\s*ON"),
        "busy_timeout=5s": loc(r"busy_timeout\(\s*(?:std::time::)?Duration::from_secs\(5\)"),
        "journal_mode=WAL": loc(r"journal_mode\s*=\s*WAL"),
        "recusa user_version diferente de 0/1": loc(r"version\s*!=\s*0"),
        "recusa banco não vazio sem versão": loc(r"objects\s*!=\s*0"),
        "cria schema em transação (BEGIN IMMEDIATE)": loc(r"BEGIN IMMEDIATE;\{SCHEMA"),
        "valida tabelas esperadas (validate_schema)": loc(r"fn validate_schema"),
    }


# --------------------------------------------------------------------------------------
# Análise do repositório inteiro
# --------------------------------------------------------------------------------------
class Analysis:
    def __init__(self, repo):
        self.repo = repo
        self.ev = Evidence(repo)
        self.consts = extract_consts(repo)
        self.schemas = extract_ddl(repo)
        self.legacy = extract_legacy_ddl(repo)
        self.catalog = extract_catalog(repo)
        self.tables = {}  # tabela -> arquivo .sqlite
        for db, info in self.schemas.items():
            for t in re.findall(r"CREATE TABLE (\w+)", info["ddl"]):
                self.tables[t] = db
        for _rel, info in self.legacy.items():
            for t in info["tables"]:
                self.tables[t] = "grifo.sqlite3"
        self.owner_of_file = dict(OWNERS)
        for rel in LEGACY_TABLE_SOURCES:
            self.owner_of_file[rel] = "grifo.sqlite3"
        self.fns = {}
        self.masked = {}
        for dirpath, _dirs, files in os.walk(os.path.join(repo, "src")):
            for name in sorted(files):
                if not name.endswith(".rs"):
                    continue
                rel = os.path.relpath(os.path.join(dirpath, name), repo).replace(os.sep, "/")
                src = self.ev.text(rel)
                fns, masked, _lits = parse_functions(rel, src)
                for fn in fns:
                    classify_tables(fn, list(self.tables))
                self.fns[rel] = fns
                self.masked[rel] = masked
        self.routes = self.parse_routes()

    def parse_routes(self):
        routes = defaultdict(list)
        problems = []
        for rel in self.fns:
            src = self.ev.text(rel)
            masked, _literals = mask_rust(src)
            for match in re.finditer(r"\.route\s*\(", masked):
                enclosing = self.enclosing(rel, match.start())
                if enclosing is not None and enclosing.is_test:
                    continue
                opening = match.end() - 1
                closing = match_delimiter(masked, opening, "(", ")")
                if closing <= opening:
                    problems.append(f"{rel}:{line_of(src, match.start())} (chamada .route sem fechamento)")
                    continue
                call = src[match.start():closing + 1]
                route_path = re.search(r'\.route\s*\(\s*"([^"]+)"', call)
                handlers = re.findall(
                    r"\b(get|post|put|delete|patch|options|head|trace|connect)\s*\(\s*(?:[\w]+::)*(\w+)\s*\)",
                    call,
                )
                if not route_path or not handlers:
                    problems.append(f"{rel}:{line_of(src, match.start())}")
                    continue
                for method, handler in handlers:
                    routes[handler].append(f"{method.upper()} {route_path.group(1)}")
        self.route_problems = problems
        return routes

    def enclosing(self, rel, pos):
        best = None
        for fn in self.fns[rel]:
            if fn.start <= pos <= fn.body_end and (best is None or fn.start > best.start):
                best = fn
        return best

    def callers(self, rel, name):
        module = os.path.splitext(os.path.basename(rel))[0]
        out = []
        pattern = re.compile(rf"\b{re.escape(module)}::{re.escape(name)}\b")
        for other, masked in self.masked.items():
            if other == rel:
                continue
            src = self.ev.text(other)
            for m in pattern.finditer(masked):
                fn = self.enclosing(other, m.start())
                if fn is None or fn.is_test:
                    continue
                out.append((other, fn.name, line_of(src, m.start()), self.routes.get(fn.name, [])))
        return out

    def functions_of(self, rel):
        return [f for f in self.fns[rel] if not f.is_test]

    def tests_of(self, rel):
        return [f for f in self.fns[rel] if f.is_test and re.search(r"#\[(?:tokio::)?test", self.ev.text(rel)[max(0, f.start - 90):f.start])]

    def cross_access(self):
        found = []
        for rel, fns in self.fns.items():
            for fn in fns:
                if fn.is_test or not fn.tables:
                    continue
                for t, ops in fn.tables.items():
                    if self.owner_of_file.get(rel) != self.tables[t]:
                        found.append((rel, fn, t, self.tables[t], sorted(ops)))
        return found


# --------------------------------------------------------------------------------------
# Fatos curados COM evidência: se a evidência não for encontrada, o fato NÃO é escrito.
# --------------------------------------------------------------------------------------
def curated_refs(an):
    ev = an.ev
    refs = defaultdict(list)

    def add(db, columns, target, how, evidence_items):
        results = []
        for rel, pat, flags in evidence_items:
            loc = ev.find(rel, pat, flags)
            results.append((loc, rel, pat))
        ok = all(r[0] for r in results)
        refs[db].append({"columns": columns, "target": target, "how": how, "ok": ok, "evidence": [r[0] for r in results if r[0]], "missing": [f"{r[1]} /{r[2]}/" for r in results if not r[0]]})

    add("git.sqlite3", "git_repositories.id (repo_id nas demais tabelas)", "SHA-256 do caminho da raiz do workspace (texto)", "calculado por git_history::repository_id; sem FK entre bancos", [("src/system/git_history.rs", r"pub fn repository_id", 0), ("src/system/git_history.rs", r"Sha256::digest\(root_path", 0)])
    add("git.sqlite3", "git_commit_files.path", "arquivo do workspace e tree_nodes.path (trees/*.sqlite)", "octopus_hat::git_impact resolve o caminho e procura nós correspondentes nas árvores; referência lógica", [("src/octopus_hat/git_impact.rs", r"fn canonical_file", 0), ("src/octopus_hat/git_impact.rs", r"crate::system::git_history::search_changed_files", 0)])
    add("symbols.sqlite3", "code_symbols.repo_id / code_calls.repo_id", "SHA-256 do caminho canônico do workspace (texto)", "calculado por symbols::repo_id; mesma derivação de git_history::repository_id, mas código duplicado em dois módulos", [("src/system/symbols.rs", r"fn repo_id\(root:\s*&Path\)", 0), ("src/system/symbols.rs", r"Sha256::digest\(root\.to_string_lossy", 0)])
    add("logical_indices.sqlite3", "logical_index_nodes.tree_name + tree_node_id; logical_index_files.source_tree + source_node_id", "trees/<tree_name>.sqlite -> tree_nodes.id", "sem FK possível (arquivos distintos); indices::sync_map só exige tree_node_id > 0 e NÃO consulta o banco da árvore", [("src/indices.rs", r"tree_node_id\s*<=\s*0", 0)])
    add("logical_indices.sqlite3", "logical_indices.project_key", "texto livre do chamador; ant_hat passa o caminho do workspace", "sem tabela de projetos de destino; consulta por texto", [("src/ant_hat.rs", r"crate::indices::search\(workspace", 0)])
    add("sentinel.sqlite3", "sentinel_missions.work_task_id; sentinel_artifacts.task_id", "work_tasks.id em work_tasks.sqlite3", "referência entre bancos; a Sentinela consulta e atualiza a tarefa pela API crate::ant_hat", [("src/sentinel.rs", r"crate::ant_hat::get\(", 0), ("src/sentinel.rs", r"crate::ant_hat::set_status_with_source", 0)])
    add("providers.sqlite3", "provider_connections.secret_ref", "chave no arquivo grifo-secrets.json (não é banco)", "provider_runtime/provider_catalog leem o arquivo de segredos e usam secret_ref como chave", [("src/intelligence/providers/runtime.rs", r"grifo-secrets\.json", 0), ("src/intelligence/providers/catalog.rs", r"HashMap<String,\s*String>", 0)])
    add("grifo.sqlite3", "orchestration_settings.primary_connection_id; alternative_connection_ids (JSON)", "provider_connections.id em providers.sqlite3", "referência entre bancos sem validação de existência (orchestration::save só remove duplicatas)", [("src/intelligence/orchestrator.rs", r"alternative_connection_ids TEXT", 0), ("src/intelligence/orchestrator.rs", r"unique\.contains", 0)])
    add("grifo.sqlite3", "provider_models.provider_id", "provider_connections.id em providers.sqlite3", "referência entre bancos; provider_catalog::connection consulta provider_connections pela conexão aberta em grifo.sqlite3", [("src/intelligence/providers/catalog.rs", r"provider_id INTEGER NOT NULL", 0)])
    return refs


def negative_checks(an):
    """Afirmações sobre o que o código faz ou NÃO faz, cada uma com evidência verificável."""
    ev = an.ev
    out = {"logical_indices.sqlite3": [], "trees/<nome>.sqlite": []}
    # indices.rs verifica a existência do próprio SQLite, mas não valida os caminhos
    # armazenados em logical_index_files.path e logical_index_nodes.path no disco.
    src = ev.text("src/indices.rs").split("#[cfg(test)]")[0]
    stored_path_fs_use = re.search(r"fs::|metadata\(|\.exists\(|is_dir\(|canonicalize\(|Path::new|PathBuf|std::path", src)
    out["logical_indices.sqlite3"].append((
        "indices.rs não valida a existência no disco dos caminhos armazenados em logical_index_files.path e logical_index_nodes.path; verifica apenas a existência do próprio arquivo SQLite",
        stored_path_fs_use is None,
        "src/indices.rs: knowledge_snapshot usa path.is_file() para o banco SQLite; não foi detectada validação de caminhos de arquivos armazenados nas tabelas",
    ))
    # tree.rs: parent_id
    tsrc = ev.text("src/system/tree.rs")
    body = tsrc.split("#[cfg(test)]")[0]
    fns = {f.name: f for f in an.fns["src/system/tree.rs"] if not f.is_test}
    save_sql = " ".join(fns["save"].__dict__.get("sql", [])) if "save" in fns else ""
    stores = re.search(r"params!\[n\.id, n\.name, path, kind, n\.emoji, n\.parent_id", body)
    arrow_check = re.search(r"!keep\.contains\(&a\.from_node_id\)\s*\|\|\s*!keep\.contains\(&a\.to_node_id\)", body)
    parent_check = re.search(r"keep\.contains\(&n\.parent", body)
    full_replace = re.search(r'DELETE FROM tree_nodes WHERE id=\?1', body) and re.search(r'DELETE FROM tree_arrows"', body)
    loads = [m for m in re.finditer(r'"SELECT[^"]*parent_id[^"]*"', body, re.S)]
    # subconsultas (SELECT COUNT(*) ... WHERE f.node_id=...) não filtram a árvore; olha só a consulta externa
    where_on_parent = [m for m in loads if "WHERE" in re.sub(r"\(SELECT(?:[^()]|\([^()]*\))*\)", "", m.group(0))]
    def L(m):
        return f"src/system/tree.rs:{line_of(tsrc, m.start())}"
    if stores and arrow_check and not parent_check:
        out["trees/<nome>.sqlite"].append((
            "tree::save grava tree_nodes.parent_id exatamente como recebido (sem checar se o pai existe ou se há ciclo); já as setas são descartadas quando origem ou destino não está no conjunto de nós enviado",
            True, f"parent_id gravado em {L(stores)}; validação só de setas em {L(arrow_check)}; nenhuma checagem de parent_id contra o conjunto de nós",
        ))
    else:
        out["trees/<nome>.sqlite"].append(("tree::save e parent_id: padrão esperado não encontrado; não afirmar", False, "src/system/tree.rs"))
    if full_replace:
        out["trees/<nome>.sqlite"].append((
            "tree::save é substituição completa: apaga os nós que não vieram no payload e apaga TODAS as setas antes de recriar só as do payload",
            True, f"{L(re.search(r'DELETE FROM tree_nodes WHERE id=\?1', body))}; {L(re.search(r'DELETE FROM tree_arrows\"', body))}",
        ))
    out["trees/<nome>.sqlite"].append((
        "a única leitura de parent_id é o carregamento completo da árvore (tree::load: SELECT sem WHERE na consulta externa); não há rotina de validação de hierarquia",
        bool(loads) and not where_on_parent, "; ".join(L(m) for m in loads) or "src/system/tree.rs",
    ))
    return out


# --------------------------------------------------------------------------------------
# Renderização
# --------------------------------------------------------------------------------------
LIFECYCLE = {"Active": "ATIVO", "PerWorkspace": "UM BANCO POR WORKSPACE", "Quarantine": "QUARENTENA LÓGICA (fora do runtime; não abrir)", "Planned": "PLANEJADO"}


def short_sig(sig, limit=150):
    sig = re.sub(r"\s+", " ", sig)
    return sig if len(sig) <= limit else sig[: limit - 1] + "…"


def catalog_for(an, db):
    for entry in an.catalog:
        if db.startswith("trees/") and entry.get("id") == "trees":
            return entry
        if db.startswith("lego/") and entry.get("id") == "lego":
            return entry
        if entry.get("file_name") == db:
            return entry
    return None


def render_regras(an, db, info, facts, report, refs, cross, negatives, divergences, stem_label):
    # facts: lista de (arquivo, {fato: evidência|None})
    ev = an.ev
    rel = info["file"] if info else None
    cat = catalog_for(an, db)
    out = [MARK_REGRAS, f"Banco: {stem_label}", "Método: derivado do código-fonte e de um banco SQLite criado a partir do DDL do código.", "Legenda das fontes: [CÓDIGO] [BANCO] [VERIFICADO] [DOCUMENTO] (ver docs/verdades/Database/ACHADOS-E-METODO.txt)", ""]
    out.append("1. IDENTIDADE E RESPONSABILIDADE")
    if cat:
        out += [
            f"- Arquivo: {stem_label}  [CÓDIGO storage/paths.rs]",
            f"- Id no catálogo: {cat.get('id')}  [CÓDIGO storage/catalog.rs]",
            f"- Estado no catálogo: {LIFECYCLE.get(cat['lifecycle'], cat['lifecycle'])}",
            f"- Responsabilidade: {cat.get('responsibility')}",
            f"- Dados proprietários: {cat.get('owns')}",
            f"- Escritor declarado: {cat.get('writer')}",
            f"- Leitores declarados: {cat.get('reader')}",
            f"- Reconstruível: {'SIM, somente dados derivados' if cat['rebuildable'] else 'NÃO, preservar como dado permanente'}",
        ]
    else:
        out.append("- NÃO há entrada no catálogo (storage/catalog.rs) para este arquivo.  [CÓDIGO]")
    if rel:
        out.append(f"- Módulo que define o schema: {rel}  [CÓDIGO]")
    out.append("")
    out.append("2. CRIAÇÃO, VERSÃO E VALIDAÇÃO")
    if info and info["version"] is not None:
        out.append(f"- SCHEMA_VERSION declarada: {info['version']} (PRAGMA user_version).  [CÓDIGO {rel}]")
    else:
        out.append("- NÃO há SCHEMA_VERSION: as tabelas são criadas com CREATE TABLE IF NOT EXISTS, sem user_version (fica 0).  [CÓDIGO]")
    for file_rel, file_facts in facts:
        if len(facts) > 1:
            out.append(f"  em {file_rel}:")
        for label, where in file_facts.items():
            out.append(f"- {label}: {'SIM (' + where + ')' if where else 'NÃO detectado'}.  [VERIFICADO por padrão no código]")
    out.append("")
    out.append("3. INTEGRIDADE MEDIDA NO BANCO CRIADO")
    if report:
        out.append(f"- PRAGMA integrity_check: {report['integrity']}; PRAGMA foreign_key_check: {report['fk_violations']} violação(ões); user_version: {report['version']}.  [BANCO]")
    for fact in facts_structure_cache[db]:
        pk = ", ".join(fact["pk"]) or "(sem PK)"
        out.append(f"- Tabela {fact['table']}: {len(fact['columns'])} coluna(s); PK({pk}){' AUTOINCREMENT' if fact['autoincrement'] else ''}.  [BANCO]")
        for cols in fact["uniques"]:
            out.append(f"    UNIQUE({', '.join(cols)})")
        for cols, target, to_cols, on_delete in fact["fks"]:
            out.append(f"    FK ({', '.join(cols)}) -> {target}({', '.join(to_cols)}) ON DELETE {on_delete}")
        for chk in fact["checks"]:
            out.append(f"    {chk}")
    out.append("")
    out.append("4. REFERÊNCIAS ENTRE BANCOS E COLUNAS SEM FK")
    out.append("   SQLite não cria FK entre arquivos distintos. Estas relações são referências lógicas; a validação, quando existe, é feita em Rust.")
    shown = False
    for ref in refs.get(db, []):
        shown = True
        if ref["ok"]:
            out.append(f"- {ref['columns']} -> {ref['target']}")
            out.append(f"    como funciona: {ref['how']}")
            out.append(f"    evidência: {'; '.join(ref['evidence'])}  [VERIFICADO]")
        else:
            out.append(f"- {ref['columns']}: NÃO VERIFICADO (evidência ausente: {'; '.join(ref['missing'])}). Não afirmar.")
    for fact in facts_structure_cache[db]:
        loose = [c[0] for c in fact["columns"] if (c[0].endswith("_id") or c[0] in ("path", "relative_path", "project_key", "tree_name", "task_id")) and c[0] not in fact["fk_cols"] and c[0] not in fact["pk"]]
        if loose:
            out.append(f"- {fact['table']}: colunas que parecem referências e NÃO têm FK declarada: {', '.join(loose)}.  [BANCO; semântica só vale onde há evidência acima]")
            shown = True
    for text, ok, evidence in negatives.get(db, []):
        out.append(f"- {text}: {'CONFIRMADO' if ok else 'NÃO CONFIRMADO'}.  [VERIFICADO: {evidence}]")
        shown = True
    if not shown:
        out.append("- Nenhuma referência entre bancos encontrada.")
    out.append("")
    out.append("5. ACESSO À TABELA FORA DO MÓDULO PROPRIETÁRIO  [VERIFICADO por análise estática de SQL]")
    mine = [(rel2, fn, t, ops) for (rel2, fn, t, owner_db, ops) in cross if owner_db == db]
    if mine:
        for rel2, fn, t, ops in mine:
            out.append(f"- {rel2}:{fn.line} {fn.name}() {'/'.join(ops)} {t}")
    else:
        out.append("- Nenhum acesso encontrado.")
    out.append("")
    out.append("6. DIVERGÊNCIAS ENTRE DOCUMENTAÇÃO E CÓDIGO QUE AFETAM ESTE BANCO")
    mine_d = [d for d in divergences if d["db"] == db]
    if mine_d:
        for d in mine_d:
            out.append(f"- {d['text']}")
            out.append(f"    evidência: {d['evidence']}")
    else:
        out.append("- Nenhuma encontrada.")
    out.append("")
    out.append("7. REGRAS GERAIS (declaradas em docs; NÃO são comportamento verificado)  [DOCUMENTO]")
    out.append("- docs/DATABASE-REGRAS-GERAIS.txt e docs/DATABASE-ARQUITETURA-NOVA.txt: um módulo proprietário por banco; nunca apagar banco existente; não migrar schema desconhecido; reindexar código nunca apaga dados manuais; backup consistente antes de operação destrutiva.")
    out.append("- Onde uma regra acima contradiz o código, vale o código e a divergência está na seção 6.")
    out.append("")
    out.append("8. LIMITES DESTA ANÁLISE")
    out.append("- Nada foi executado em Rust (sem cargo neste ambiente): o schema foi criado a partir do DDL extraído do código, não pelo binário.")
    out.append("- Políticas de conexão vêm de padrões no texto do arquivo, não de execução.")
    return "\n".join(out) + "\n"


def render_funcoes(an, db, rel_list, cross, stem_label):
    out = [MARK_FUNCOES, f"Banco: {stem_label}", "Método: análise estática do código Rust (SQL em literais de string -> tabela -> função). [CÓDIGO]", "", "LEITURA CORRETA", "- 'lê/grava/altera/apaga' vêm do texto SQL dentro da função. SQL montado dinamicamente com format!() pode não ser detectado.", "- 'Chamada por' mostra chamadores diretos em outros arquivos (um nível) e as rotas HTTP do handler. Chamadas por `use` com nome curto não são detectadas.", ""]
    infra_names = {"initialize", "open_connection", "connect", "validate_schema", "db", "db_path", "open", "file"}
    tables_of_db = {t for t, d in an.tables.items() if d == db}
    total = 0
    for rel in rel_list:
        fns = an.functions_of(rel)
        infra = [f for f in fns if f.name in infra_names or f.creates_schema]
        access = [f for f in fns if any(t in tables_of_db for t in f.tables)]
        api = [f for f in fns if f.vis.startswith("pub") and f not in infra and f not in access and not f.tables]
        out.append(f"MÓDULO {rel}")
        out.append("A. Infraestrutura (conexão, criação de schema, validação)")
        for f in infra:
            role = "cria o schema e grava user_version" if f.creates_schema else "abre/valida a conexão" if f.name in ("open_connection", "connect", "open", "db", "db_path", "file") else "valida o schema"
            out.append(f"- {rel}:{f.line} {f.vis} {f.name}() — {role}")
        if not infra:
            out.append("- (nenhuma)")
        out.append("B. Funções que acessam tabelas deste banco")
        for f in access:
            ops = "; ".join(f"{t}: {'/'.join(sorted(v))}" for t, v in f.tables.items() if t in tables_of_db)
            out.append(f"- {rel}:{f.line} {f.vis} {short_sig(f.signature)}")
            out.append(f"    tabelas: {ops}")
            if f.dynamic_sql:
                out.append("    atenção: monta SQL dinamicamente; operações podem estar incompletas aqui")
            own_routes = an.routes.get(f.name, [])
            if own_routes:
                out.append(f"    rota HTTP deste handler: {'; '.join(sorted(set(own_routes)))}")
            callers = an.callers(rel, f.name) if f.vis.startswith("pub") else []
            if callers:
                for crel, cname, cline, routes in callers:
                    suffix = f"  [{'; '.join(sorted(set(routes)))}]" if routes else ""
                    out.append(f"    chamada por: {crel}:{cline} {cname}(){suffix}")
            elif f.vis.startswith("pub"):
                out.append("    chamada por: (nenhum chamador direto em outro arquivo encontrado)")
            else:
                out.append("    privada: usada dentro do próprio módulo")
            total += 1
        if not access:
            out.append("- (nenhuma)")
        out.append("C. API pública sem SQL próprio (delega a outras funções)")
        if api:
            for f in api:
                callers = an.callers(rel, f.name)
                tail = ""
                if callers:
                    tail = " — chamada por " + ", ".join(f"{c[0]}:{c[1]}()" for c in callers[:4]) + ("…" if len(callers) > 4 else "")
                out.append(f"- {rel}:{f.line} {short_sig(f.signature, 110)}{tail}")
        else:
            out.append("- (nenhuma)")
        tests = an.tests_of(rel)
        out.append("D. Testes que existem no módulo (a EXECUÇÃO não foi verificada)")
        out += [f"- {rel}:{t.line} {t.name}" for t in tests] or ["- (nenhum)"]
        out.append("")
    mine = [(r, fn, t, ops) for (r, fn, t, owner_db, ops) in cross if owner_db == db]
    out.append("E. Acessos às tabelas deste banco feitos por OUTROS módulos")
    if mine:
        for r, fn, t, ops in mine:
            out.append(f"- {r}:{fn.line} {fn.name}() {'/'.join(ops)} {t}")
    else:
        out.append("- (nenhum)")
    out.append("")
    out.append(f"Resumo: {total} função(ões) com acesso a tabelas neste banco.")
    return "\n".join(out) + "\n"


facts_structure_cache = {}


def divergences_list(an, policies):
    ev = an.ev
    divs = []
    loc_pc = ev.find("src/intelligence/providers/catalog.rs", r'data_file\("grifo\.sqlite3"\)')
    loc_or = ev.find("src/intelligence/orchestrator.rs", r'data_file\("grifo\.sqlite3"\)')
    loc_cat = ev.find("src/storage/catalog.rs", r"Banco central legado desativado")
    if loc_pc and loc_or and loc_cat:
        divs.append({"db": "grifo.sqlite3", "text": "O catálogo declara grifo.sqlite3 como legado desativado ('não abrir'), mas o runtime ainda o abre e cria tabelas nele (orchestration_settings e provider_models), sem user_version.", "evidence": f"{loc_cat}; {loc_or}; {loc_pc}"})
    cs = ev.find("src/intelligence/providers/catalog.rs", r"FROM provider_connections WHERE id=\?1")
    if cs and loc_pc:
        text = "provider_catalog::connection() consulta provider_connections usando a conexão db(), que abre grifo.sqlite3. A tabela pertence a providers.sqlite3. Por leitura estática, numa instalação nova a consulta falha com 'no such table' (NÃO executado)."
        divs.append({"db": "providers.sqlite3", "text": text, "evidence": f"{cs}; {loc_pc}"})
        divs.append({"db": "grifo.sqlite3", "text": text, "evidence": f"{cs}; {loc_pc}"})
    ifs = [l for l in (ev.find("src/intelligence/orchestrator.rs", r"CREATE TABLE IF NOT EXISTS"), ev.find("src/intelligence/providers/catalog.rs", r"CREATE TABLE IF NOT EXISTS")) if l]
    if ifs:
        divs.append({"db": "grifo.sqlite3", "text": "docs/DATABASE-REGRAS-GERAIS.txt (regra 9) proíbe CREATE TABLE IF NOT EXISTS como substituto de validação de versão; estes módulos fazem exatamente isso.", "evidence": "; ".join(ifs)})
    for rel, facts in policies.items():
        missing = [k for k in ("foreign_keys=ON", "busy_timeout=5s") if not facts.get(k)]
        if missing:
            divs.append({"db": an.owner_of_file.get(rel, "*"), "text": f"docs/DATABASE-REGRAS-GERAIS.txt (regra 6) exige busy_timeout e foreign_keys=ON em toda conexão; não detectado em {rel}: {', '.join(missing)}.", "evidence": rel})
    return divs


def global_findings(an, policies):
    """Fatos gerais (não de um banco só) para o LEIA-ME."""
    ev = an.ev
    out = []
    wal = sorted(an.owner_of_file[r] for r, f in policies.items() if f.get("journal_mode=WAL") and r in OWNERS)
    nowal = sorted(an.owner_of_file[r] for r, f in policies.items() if not f.get("journal_mode=WAL") and r in OWNERS)
    out.append(f"WAL é configurado pelo código somente em: {', '.join(wal)}. Sem configuração de WAL em: {', '.join(nowal)}. (docs/DATABASE-REGRAS-GERAIS.txt trata WAL como política por banco.)")
    loc = ev.find("src/database_intelligence.rs", r'join\("docs/verdades/Database"\)')
    keep = ev.find("src/database_intelligence.rs", r"fn may_overwrite_generated")
    if loc and keep:
        out.append(f"O Database Intelligence grava em CARGO_MANIFEST_DIR/docs/verdades/Database a cada inicialização ({loc}). <banco>+sql.txt é sempre regenerado (contrato físico medido no banco); <banco>+regras.txt e <banco>+FUNCOES.txt só são reescritos se ainda tiverem o cabeçalho genérico ({keep}). Documentação curada não é sobrescrita.")
    elif loc:
        out.append(f"O Database Intelligence grava em CARGO_MANIFEST_DIR/docs/verdades/Database a cada inicialização ({loc}) e SOBRESCREVE <banco>+regras.txt e <banco>+FUNCOES.txt com texto genérico: documentação curada seria perdida.")
    docs_dir, specs_dir = os.path.join(an.repo, "docs"), os.path.join(an.repo, "Database", "specs")
    differing = []
    if os.path.isdir(specs_dir):
        import filecmp
        for name in sorted(os.listdir(specs_dir)):
            other = os.path.join(docs_dir, name)
            if os.path.exists(other) and not filecmp.cmp(other, os.path.join(specs_dir, name), shallow=False):
                a_lines = set(read(other).splitlines())
                b_lines = set(read(os.path.join(specs_dir, name)).splitlines())
                differing.append(f"{name} (docs/ tem {len(a_lines - b_lines)} linha(s) a mais; specs/ tem {len(b_lines - a_lines)})")
    if differing:
        out.append(f"Database/specs/ guarda cópias de docs/*.txt; estas cópias DIVERGEM do original em docs/: {', '.join(differing)}.")
    return out


def render_leiame(an, findings):
    n_fn = sum(len(v) for v in an.fns.values())
    n_test = sum(1 for v in an.fns.values() for f in v if f.is_test)
    lines = [
        MARK_LEIAME,
        "",
        "Complementa docs/verdades/README.txt e docs/verdades/Database/README.txt (que definem o critério de verdade).",
        "Este arquivo registra o MÉTODO usado nos TXT de cada banco e os ACHADOS gerais. Nada aqui é suposição:",
        "cada fato foi extraído do código-fonte, medido num banco SQLite criado a partir do DDL do código, ou conferido",
        "por regex com arquivo:linha de evidência. O que não pôde ser verificado está marcado como NÃO VERIFICADO.",
        "",
        "ESTRUTURA (a convenção de nomes é a do README.txt desta pasta)",
        "docs/verdades/Database/    verdades sobre os bancos de dados. Para cada banco:",
        "  <banco>+sql.txt          estrutura física real (DDL, colunas, FK, índices, integrity_check)",
        "  <banco>+regras.txt       finalidade, responsabilidade, integridade, referências entre bancos, divergências",
        "  <banco>+FUNCOES.txt      funções do código que acessam o banco: tabela, operação, chamadores e rotas HTTP",
        "  trees/_modelo-tree-v1+*  o mesmo para o schema das árvores (um .sqlite por workspace)",
        "  lego/_modelo-lego-v1+*  o mesmo para o schema das lojas LEGO (um .sqlite por arquivo)",
        "  grifo-legado-em-uso+*    tabelas que o código ainda cria em grifo.sqlite3 (fora do catálogo)",
        "",
        "LEGENDA DAS FONTES",
        "[CÓDIGO]      extraído do código-fonte Rust",
        "[BANCO]       medido num banco SQLite criado de verdade a partir do DDL extraído do código",
        "[VERIFICADO]  conferência automática (regex) com arquivo:linha de evidência",
        "[DOCUMENTO]   regra declarada em docs/, que NÃO é comportamento verificado",
        "",
        "COMO REGENERAR E CONFERIR",
        "python3 scripts/gerar-verdades-database.py --check     confere trio documental, DDL, catálogo e evidências sem escrever",
        "O --check exige +sql, +regras e +FUNCOES para cada banco conhecido; compara o DDL atual com +sql.",
        "O --check confirma presença e conteúdo não vazio de +regras/+FUNCOES, mas não prova sozinho a atualidade semântica desses textos.",
        "python3 scripts/gerar-verdades-database.py             regenera os TXT",
        "python3 scripts/gerar-verdades-database.py --create-dbs   também cria os bancos em Database/ (nunca sobrescreve)",
        "Arquivos +regras.txt/+FUNCOES.txt editados à mão (primeira linha diferente da do gerador) são PRESERVADOS.",
        "",
        "ESCOPO DA ANÁLISE",
        f"- {n_fn} funções analisadas ({n_test} de teste) em {len(an.fns)} arquivos Rust; {sum(len(v) for v in an.routes.values())} rotas HTTP mapeadas a handlers.",
        "- No momento da geração NADA foi executado em Rust (sem cargo neste ambiente). Os bancos foram criados em Python a partir do DDL do código.",
        "- A análise de funções é estática: SQL montado com format!() e chamadas por nome curto (via `use`) podem escapar.",
        "",
        "ACHADOS GERAIS (código x documentação)",
    ]
    lines += [f"- {f}" for f in findings] or ["- nenhum"]
    lines.append("")
    lines.append("ACHADOS POR BANCO: ver a seção 6 de cada <banco>+regras.txt.")
    return "\n".join(lines) + "\n"


def write_file(path, content, marker, force_marker_check=True, dry=False):
    """Só sobrescreve arquivo que o próprio gerador criou (primeira linha == marcador)."""
    if os.path.exists(path):
        first = read(path).split("\n", 1)[0]
        if force_marker_check and first != marker:
            return f"PRESERVADO (curado à mão): {path}"
    if not dry:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(content)
    return f"escrito: {path}"


def documentation_contract_problems(an, out_root):
    """Confere presença do trio e correspondência do DDL; não infere semântica editorial."""
    problems = []

    def normalized_sql(value):
        value = re.sub(r"\bIF\s+NOT\s+EXISTS\b", "", value, flags=re.I)
        return re.sub(r",\s+", ",", re.sub(r"\(\s+", "(", re.sub(r"\s+\)", ")", re.sub(r"\s+", " ", value)))).strip()

    targets = []
    for db in ORDER:
        if db.startswith("trees/"):
            targets.append((db, os.path.join(out_root, "trees"), "_modelo-tree-v1", an.schemas[db]["ddl"]))
        elif db.startswith("lego/"):
            targets.append((db, os.path.join(out_root, "lego"), "_modelo-lego-v1", an.schemas[db]["ddl"]))
        else:
            targets.append((db, out_root, db.split(".")[0], an.schemas[db]["ddl"]))
    legacy_ddl = "\n".join(info["ddl"] for info in an.legacy.values())
    targets.append(("grifo.sqlite3 (legado em uso)", out_root, "grifo-legado-em-uso", legacy_ddl))

    for label, folder, stem, ddl in targets:
        paths = {
            "SQL": os.path.join(folder, f"{stem}+sql.txt"),
            "regras": os.path.join(folder, f"{stem}+regras.txt"),
            "FUNCOES": os.path.join(folder, f"{stem}+FUNCOES.txt"),
        }
        for kind, doc_path in paths.items():
            if not os.path.isfile(doc_path):
                problems.append(f"trio documental incompleto ({label}): falta {doc_path}")
            elif not read(doc_path).strip():
                problems.append(f"documentação vazia ({label}): {doc_path}")

        sql_path = paths["SQL"]
        if os.path.isfile(sql_path):
            doc = normalized_sql(read(sql_path))
            statements = [normalized_sql(statement) for statement in ddl.split(";") if statement.strip()]
            missing = [statement for statement in statements if statement not in doc]
            if missing:
                problems.append(f"{sql_path} não contém {len(missing)} instrução(ões) do DDL atual de {label}")

    return problems


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    ap.add_argument("--out", default="docs/verdades/Database")
    ap.add_argument("--db-dir", default="Database")
    ap.add_argument("--create-dbs", action="store_true", help="cria os bancos ativos em --db-dir (nunca sobrescreve)")
    ap.add_argument("--check", action="store_true", help="somente verifica; não escreve arquivos")
    args = ap.parse_args()
    repo = os.path.abspath(args.repo)
    os.chdir(repo)
    an = Analysis(repo)
    problems = []
    notes = []

    # V4: rotas
    if an.route_problems:
        problems.append(f"rotas sem handler reconhecido: {an.route_problems}")
    # V7/V5: constantes x catálogo x DDL
    for db, info in an.schemas.items():
        if not db.startswith(("trees/", "lego/")) and db not in an.consts.values():
            problems.append(f"{db} não está em storage/paths.rs")
        cat = catalog_for(an, db)
        if not cat:
            problems.append(f"{db} sem entrada no catálogo")
            continue
        owned = set(re.findall(r"\b(\w+_\w+|chat_history|projects|tasks)\b", cat["owns"])) & set(an.tables)
        real = {t for t, d in an.tables.items() if d == db}
        if owned != real:
            problems.append(f"{db}: catálogo owns={sorted(owned)} difere das tabelas do DDL={sorted(real)}")

    # O catálogo é a lista de responsabilidades; nenhum banco ativo pode ficar fora do gerador.
    mapped_catalog_ids = set()
    for db in an.schemas:
        cat = catalog_for(an, db)
        if cat:
            mapped_catalog_ids.add(cat["id"])
        if db not in ORDER:
            problems.append(f"{db} tem schema em OWNERS, mas não está na ordem de geração/verificação")
    for db in ORDER:
        if db not in an.schemas:
            problems.append(f"{db} está em ORDER, mas não possui schema em OWNERS")
    for entry in an.catalog:
        if entry.get("lifecycle") in ("Active", "PerWorkspace") and entry.get("id") not in mapped_catalog_ids:
            problems.append(
                f"{entry.get('file_name')} está no catálogo como {entry.get('lifecycle')}, "
                "mas não está mapeado em OWNERS/ORDER para documentação"
            )
    # V6: --check exige o trio documental; a geração normal pode criar arquivos ausentes.
    out_root = os.path.join(repo, args.out)
    if args.check:
        problems.extend(documentation_contract_problems(an, out_root))

    policies = {rel: connection_policy(an.ev, rel) for rel in list(OWNERS) + list(LEGACY_TABLE_SOURCES)}
    wal_of = {OWNERS[r]: bool(policies[r]["journal_mode=WAL"]) for r in OWNERS}
    refs = curated_refs(an)
    for db, items in refs.items():
        for item in items:
            if not item["ok"]:
                problems.append(f"fato curado sem evidência: {db}: {item['columns']} -> {item['missing']}")
    neg = negative_checks(an)
    for db, items in neg.items():
        for text, ok, evidence in items:
            if not ok:
                problems.append(f"afirmação sem evidência ({db}): {text}")
    cross = an.cross_access()
    divs = divergences_list(an, policies)

    tmp = tempfile.mkdtemp(prefix="grifo-verdades-")
    reports = {}
    reports_text = {}
    for db, info in an.schemas.items():
        path = os.path.join(tmp, db.replace("/", "_"))
        create_database(path, info["ddl"], info["version"], wal_of[db])
        label = f"{args.db_dir}/{db}"
        text, rep = physical_report(path, label)
        if rep["integrity"] != "ok" or rep["fk_violations"] or rep["version"] != info["version"]:
            problems.append(f"{db}: banco criado do DDL falhou na verificação: {rep}")
        reports[db], reports_text[db] = rep, text
        facts_structure_cache[db] = structure_facts(path)
    # grifo legado
    legacy_path = os.path.join(tmp, "grifo_legado.sqlite3")
    legacy_ddl = "\n".join(info["ddl"] for info in an.legacy.values())
    if os.path.exists(legacy_path):
        os.remove(legacy_path)
    conn = sqlite3.connect(legacy_path)
    conn.executescript(legacy_ddl)
    conn.close()
    legacy_label = f"{args.db_dir}/grifo.sqlite3 (SOMENTE as tabelas que o código ainda cria; user_version=0)"
    legacy_text, legacy_rep = physical_report(legacy_path, legacy_label)
    reports["grifo.sqlite3"] = legacy_rep
    facts_structure_cache["grifo.sqlite3"] = structure_facts(legacy_path)

    print("=== VERIFICAÇÕES ===")
    for note in notes:
        print("OK  ", note)
    for db, rep in reports.items():
        print(f"OK   {db}: integrity={rep['integrity']} fk={rep['fk_violations']} user_version={rep['version']}")
    print(f"OK   funções analisadas: {sum(len(v) for v in an.fns.values())} (testes: {sum(1 for v in an.fns.values() for f in v if f.is_test)})")
    print(f"OK   rotas HTTP mapeadas a handlers: {sum(len(v) for v in an.routes.values())}")
    print(f"OK   acessos a tabela fora do módulo proprietário: {len(cross)}")
    for problem in problems:
        print("FALHA", problem)
    if problems:
        print("\nVerificação FALHOU; nada foi escrito.")
        sys.exit(1)
    if args.check:
        print("\n--check: nada escrito.")
        return

    out_root = os.path.join(repo, args.out)
    log = []
    for db in ORDER:
        info = an.schemas[db]
        rel = info["file"]
        if db.startswith("trees/"):
            stem, folder = "_modelo-tree-v1", os.path.join(out_root, "trees")
            label = f"{args.db_dir}/trees/<nome>.sqlite (MODELO do schema Tree v1; cada árvore real é documentada pelo runtime como trees/<nome>+sql.txt)"
        elif db.startswith("lego/"):
            stem, folder = "_modelo-lego-v1", os.path.join(out_root, "lego")
            label = f"{args.db_dir}/lego/<nome>.sqlite (MODELO do schema LEGO v1; uma loja por arquivo)"
        else:
            stem, folder, label = db.split(".")[0], out_root, f"{args.db_dir}/{db}"
        sql_text = reports_text[db].replace(f"Banco: {args.db_dir}/{db}", f"Banco: {label}", 1)
        log.append(write_file(os.path.join(folder, f"{stem}+sql.txt"), sql_text, RUNTIME_MARK_SQL, force_marker_check=False))
        regras = render_regras(an, db, info, [(rel, policies[rel])], reports[db], refs, cross, neg, divs, label)
        log.append(write_file(os.path.join(folder, f"{stem}+regras.txt"), regras, MARK_REGRAS))
        funcoes = render_funcoes(an, db, [rel], cross, label)
        log.append(write_file(os.path.join(folder, f"{stem}+FUNCOES.txt"), funcoes, MARK_FUNCOES))
    # grifo legado em uso
    stem = "grifo-legado-em-uso"
    log.append(write_file(os.path.join(out_root, f"{stem}+sql.txt"), legacy_text, RUNTIME_MARK_SQL, force_marker_check=False))
    pseudo_info = {"file": "src/intelligence/orchestrator.rs + src/intelligence/providers/catalog.rs", "version": None}
    regras = render_regras(an, "grifo.sqlite3", pseudo_info, [("src/intelligence/orchestrator.rs", policies["src/intelligence/orchestrator.rs"]), ("src/intelligence/providers/catalog.rs", policies["src/intelligence/providers/catalog.rs"])], legacy_rep, refs, cross, neg, divs, legacy_label)
    log.append(write_file(os.path.join(out_root, f"{stem}+regras.txt"), regras, MARK_REGRAS))
    funcoes = render_funcoes(an, "grifo.sqlite3", ["src/intelligence/orchestrator.rs", "src/intelligence/providers/catalog.rs"], cross, legacy_label)
    log.append(write_file(os.path.join(out_root, f"{stem}+FUNCOES.txt"), funcoes, MARK_FUNCOES))
    findings = global_findings(an, policies)
    log.append(write_file(os.path.join(out_root, "ACHADOS-E-METODO.txt"), render_leiame(an, findings), MARK_LEIAME))
    print("\n=== ARQUIVOS ===")
    print("\n".join(log))

    if args.create_dbs:
        print("\n=== BANCOS EM " + args.db_dir + "/ ===")
        os.makedirs(os.path.join(repo, args.db_dir, "trees"), exist_ok=True)
        os.makedirs(os.path.join(repo, args.db_dir, "bkp"), exist_ok=True)
        for db in ORDER:
            if db.startswith(("trees/", "lego/")):
                continue
            target = os.path.join(repo, args.db_dir, db)
            if os.path.exists(target):
                print(f"PRESERVADO (já existe, nada foi alterado): {args.db_dir}/{db}")
                continue
            info = an.schemas[db]
            create_database(target, info["ddl"], info["version"], wal_of[db])
            _t, rep = physical_report(target, "")
            ok = rep["integrity"] == "ok" and rep["fk_violations"] == 0 and rep["version"] == info["version"]
            side = [s for s in os.listdir(os.path.join(repo, args.db_dir)) if s.startswith(db) and s != db]
            print(f"{'CRIADO' if ok else 'FALHOU'}: {args.db_dir}/{db} (user_version={rep['version']}, integrity={rep['integrity']}, WAL={'sim' if wal_of[db] else 'não'}, sidecars={side or 'nenhum'})")


if __name__ == "__main__":
    main()
