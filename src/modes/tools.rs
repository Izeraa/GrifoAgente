//! Ferramentas de IA dos modos DIF e LEGO. Só existem no chat do respectivo modo.

use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use yoagent::types::{ToolError, ToolResult};
use yoagent::{AgentTool, Content, ToolContext};

use super::{dif, lego, ChatMode};

fn text_result(value: Value) -> ToolResult {
    ToolResult {
        content: vec![Content::Text {
            text: serde_json::to_string(&value).unwrap_or_default(),
        }],
        details: value,
    }
}

fn str_arg<'a>(params: &'a Value, key: &str) -> Result<&'a str, ToolError> {
    params[key]
        .as_str()
        .ok_or_else(|| ToolError::InvalidArgs(format!("Parâmetro '{key}' obrigatório.")))
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, ToolError> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| ToolError::Failed(e.to_string()))?
        .map_err(ToolError::Failed)
}

/// Ferramentas adicionais de cada modo. `write` indica se a escrita está liberada.
pub fn extra_tools(mode: ChatMode, folder: &str, write: bool) -> Vec<Box<dyn AgentTool>> {
    let root = PathBuf::from(folder);
    match mode {
        ChatMode::Dif => vec![
            Box::new(DifMapTool { root: root.clone() }),
            Box::new(DifApplyTool { root, write }),
        ],
        ChatMode::Lego => {
            let mut tools: Vec<Box<dyn AgentTool>> =
                vec![Box::new(LegoMapTool), Box::new(LegoGetTool)];
            if write {
                tools.push(Box::new(LegoEditTool { root }));
            }
            tools
        }
        _ => Vec::new(),
    }
}

struct DifMapTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for DifMapTool {
    fn name(&self) -> &str {
        "dif_map"
    }
    fn label(&self) -> &str {
        "Mapa DIF do arquivo"
    }
    fn description(&self) -> &str {
        "Mostra o arquivo como unidades numeradas (número, hash, rótulo, linhas) e o file_hash. Use antes de dif_apply."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string","description":"Arquivo dentro da pasta autorizada."}},"required":["path"]})
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let path = str_arg(&params, "path")?.to_string();
        let root = self.root.clone();
        Ok(text_result(
            blocking(move || dif::map_file(&root, &path)).await?,
        ))
    }
}

struct DifApplyTool {
    root: PathBuf,
    write: bool,
}

#[async_trait]
impl AgentTool for DifApplyTool {
    fn name(&self) -> &str {
        "dif_apply"
    }
    fn label(&self) -> &str {
        "Aplicar patch DIF"
    }
    fn description(&self) -> &str {
        "Aplica um patch estruturado: lista de operações (insert_after, insert_before, replace, delete, insert_start, insert_end) apontando unidades do mapa por {n, hash}. Tudo-ou-nada; recusa se o arquivo ou qualquer unidade referenciada mudou. Use dry_run=true para simular."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type":"object",
            "properties":{
                "path":{"type":"string"},
                "file_hash":{"type":"string","description":"file_hash devolvido por dif_map."},
                "dry_run":{"type":"boolean","description":"Só simula; não grava."},
                "ops":{"type":"array","description":"Operações na numeração do mapa.","items":{
                    "type":"object",
                    "properties":{
                        "op":{"type":"string","enum":["insert_after","insert_before","replace","delete","insert_start","insert_end"]},
                        "at":{"type":"object","properties":{"n":{"type":"integer"},"hash":{"type":"string"}},"required":["n","hash"]},
                        "content":{"type":"string"}
                    },
                    "required":["op"]
                }}
            },
            "required":["path","file_hash","ops"]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let path = str_arg(&params, "path")?.to_string();
        let patch: dif::Patch = serde_json::from_value(json!({
            "file_hash": params["file_hash"],
            "ops": params["ops"],
        }))
        .map_err(|e| ToolError::InvalidArgs(format!("Patch inválido: {e}")))?;
        let dry_run = params["dry_run"].as_bool().unwrap_or(false);
        let (root, write) = (self.root.clone(), self.write);
        Ok(text_result(
            blocking(move || dif::apply_file(&root, &path, &patch, dry_run, write)).await?,
        ))
    }
}

struct LegoMapTool;

