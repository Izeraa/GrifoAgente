//! Grifo Sentinela: diário local de missões, eventos e propostas.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE sentinel_missions(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    goal TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'running',
    started_at TEXT NOT NULL DEFAULT(datetime('now')),
    finished_at TEXT,
    work_task_id INTEGER,
    executor_provider TEXT NOT NULL DEFAULT 'unknown',
    executor_model TEXT NOT NULL DEFAULT 'unknown'
);
CREATE TABLE sentinel_events(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mission_id INTEGER NOT NULL,
    tool_name TEXT NOT NULL,
    arguments_json TEXT NOT NULL,
    result_summary TEXT NOT NULL,
    result_chars INTEGER NOT NULL,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(mission_id) REFERENCES sentinel_missions(id) ON DELETE CASCADE
);
CREATE INDEX idx_sentinel_events_mission ON sentinel_events(mission_id,id);
CREATE TABLE sentinel_artifacts(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mission_id INTEGER NOT NULL,
    task_id INTEGER,
    event_id INTEGER NOT NULL,
    path TEXT NOT NULL,
    operation TEXT NOT NULL,
    before_sha256 TEXT,
    after_sha256 TEXT,
    size_bytes INTEGER,
    state TEXT NOT NULL,
    validation_status TEXT NOT NULL DEFAULT 'not_checked',
    validated_at TEXT,
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(mission_id) REFERENCES sentinel_missions(id) ON DELETE CASCADE,
    FOREIGN KEY(event_id) REFERENCES sentinel_events(id) ON DELETE CASCADE
);
CREATE INDEX idx_sentinel_artifacts_task ON sentinel_artifacts(task_id,id);
CREATE TABLE sentinel_settings(
    id INTEGER PRIMARY KEY CHECK(id=1),
    enabled INTEGER NOT NULL DEFAULT 0,
    base_url TEXT NOT NULL DEFAULT 'http://127.0.0.1:8081/v1',
    model TEXT NOT NULL DEFAULT 'Qwen2.5-0.5B-Instruct'
);
CREATE TABLE sentinel_proposals(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mission_id INTEGER NOT NULL,
    proposal_json TEXT NOT NULL,
    evidence_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(mission_id) REFERENCES sentinel_missions(id) ON DELETE CASCADE
);
";

fn db() -> rusqlite::Result<Connection> {
    let c = Connection::open(crate::storage::paths::data_file(
        crate::storage::paths::DB_SENTINEL,
    ))?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(c)
}