#[async_trait]
impl AgentTool for LegoMapTool {
    fn name(&self) -> &str {
        "lego_map"
    }
    fn label(&self) -> &str {
        "Mapa LEGO"
    }
    fn description(&self) -> &str {
        "Mapa resumido dos blocos de uma loja LEGO (ID, posição, rótulo, linhas, hash), sem o conteúdo. Sem 'name', lista as lojas existentes."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{"name":{"type":"string","description":"Nome da loja LEGO."}}})
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        match params["name"].as_str() {
            None => Ok(text_result(json!({ "stores": lego::list_stores() }))),
            Some(name) => {
                let name = name.to_string();
                Ok(text_result(
                    blocking(move || lego::Store::open_named(&name, false)?.map()).await?,
                ))
            }
        }
    }
}

struct LegoGetTool;

#[async_trait]
impl AgentTool for LegoGetTool {
    fn name(&self) -> &str {
        "lego_get"
    }
    fn label(&self) -> &str {
        "Ler bloco LEGO"
    }
    fn description(&self) -> &str {
        "Devolve o texto completo de um bloco pelo ID. Peça só os blocos de que realmente precisa."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{"name":{"type":"string"},"id":{"type":"integer"}},"required":["name","id"]})
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let name = str_arg(&params, "name")?.to_string();
        let id = params["id"]
            .as_i64()
            .ok_or_else(|| ToolError::InvalidArgs("Parâmetro 'id' obrigatório.".into()))?;
        let value = blocking(move || {
            let block = lego::Store::open_named(&name, false)?.get(id)?;
            Ok(json!({
                "id": block.id,
                "position": block.position,
                "hash": super::units::short_hash(&block.content),
                "content": block.content,
            }))
        })
        .await?;
        Ok(text_result(value))
    }
}

struct LegoEditTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for LegoEditTool {
    fn name(&self) -> &str {
        "lego_edit"
    }
    fn label(&self) -> &str {
        "Editar blocos LEGO"
    }
    fn description(&self) -> &str {
        "Altera uma loja LEGO. action: import (path, replace?), insert (content + after|before ID ou at start|end), update (id, content, hash opcional), move (id + after|before ID ou at start|end), delete (id, hash opcional), export (path). Blocos são referenciados pelo ID permanente. Envie o hash do mapa em update/delete para detectar alterações concorrentes; sem hash, a operação não tem essa proteção otimista."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type":"object",
            "properties":{
                "action":{"type":"string","enum":["import","insert","update","move","delete","export"]},
                "name":{"type":"string","description":"Nome da loja LEGO."},
                "path":{"type":"string","description":"Arquivo da pasta autorizada (import/export)."},
                "replace":{"type":"boolean"},
                "id":{"type":"integer"},
                "hash":{"type":"string"},
                "content":{"type":"string"},
                "after":{"type":"integer"},
                "before":{"type":"integer"},
                "at":{"type":"string","enum":["start","end"]},
                "ensure_newline":{"type":"boolean"}
            },
            "required":["action","name"]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let name = str_arg(&params, "name")?.to_string();
        let root = self.root.clone();
        Ok(text_result(
            blocking(move || lego::run_action(&root, &name, &params, true)).await?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(mode: ChatMode, write: bool) -> Vec<String> {
        extra_tools(mode, "/tmp", write)
            .iter()
            .map(|t| t.name().to_string())
            .collect()
    }

    #[test]
    fn each_mode_exposes_only_its_own_tools() {
        assert!(names(ChatMode::Guided, true).is_empty());
        assert!(names(ChatMode::Free, true).is_empty());
        assert_eq!(names(ChatMode::Dif, false), ["dif_map", "dif_apply"]);
        assert_eq!(names(ChatMode::Lego, false), ["lego_map", "lego_get"]);
        assert_eq!(
            names(ChatMode::Lego, true),
            ["lego_map", "lego_get", "lego_edit"]
        );
    }

    #[test]
    fn schemas_are_objects_with_required_fields() {
        for mode in [ChatMode::Dif, ChatMode::Lego] {
            for tool in extra_tools(mode, "/tmp", true) {
                let schema = tool.parameters_schema();
                assert_eq!(schema["type"], "object", "{}", tool.name());
                assert!(!tool.description().is_empty());
            }
        }
    }
}