fn validate_schema(c: &Connection) -> rusqlite::Result<()> {
    for table in [
        "sentinel_missions",
        "sentinel_events",
        "sentinel_artifacts",
        "sentinel_settings",
        "sentinel_proposals",
    ] {
        let exists: i64 = c.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |r| r.get(0),
        )?;
        if exists != 1 {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    Ok(())
}

pub fn initialize() -> rusqlite::Result<()> {
    let c = db()?;
    let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == SCHEMA_VERSION {
        validate_schema(&c)?;
    } else {
        if version != 0 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let objects:i64=c.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
            [],|r|r.get(0)
        )?;
        if objects != 0 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        c.execute_batch(&format!(
            "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
        ))?;
        validate_schema(&c)?;
    }
    c.execute(
        "INSERT OR IGNORE INTO sentinel_settings(id,enabled,base_url,model) VALUES(1,0,'http://127.0.0.1:8081/v1','Qwen2.5-0.5B-Instruct')",
        []
    )?;

    // Recupera missões interrompidas sem acessar tabelas de tarefas neste banco.
    let mut q=c.prepare("SELECT work_task_id FROM sentinel_missions WHERE status='running' AND work_task_id IS NOT NULL")?;
    let rows = q.query_map([], |r| r.get::<_, i64>(0))?;
    let linked = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    drop(q);
    for task_id in linked {
        if let Ok(Some(task)) = crate::ant_hat::get(task_id) {
            if task.status == "running" {
                let _=crate::ant_hat::set_status_with_source(
                    task_id,"partial",
                    "O processo foi encerrado antes de finalizar a missão; revisar o estado e continuar.",
                    "sentinel"
                );
            }
        }
    }
    c.execute("UPDATE sentinel_missions SET status='interrupted',finished_at=datetime('now') WHERE status='running'",[])?;
    Ok(())
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
}
pub fn is_enabled() -> bool {
    load_settings().map(|s| s.enabled).unwrap_or(false)
}
pub fn load_settings() -> rusqlite::Result<Settings> {
    let c = db()?;
    c.query_row(
        "SELECT enabled,base_url,model FROM sentinel_settings WHERE id=1",
        [],
        |r| {
            Ok(Settings {
                enabled: r.get::<_, i64>(0)? != 0,
                base_url: r.get(1)?,
                model: r.get(2)?,
            })
        },
    )
}
pub fn save_settings(s: &Settings) -> Result<(), String> {
    let u = s.base_url.trim().trim_end_matches('/');
    let parsed = reqwest::Url::parse(u).map_err(|_| "URL local inválida.".to_string())?;
    let local = matches!(
        parsed.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("::1")
    );
    if !local
        || !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(
            "Use somente endpoint local localhost/loopback, sem credenciais ou query.".into(),
        );
    }
    if u.len() > 500 || s.model.trim().is_empty() || s.model.len() > 200 {
        return Err("Endereço ou modelo inválido.".into());
    }
    let c = db().map_err(|e| e.to_string())?;
    c.execute(
        "UPDATE sentinel_settings SET enabled=?1,base_url=?2,model=?3 WHERE id=1",
        params![s.enabled as i64, u, s.model.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
fn redact(v: &mut Value) {
    match v {
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                let k = k.to_ascii_lowercase();
                if [
                    "api_key",
                    "apikey",
                    "token",
                    "password",
                    "secret",
                    "authorization",
                    "credential",
                    "expected",
                    "replacement",
                    "content",
                    "private_key",
                ]
                .iter()
                .any(|p| k.contains(p))
                {
                    *x = json!("[OMITIDO]")
                } else {
                    redact(x)
                }
            }
        }
        Value::Array(a) => {
            for x in a {
                redact(x)
            }
        }
        _ => (),
    }
}
fn safe_goal(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let l = w.to_ascii_lowercase();
            if l.starts_with("sk-") || l.starts_with("ghp_") || l.starts_with("github_pat_") {
                "[SEGREDO OMITIDO]"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(2000)
        .collect()
}
pub fn start_mission(
    goal: &str,
    task_id: Option<i64>,
    executor_provider: &str,
    executor_model: &str,
) -> rusqlite::Result<i64> {
    let task = task_id.and_then(|id| crate::ant_hat::get(id).ok().flatten());
    let linked_task_id = if let Some(task) = task.as_ref() {
        if task.status == "running" {
            Some(task.id)
        } else if crate::ant_hat::status_transition_allowed(&task.status, "running")
            && crate::ant_hat::set_status_with_source(
                task.id,
                "running",
                "Sentinela iniciou a execução desta tarefa.",
                "sentinel",
            )
            .is_ok()
        {
            Some(task.id)
        } else {
            None
        }
    } else {
        None
    };
    let stored_goal = task.as_ref().map(|t| t.goal.as_str()).unwrap_or(goal);
    let c = db()?;
    c.execute("INSERT INTO sentinel_missions(goal,work_task_id,executor_provider,executor_model) VALUES(?1,?2,?3,?4)",params![safe_goal(stored_goal),linked_task_id,safe_goal(executor_provider),safe_goal(executor_model)])?;
    Ok(c.last_insert_rowid())
}
pub fn record_tool_event(
    id: i64,
    name: &str,
    mut args: Value,
    result: &str,
    failed: bool,
    artifacts: Vec<Value>,
) -> rusqlite::Result<()> {
    redact(&mut args);
    let a = args.to_string();
    let summary = if failed {
        "A ferramenta retornou erro; detalhes ficaram no fluxo."
    } else {
        "A ferramenta concluiu; conteúdo bruto não foi duplicado."
    };
    let mut c = db()?;
    let tx = c.transaction()?;
    tx.execute("INSERT INTO sentinel_events(mission_id,tool_name,arguments_json,result_summary,result_chars,status) VALUES(?1,?2,?3,?4,?5,?6)",params![id,name,a,summary,result.chars().count() as i64,if failed{"error"}else{"completed"}])?;
    let event_id = tx.last_insert_rowid();
    let task_id: Option<i64> = tx
        .query_row(
            "SELECT work_task_id FROM sentinel_missions WHERE id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    for item in artifacts {
        let path = item["path"].as_str().unwrap_or("");
        if path.is_empty() || path.len() > 2000 {
            continue;
        }
        tx.execute(
   "INSERT INTO sentinel_artifacts(mission_id,task_id,event_id,path,operation,before_sha256,after_sha256,size_bytes,state) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
   params![id,task_id,event_id,path,name,item["before_sha256"].as_str(),item["after_sha256"].as_str(),item["size_bytes"].as_i64(),item["state"].as_str().unwrap_or("changed")]
  )?;
    }
    tx.commit()
}
pub fn finish_mission(id: i64, status: &str) -> rusqlite::Result<()> {
    let mission_status = match status {
        "failed" => "failed",
        "interrupted" => "interrupted",
        "partial" => "partial",
        _ => "completed",
    };
    let task_status = if mission_status == "failed" {
        "failed"
    } else {
        "partial"
    };
    let note = match mission_status {
        "failed" => "A missão do Sentinela terminou com falha.",
        "interrupted" => "A missão foi interrompida; o trabalho permanece parcial.",
        "partial" => "A missão terminou com erro em uma ou mais ferramentas; revisar evidências.",
        _ => "A sessão terminou. A conclusão da tarefa ainda precisa de revisão das evidências.",
    };
    let mut c = db()?;
    let tx = c.transaction()?;
    let task_id: Option<i64> = tx
        .query_row(
            "SELECT work_task_id FROM sentinel_missions WHERE id=?1 AND status='running'",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let changed=tx.execute("UPDATE sentinel_missions SET status=?2,finished_at=datetime('now') WHERE id=?1 AND status='running'",params![id,mission_status])?;
    tx.commit()?;
    if changed > 0 {
        if let Some(task_id) = task_id {
            if let Ok(Some(task)) = crate::ant_hat::get(task_id) {
                if crate::ant_hat::status_transition_allowed(&task.status, task_status) {
                    crate::ant_hat::set_status_with_source(task_id, task_status, note, "sentinel")
                        .map_err(|error| {
                            rusqlite::Error::ToSqlConversionFailure(Box::new(
                                std::io::Error::other(error),
                            ))
                        })?;
                }
            }
        }
    }
    Ok(())
}
pub fn list_missions() -> rusqlite::Result<Value> {
    let c = db()?;
    let mut s=c.prepare("SELECT id,goal,status,started_at,finished_at,(SELECT COUNT(*) FROM sentinel_events e WHERE e.mission_id=m.id),work_task_id,executor_provider,executor_model FROM sentinel_missions m ORDER BY id DESC LIMIT 50")?;
    let rows = s.query_map([], |r| {
        Ok(json!({
         "id":r.get::<_,i64>(0)?,"goal":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,
         "started_at":r.get::<_,String>(3)?,"finished_at":r.get::<_,Option<String>>(4)?,
         "event_count":r.get::<_,i64>(5)?,"work_task_id":r.get::<_,Option<i64>>(6)?,
         "executor_provider":r.get::<_,String>(7)?,"executor_model":r.get::<_,String>(8)?
        }))
    })?;
    let mut values = Vec::new();
    for row in rows {
        values.push(row?);
    }
    Ok(json!({"success":true,"missions":values}))
}
pub fn list_events(id: i64) -> rusqlite::Result<Value> {
    let c = db()?;
    let mut s=c.prepare("SELECT id,tool_name,arguments_json,result_summary,result_chars,status,created_at FROM sentinel_events WHERE mission_id=?1 ORDER BY id")?;
    let rows=s.query_map([id],|r|{let a:String=r.get(2)?;Ok(json!({"id":r.get::<_,i64>(0)?,"tool":r.get::<_,String>(1)?,"arguments":serde_json::from_str::<Value>(&a).unwrap_or(Value::Null),"result":r.get::<_,String>(3)?,"result_chars":r.get::<_,i64>(4)?,"status":r.get::<_,String>(5)?,"created_at":r.get::<_,String>(6)?}))})?;
    let mut v = Vec::new();
    for r in rows {
        v.push(r?)
    }
    Ok(json!({"success":true,"mission_id":id,"events":v}))
}
pub fn task_continuity(task_id: i64) -> rusqlite::Result<Value> {
    let c = db()?;
    let mut a=c.prepare("SELECT a.id,a.mission_id,a.event_id,a.path,a.operation,a.before_sha256,a.after_sha256,a.size_bytes,a.state,a.validation_status,a.validated_at,a.created_at FROM sentinel_artifacts a WHERE a.task_id=?1 ORDER BY a.id DESC LIMIT 100")?;
    let artifacts=a.query_map([task_id],|r|Ok(json!({
  "id":r.get::<_,i64>(0)?,"mission_id":r.get::<_,i64>(1)?,"event_id":r.get::<_,i64>(2)?,
  "path":r.get::<_,String>(3)?,"operation":r.get::<_,String>(4)?,
  "before_sha256":r.get::<_,Option<String>>(5)?,"after_sha256":r.get::<_,Option<String>>(6)?,
  "size_bytes":r.get::<_,Option<i64>>(7)?,"state":r.get::<_,String>(8)?,
  "validation_status":r.get::<_,String>(9)?,"validated_at":r.get::<_,Option<String>>(10)?,
  "created_at":r.get::<_,String>(11)?
 })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut m=c.prepare("SELECT id,goal,status,started_at,finished_at,(SELECT COUNT(*) FROM sentinel_events e WHERE e.mission_id=m.id),executor_provider,executor_model FROM sentinel_missions m WHERE work_task_id=?1 ORDER BY id DESC LIMIT 20")?;
    let missions = m
        .query_map([task_id], |r| {
            Ok(json!({
             "id":r.get::<_,i64>(0)?,"goal":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,
             "started_at":r.get::<_,String>(3)?,"finished_at":r.get::<_,Option<String>>(4)?,
             "event_count":r.get::<_,i64>(5)?,"executor_provider":r.get::<_,String>(6)?,
             "executor_model":r.get::<_,String>(7)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut e=c.prepare("SELECT e.id,e.mission_id,e.tool_name,e.result_summary,e.result_chars,e.status,e.created_at FROM sentinel_events e JOIN sentinel_missions m ON m.id=e.mission_id WHERE m.work_task_id=?1 ORDER BY e.id DESC LIMIT 100")?;
    let events = e
        .query_map([task_id], |r| {
            Ok(json!({
             "id":r.get::<_,i64>(0)?,"mission_id":r.get::<_,i64>(1)?,"tool":r.get::<_,String>(2)?,
             "summary":r.get::<_,String>(3)?,"result_chars":r.get::<_,i64>(4)?,
             "status":r.get::<_,String>(5)?,"created_at":r.get::<_,String>(6)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"artifacts":artifacts,"missions":missions,"events":events}))
}

fn hash_workspace_file(root: &Path, relative: &str) -> Option<(String, i64)> {
    let root = root.canonicalize().ok()?;
    let candidate = root.join(relative);
    let path = candidate.canonicalize().ok()?;
    if !path.starts_with(&root) || !path.is_file() {
        return None;
    }
    let metadata = std::fs::metadata(&path).ok()?;
    if metadata.len() > 2_000_000 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let hash = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Some((hash, metadata.len() as i64))
}

pub fn revalidate_task_artifacts(task_id: i64, workspace: &str) -> rusqlite::Result<Value> {
    let root = PathBuf::from(workspace);
    let c = db()?;
    let mut q=c.prepare("SELECT a.id,a.path,a.after_sha256 FROM sentinel_artifacts a JOIN (SELECT path,MAX(id) AS latest_id FROM sentinel_artifacts WHERE task_id=?1 GROUP BY path) latest ON latest.latest_id=a.id WHERE a.task_id=?1 ORDER BY a.id DESC LIMIT 100")?;
    let rows = q.query_map([task_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    let records = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    drop(q);
    let mut checked = Vec::new();
    for (id, path, expected) in records {
        let current = hash_workspace_file(&root, &path);
        let (status, actual, size) = match current {
            Some((hash, size)) => {
                let status = if expected.as_deref() == Some(hash.as_str()) {
                    "unchanged"
                } else {
                    "changed"
                };
                (status, Some(hash), Some(size))
            }
            None => {
                let safe_parent = root
                    .canonicalize()
                    .ok()
                    .and_then(|r| {
                        Path::new(&path).parent().map(|p| {
                            r.join(p)
                                .canonicalize()
                                .ok()
                                .map(|c| c.starts_with(&r))
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false);
                if safe_parent && expected.is_none() {
                    ("unchanged", None, None)
                } else if safe_parent {
                    ("missing", None, None)
                } else {
                    ("unavailable", None, None)
                }
            }
        };
        c.execute("UPDATE sentinel_artifacts SET validation_status=?1,validated_at=datetime('now') WHERE id=?2",params![status,id])?;
        checked.push(json!({"artifact_id":id,"path":path,"expected_sha256":expected,"current_sha256":actual,"size_bytes":size,"status":status}));
    }
    let changed = checked
        .iter()
        .filter(|v| {
            v["status"] == "changed" || v["status"] == "missing" || v["status"] == "unavailable"
        })
        .count();
    Ok(
        json!({"task_id":task_id,"checked":checked.len(),"changed_or_missing":changed,"artifacts":checked}),
    )
}

pub async fn analyze_mission(id: i64) -> Result<Value, String> {
    let s = load_settings().map_err(|e| e.to_string())?;
    if !s.enabled {
        return Err("Sentinela desativado.".into());
    }
    let c = db().map_err(|e| e.to_string())?;
    let goal: String = c
        .query_row(
            "SELECT goal FROM sentinel_missions WHERE id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|_| "Missão não encontrada.".to_string())?;
    let ev = list_events(id).map_err(|e| e.to_string())?;
    let rows = ev["events"].as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        return Err("Missão sem eventos.".into());
    }
    let prompt = json!({"mission":goal,"events":rows,"instruction":"Interprete apenas eventos observados. Não invente fatos. Separe observações, inferências, dúvidas e conflitos. Retorne JSON com proposals: [{kind: observed|inference|unknown|conflict, statement, source_event_ids, confidence, why_useful}] e open_questions."});
    let url = format!("{}/chat/completions", s.base_url.trim_end_matches('/'));
    let resp=reqwest::Client::new().post(url).timeout(std::time::Duration::from_secs(120)).json(&json!({"model":s.model,"messages":[{"role":"system","content":"Você é o Grifo Sentinela. Responda somente JSON válido. Nunca transforme hipótese em fato. Cite IDs de eventos existentes."},{"role":"user","content":prompt.to_string()}],"temperature":0.1,"max_tokens":900,"stream":false})).send().await.map_err(|e|e.to_string())?;
    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Servidor local HTTP {}", status));
    }
    let text = body["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("Modelo sem conteúdo.")?;
    let mut out: Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("JSON inválido: {}", e))?;
    let ps = out["proposals"]
        .as_array_mut()
        .ok_or("Resposta sem proposals.")?;
    let ids: std::collections::HashSet<i64> =
        rows.iter().filter_map(|v| v["id"].as_i64()).collect();
    let mut valid = Vec::new();
    for p in ps.iter() {
        let refs = p["source_event_ids"]
            .as_array()
            .ok_or("Proposta sem evidência.")?;
        if refs.is_empty()
            || refs
                .iter()
                .any(|v| v.as_i64().map_or(true, |n| !ids.contains(&n)))
        {
            return Err("Proposta com referência de evento inválida.".into());
        }
        if !["observed", "inference", "unknown", "conflict"]
            .contains(&p["kind"].as_str().unwrap_or(""))
        {
            return Err("Tipo de proposta inválido.".into());
        }
        let conf = p["confidence"].as_f64().unwrap_or(0.0);
        if !(0.0..=1.0).contains(&conf) {
            return Err("Confiança fora do intervalo.".into());
        }
        valid.push(p.clone())
    }
    let mut c = db().map_err(|e| e.to_string())?;
    let tx = c.transaction().map_err(|e| e.to_string())?;
    for p in &valid {
        tx.execute("INSERT INTO sentinel_proposals(mission_id,proposal_json,evidence_json,status) VALUES(?1,?2,?3,'pending')",params![id,p.to_string(),p["source_event_ids"].to_string()]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    out["accepted_count"] = json!(valid.len());
    out["status"] = json!("pending_review");
    Ok(out)
}
pub fn list_proposals() -> rusqlite::Result<Value> {
    let c = db()?;
    let mut s=c.prepare("SELECT id,mission_id,proposal_json,evidence_json,status,created_at FROM sentinel_proposals ORDER BY id DESC LIMIT 100")?;
    let rows=s.query_map([],|r|{let p:String=r.get(2)?;let e:String=r.get(3)?;Ok(json!({"id":r.get::<_,i64>(0)?,"mission_id":r.get::<_,i64>(1)?,"proposal":serde_json::from_str::<Value>(&p).unwrap_or(Value::Null),"evidence":serde_json::from_str::<Value>(&e).unwrap_or(Value::Null),"status":r.get::<_,String>(4)?,"created_at":r.get::<_,String>(5)?}))})?;
    let mut v = Vec::new();
    for r in rows {
        v.push(r?)
    }
    Ok(json!({"success":true,"proposals":v}))
}
#[cfg(test)]
mod tests {
    use super::redact;
    use serde_json::json;
    #[test]
    fn redact_secrets_and_patch_content() {
        let mut v = json!({"path":"src/lib.rs","api_key":"secret","expected":"code","nested":{"password":"x"}});
        redact(&mut v);
        assert_eq!(v["api_key"], "[OMITIDO]");
        assert_eq!(v["expected"], "[OMITIDO]");
        assert_eq!(v["nested"]["password"], "[OMITIDO]");
        assert_eq!(v["path"], "src/lib.rs");
    }
}

#[cfg(test)]
mod database_tests {
    use super::*;

    #[test]
    fn creates_versioned_sentinel_database_and_default_settings() {
        let _dir = crate::storage::paths::TestDataDir::new("sentinel-schema");
        crate::ant_hat::initialize().unwrap();
        initialize().unwrap();
        let conn = db().unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
        let settings = load_settings().unwrap();
        assert!(!settings.enabled);
        assert_eq!(settings.base_url, "http://127.0.0.1:8081/v1");
    }

    #[test]
    fn refuses_unknown_nonempty_sentinel_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("sentinel-unknown");
        let conn = db().unwrap();
        conn.execute_batch("CREATE TABLE preserve_me(value TEXT NOT NULL); INSERT INTO preserve_me VALUES('keep');").unwrap();
        drop(conn);
        assert!(initialize().is_err());
        let conn = db().unwrap();
        let value: String = conn
            .query_row("SELECT value FROM preserve_me", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "keep");
    }
}
