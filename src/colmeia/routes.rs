//! Rotas HTTP do Modo Colmeia (`/api/colmeia/...`). Camada fina: valida o formato do JSON e
//! delega ao [`Store`]; todas as regras vivem em `store.rs`. Respostas seguem o padrão dos demais
//! módulos: `{"success": true, ...}` ou `{"success": false, "error": "..."}`.
//!
//! A Colmeia solicita execuções ao executor compartilhado do Orquestrador; não mantém um motor
//! próprio de inferência. Estas rotas persistem a estrutura e as mensagens de cada célula.

use axum::{
    extract::{Extension, Path, Query},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

use super::store::{
    AtualizaCelula, AtualizaConexao, AtualizaLayout, AvaliacaoRevisao, NovaCelula, NovaConexao,
    NovaIa, NovaMensagem, NovoCompartilhamento, PedidoRevisao, RespostaRevisao, Store,
};
use crate::intelligence::config::SharedConfig;

/// Caminho alternativo do banco (testes). Em produção não há esta extensão e vale
/// `Database/colmeia.sqlite3`.
#[derive(Clone)]
pub struct DbPath(pub PathBuf);

type Ext = Option<Extension<DbPath>>;

pub fn routes() -> Router<SharedConfig> {
    Router::<SharedConfig>::new()
        .route(
            "/api/colmeia/ambientes",
            get(listar_ambientes).post(criar_ambiente),
        )
        .route(
            "/api/colmeia/ambientes/{id}",
            get(grafo).put(atualizar_ambiente).delete(excluir_ambiente),
        )
        .route("/api/colmeia/ambientes/{id}/celulas", post(criar_celula))
        .route("/api/colmeia/ambientes/{id}/redes", post(criar_rede))
        .route("/api/colmeia/ambientes/{id}/conexoes", post(criar_conexao))
        .route(
            "/api/colmeia/ambientes/{id}/compartilhamentos",
            get(listar_compartilhamentos),
        )
        .route(
            "/api/colmeia/celulas/{id}",
            put(atualizar_celula).delete(excluir_celula),
        )
        .route("/api/colmeia/celulas/{id}/layout", put(definir_layout))
        .route("/api/colmeia/celulas/{id}/funcoes", get(historico_funcoes))
        .route("/api/colmeia/celulas/{id}/ias", post(adicionar_ia))
        .route(
            "/api/colmeia/celulas/{id}/mensagens",
            get(listar_mensagens).post(adicionar_mensagem),
        )
        .route("/api/colmeia/ias/{id}", axum::routing::delete(remover_ia))
        .route(
            "/api/colmeia/redes/{id}",
            put(atualizar_rede).delete(excluir_rede),
        )
        .route(
            "/api/colmeia/redes/{id}/celulas/{celula_id}",
            put(adicionar_celula_na_rede).delete(remover_celula_da_rede),
        )
        .route(
            "/api/colmeia/conexoes/{id}",
            put(atualizar_conexao).delete(excluir_conexao),
        )
        .route(
            "/api/colmeia/conexoes/{id}/compartilhar",
            post(compartilhar),
        )
        .route(
            "/api/colmeia/conexoes/{id}/solicitar-revisao",
            post(solicitar_revisao),
        )
        .route(
            "/api/colmeia/compartilhamentos/{id}/responder-revisao",
            post(responder_revisao),
        )
        .route(
            "/api/colmeia/compartilhamentos/{id}/aceitar-revisao",
            post(aceitar_revisao),
        )
}

fn resposta(resultado: Result<Value, String>) -> Response {
    match resultado {
        Ok(mut valor) => {
            if !valor.is_object() {
                valor = json!({});
            }
            valor["success"] = json!(true);
            (StatusCode::OK, Json(valor)).into_response()
        }
        Err(erro) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "success": false, "error": erro })),
        )
            .into_response(),
    }
}

/// Abre o banco em uma thread de trabalho (SQLite é síncrono) e roda a operação.
async fn executar<F>(ext: Ext, job: F) -> Response
where
    F: FnOnce(&mut Store) -> Result<Value, String> + Send + 'static,
{
    let caminho = ext.map(|Extension(p)| p.0);
    let feito = tokio::task::spawn_blocking(move || {
        let mut store = match caminho {
            Some(p) => Store::open_at(&p)?,
            None => Store::open()?,
        };
        job(&mut store)
    })
    .await;
    match feito {
        Ok(resultado) => resposta(resultado),
        Err(erro) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "success": false, "error": erro.to_string() })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct NovoAmbiente {
    nome: String,
    #[serde(default)]
    descricao: String,
}

#[derive(Deserialize)]
struct AtualizaAmbiente {
    nome: Option<String>,
    descricao: Option<String>,
}

#[derive(Deserialize)]
struct NovaRede {
    nome: String,
    #[serde(default)]
    descricao: String,
    #[serde(default)]
    cor: String,
}

#[derive(Deserialize)]
struct AtualizaRede {
    nome: Option<String>,
    descricao: Option<String>,
    cor: Option<String>,
}

#[derive(Deserialize)]
struct FiltroCompartilhamentos {
    celula_id: Option<i64>,
    limite: Option<i64>,
}

#[derive(Deserialize)]
struct FiltroMensagens {
    depois_de: Option<i64>,
    limite: Option<i64>,
}

// ---- Colmeias ----
async fn listar_ambientes(ext: Ext) -> Response {
    executar(ext, |s| s.listar_ambientes()).await
}

async fn criar_ambiente(ext: Ext, Json(b): Json<NovoAmbiente>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "ambiente": s.criar_ambiente(&b.nome, &b.descricao)? }))
    })
    .await
}

async fn grafo(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.grafo(id)).await
}

async fn atualizar_ambiente(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<AtualizaAmbiente>,
) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "ambiente": s.atualizar_ambiente(id, b.nome.as_deref(), b.descricao.as_deref())? }))
    })
    .await
}

async fn excluir_ambiente(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.excluir_ambiente(id).map(|_| json!({}))).await
}

// ---- Células ----
async fn criar_celula(ext: Ext, Path(id): Path<i64>, Json(b): Json<NovaCelula>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "celula": s.criar_celula(id, b)? }))
    })
    .await
}

async fn atualizar_celula(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<AtualizaCelula>,
) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "celula": s.atualizar_celula(id, b)? }))
    })
    .await
}

async fn excluir_celula(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.excluir_celula(id).map(|_| json!({}))).await
}

async fn definir_layout(ext: Ext, Path(id): Path<i64>, Json(b): Json<AtualizaLayout>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "layout": s.definir_layout(id, b)? }))
    })
    .await
}

async fn historico_funcoes(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.historico_funcoes(id)).await
}

async fn adicionar_ia(ext: Ext, Path(id): Path<i64>, Json(b): Json<NovaIa>) -> Response {
    executar(ext, move |s| Ok(json!({ "ia": s.adicionar_ia(id, b)? }))).await
}

async fn remover_ia(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.remover_ia(id).map(|_| json!({}))).await
}

async fn listar_mensagens(
    ext: Ext,
    Path(id): Path<i64>,
    Query(q): Query<FiltroMensagens>,
) -> Response {
    executar(ext, move |s| s.listar_mensagens(id, q.depois_de, q.limite)).await
}

async fn adicionar_mensagem(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<NovaMensagem>,
) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "mensagem": s.adicionar_mensagem(id, b)? }))
    })
    .await
}

// ---- Redes ----
async fn criar_rede(ext: Ext, Path(id): Path<i64>, Json(b): Json<NovaRede>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "rede": s.criar_rede(id, &b.nome, &b.descricao, &b.cor)? }))
    })
    .await
}

async fn atualizar_rede(ext: Ext, Path(id): Path<i64>, Json(b): Json<AtualizaRede>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "rede": s.atualizar_rede(id, b.nome.as_deref(), b.descricao.as_deref(), b.cor.as_deref())? }))
    })
    .await
}

async fn excluir_rede(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.excluir_rede(id).map(|_| json!({}))).await
}

async fn adicionar_celula_na_rede(ext: Ext, Path((id, celula_id)): Path<(i64, i64)>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "rede": s.adicionar_celula_na_rede(id, celula_id)? }))
    })
    .await
}

async fn remover_celula_da_rede(ext: Ext, Path((id, celula_id)): Path<(i64, i64)>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "rede": s.remover_celula_da_rede(id, celula_id)? }))
    })
    .await
}

// ---- Conexões e compartilhamento ----
async fn criar_conexao(ext: Ext, Path(id): Path<i64>, Json(b): Json<NovaConexao>) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "conexao": s.criar_conexao(id, b)? }))
    })
    .await
}

async fn atualizar_conexao(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<AtualizaConexao>,
) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "conexao": s.atualizar_conexao(id, b)? }))
    })
    .await
}

async fn excluir_conexao(ext: Ext, Path(id): Path<i64>) -> Response {
    executar(ext, move |s| s.excluir_conexao(id).map(|_| json!({}))).await
}

async fn compartilhar(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<NovoCompartilhamento>,
) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "compartilhamento": s.compartilhar(id, b)? }))
    })
    .await
}

async fn solicitar_revisao(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<PedidoRevisao>,
) -> Response {
    executar(ext, move |s| {
        Ok(json!({ "pedido": s.solicitar_revisao(id, b)? }))
    })
    .await
}

async fn responder_revisao(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<RespostaRevisao>,
) -> Response {
    executar(ext, move |s| s.responder_revisao(id, b.ia_id, &b.conteudo)).await
}

async fn aceitar_revisao(
    ext: Ext,
    Path(id): Path<i64>,
    Json(b): Json<AvaliacaoRevisao>,
) -> Response {
    executar(ext, move |s| s.aceitar_revisao(id, &b.comentario)).await
}

async fn listar_compartilhamentos(
    ext: Ext,
    Path(id): Path<i64>,
    Query(q): Query<FiltroCompartilhamentos>,
) -> Response {
    executar(ext, move |s| {
        s.listar_compartilhamentos(id, q.celula_id, q.limite)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::fileio::scratch_dir;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    async fn servidor(dir: &std::path::Path) -> String {
        let config: SharedConfig = Arc::new(RwLock::new(None));
        let app = routes()
            .layer(Extension(DbPath(dir.join("colmeia-teste.db"))))
            .with_state(config);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        base
    }

    #[tokio::test]
    async fn hive_flow_works_over_http() {
        let dir = scratch_dir("colmeia-http");
        let base = servidor(&dir).await;
        let http = reqwest::Client::new();
        let enviar = |metodo: reqwest::Method, caminho: String, corpo: Value| {
            let http = http.clone();
            let url = format!("{base}{caminho}");
            async move {
                let r = http.request(metodo, url).json(&corpo).send().await.unwrap();
                (r.status().as_u16(), r.json::<Value>().await.unwrap())
            }
        };
        let post = |c: &str, b: Value| enviar(reqwest::Method::POST, c.to_string(), b);
        let put = |c: &str, b: Value| enviar(reqwest::Method::PUT, c.to_string(), b);
        let del = |c: &str| enviar(reqwest::Method::DELETE, c.to_string(), json!({}));
        let get = |c: String| {
            let http = http.clone();
            let url = format!("{base}{c}");
            async move {
                let r = http.get(url).send().await.unwrap();
                (r.status().as_u16(), r.json::<Value>().await.unwrap())
            }
        };

        let (st, r) = post("/api/colmeia/ambientes", json!({"nome": "Desenvolvimento"})).await;
        assert_eq!((st, r["success"].clone()), (200, json!(true)), "{r}");
        let amb = r["ambiente"]["id"].as_i64().unwrap();
        let (st, r) = post("/api/colmeia/ambientes", json!({"nome": "Desenvolvimento"})).await;
        assert_eq!(st, 400);
        assert_eq!(r["success"], false);

        let mut celulas = Vec::new();
        for (titulo, funcao) in [
            ("Planejamento", "propor etapas"),
            ("Programação", "implementar"),
        ] {
            let (_, r) = post(
                &format!("/api/colmeia/ambientes/{amb}/celulas"),
                json!({"titulo": titulo, "funcao": funcao}),
            )
            .await;
            celulas.push(r["celula"]["id"].as_i64().unwrap());
        }
        let (plan, prog) = (celulas[0], celulas[1]);

        let (_, r) = post(
            &format!("/api/colmeia/ambientes/{amb}/conexoes"),
            json!({"origem_id": plan, "destino_id": prog, "tipo": "envia"}),
        )
        .await;
        let x = r["conexao"]["id"].as_i64().unwrap();
        assert_eq!(r["conexao"]["compartilha"], "nada");

        let envio = json!({"de_celula_id": plan, "tipo": "resumo", "conteudo": "spec"});
        let (st, r) = post(
            &format!("/api/colmeia/conexoes/{x}/compartilhar"),
            envio.clone(),
        )
        .await;
        assert_eq!(st, 400, "sem liberação nada circula: {r}");
        let (st, _) = put(
            &format!("/api/colmeia/conexoes/{x}"),
            json!({"compartilha": "resumo"}),
        )
        .await;
        assert_eq!(st, 200);
        let (st, r) = post(&format!("/api/colmeia/conexoes/{x}/compartilhar"), envio).await;
        assert_eq!(st, 200, "{r}");
        for origem_ref in [
            "pedido_revisao",
            "pedido_revisao: manual",
            "resposta_revisao:1:ia:1",
            "avaliacao_revisao:1:aceita",
        ] {
            let (st, r) = post(
                &format!("/api/colmeia/conexoes/{x}/compartilhar"),
                json!({
                    "de_celula_id": plan,
                    "tipo": "resumo",
                    "conteudo": "tentativa de imitar evento de revisão",
                    "origem_ref": origem_ref
                }),
            )
            .await;
            assert_eq!(
                st, 400,
                "referência reservada deve ser rejeitada ({origem_ref}): {r}"
            );
        }

        // rotas /celulas/{id} e /ambientes/{id} não se confundem
        let (st, r) = put(
            &format!("/api/colmeia/celulas/{prog}/layout"),
            json!({"x": 500.0, "y": 80.0}),
        )
        .await;
        assert_eq!((st, r["layout"]["x"].clone()), (200, json!(500.0)));
        let (st, _) = put(
            &format!("/api/colmeia/celulas/{prog}"),
            json!({"indice": "1.2", "funcao": "revisar"}),
        )
        .await;
        assert_eq!(st, 200);
        let (st, r) = post(
            &format!("/api/colmeia/celulas/{prog}/ias"),
            json!({"rotulo": "Claude", "papel": "programadora"}),
        )
        .await;
        assert_eq!(st, 200, "{r}");
        let ia_prog = r["ia"]["id"].as_i64().unwrap();
        let (st, r) = post(
            &format!("/api/colmeia/celulas/{plan}/ias"),
            json!({"rotulo": "Revisora", "papel": "auditoria"}),
        )
        .await;
        assert_eq!(st, 200, "{r}");
        let ia_estrangeira = r["ia"]["id"].as_i64().unwrap();
        let (_, r) = post(
            &format!("/api/colmeia/ambientes/{amb}/redes"),
            json!({"nome": "Testes"}),
        )
        .await;
        let rede = r["rede"]["id"].as_i64().unwrap();
        let (st, _) = put(
            &format!("/api/colmeia/redes/{rede}/celulas/{prog}"),
            json!({}),
        )
        .await;
        assert_eq!(st, 200);
        let (st, r) = post(
            &format!("/api/colmeia/celulas/{prog}/mensagens"),
            json!({"papel": "usuario", "conteudo": "oi"}),
        )
        .await;
        assert_eq!(st, 200, "{r}");
        let mensagem_usuario = r["mensagem"]["id"].as_i64().unwrap();
        let (st, r) = post(
            &format!("/api/colmeia/celulas/{prog}/mensagens"),
            json!({"papel": "ia", "ia_id": ia_prog, "conteudo": "resposta da IA"}),
        )
        .await;
        assert_eq!(st, 200, "{r}");
        let mensagem_ia = r["mensagem"]["id"].as_i64().unwrap();
        assert_eq!(r["mensagem"]["papel"], "ia");
        assert_eq!(r["mensagem"]["ia_id"], ia_prog);
        let (st, r) = post(
            &format!("/api/colmeia/celulas/{prog}/mensagens"),
            json!({"papel": "sistema", "conteudo": "Falha simulada"}),
        )
        .await;
        assert_eq!(st, 200, "{r}");
        let mensagem_sistema = r["mensagem"]["id"].as_i64().unwrap();

        let (st, r) = post(
            &format!("/api/colmeia/celulas/{prog}/mensagens"),
            json!({"papel": "ia", "ia_id": ia_estrangeira, "conteudo": "não pode entrar"}),
        )
        .await;
        assert_eq!(
            st, 400,
            "uma IA de outra célula não pode assinar a mensagem: {r}"
        );
        let (st, r) = post(
            &format!("/api/colmeia/celulas/{prog}/mensagens"),
            json!({"papel": "desconhecido", "conteudo": "papel inválido"}),
        )
        .await;
        assert_eq!(st, 400, "papéis fora do contrato devem ser rejeitados: {r}");

        let (st, g) = get(format!("/api/colmeia/ambientes/{amb}")).await;
        assert_eq!(st, 200);
        assert_eq!(g["resumo"]["celulas"], 2);
        assert_eq!(g["resumo"]["modo_derivado"], "chat");
        assert_eq!(g["celulas"][1]["indice"], "1.2");
        assert_eq!(g["celulas"][1]["redes"], json!([rede]));
        let (_, h) = get(format!("/api/colmeia/ambientes/{amb}/compartilhamentos")).await;
        assert_eq!(h["compartilhamentos"].as_array().unwrap().len(), 1);
        let (st, m) = get(format!("/api/colmeia/celulas/{prog}/mensagens")).await;
        assert_eq!(st, 200);
        assert_eq!(m["mensagens"].as_array().unwrap().len(), 3);
        assert_eq!(m["mensagens"][0]["id"], mensagem_usuario);
        assert_eq!(m["mensagens"][0]["papel"], "usuario");
        assert_eq!(m["mensagens"][0]["conteudo"], "oi");
        assert_eq!(m["mensagens"][1]["id"], mensagem_ia);
        assert_eq!(m["mensagens"][1]["papel"], "ia");
        assert_eq!(m["mensagens"][1]["ia_id"], ia_prog);
        assert_eq!(m["mensagens"][2]["id"], mensagem_sistema);
        assert_eq!(m["mensagens"][2]["papel"], "sistema");

        let (st, pagina) = get(format!(
            "/api/colmeia/celulas/{prog}/mensagens?depois_de={mensagem_usuario}&limite=1"
        ))
        .await;
        assert_eq!(st, 200);
        assert_eq!(pagina["mensagens"].as_array().unwrap().len(), 1);
        assert_eq!(pagina["mensagens"][0]["id"], mensagem_ia);
        let (st, conexao_revisao) = post(
            &format!("/api/colmeia/ambientes/{amb}/conexoes"),
            json!({
                "origem_id": plan,
                "destino_id": prog,
                "tipo": "revisa",
                "compartilha": "mensagem"
            }),
        )
        .await;
        assert_eq!(st, 200, "{conexao_revisao}");
        let conexao_revisao_id = conexao_revisao["conexao"]["id"].as_i64().unwrap();
        let (st, pedido) = post(
            &format!("/api/colmeia/conexoes/{conexao_revisao_id}/solicitar-revisao"),
            json!({
                "de_celula_id": prog,
                "instrucao": "Revise a solução e procure casos extremos.",
                "contexto": "Trecho de código selecionado para revisão.",
                "origem_ref": format!("mensagem {mensagem_usuario}")
            }),
        )
        .await;
        assert_eq!(st, 200, "{pedido}");
        assert_eq!(pedido["pedido"]["de_celula_id"], prog);
        assert_eq!(pedido["pedido"]["para_celula_id"], plan);
        assert_eq!(pedido["pedido"]["tipo"], "mensagem");
        let (st, caixa_entrada) = get(format!(
            "/api/colmeia/ambientes/{amb}/compartilhamentos?celula_id={plan}"
        ))
        .await;
        assert_eq!(st, 200);
        assert!(caixa_entrada["compartilhamentos"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |item| item["origem_ref"] == format!("pedido_revisao: mensagem {mensagem_usuario}")
            ));
        let (st, ia_revisora) = post(
            &format!("/api/colmeia/celulas/{plan}/ias"),
            json!({
                "provider_id": 77,
                "rotulo": "IA Revisora",
                "papel": "revisora"
            }),
        )
        .await;
        assert_eq!(st, 200, "{ia_revisora}");
        let ia_revisora_id = ia_revisora["ia"]["id"].as_i64().unwrap();
        let pedido_id = pedido["pedido"]["id"].as_i64().unwrap();
        let (st, resposta_revisao) = post(
            &format!("/api/colmeia/compartilhamentos/{pedido_id}/responder-revisao"),
            json!({
                "ia_id": ia_revisora_id,
                "conteudo": "A solução está correta; falta testar o caso vazio."
            }),
        )
        .await;
        assert_eq!(st, 200, "{resposta_revisao}");
        assert_eq!(resposta_revisao["mensagem"]["papel"], "ia");
        assert_eq!(resposta_revisao["mensagem"]["ia_id"], ia_revisora_id);
        assert_eq!(resposta_revisao["resposta"]["de_celula_id"], plan);
        assert_eq!(resposta_revisao["resposta"]["para_celula_id"], prog);
        assert_eq!(
            resposta_revisao["resposta"]["origem_ref"],
            format!("resposta_revisao:{pedido_id}:ia:{ia_revisora_id}")
        );
        let (st, duplicada) = post(
            &format!("/api/colmeia/compartilhamentos/{pedido_id}/responder-revisao"),
            json!({
                "ia_id": ia_revisora_id,
                "conteudo": "Resposta duplicada."
            }),
        )
        .await;
        assert_eq!(st, 400, "{duplicada}");
        let (st, caixa_solicitante) = get(format!(
            "/api/colmeia/ambientes/{amb}/compartilhamentos?celula_id={prog}"
        ))
        .await;
        assert_eq!(st, 200);
        assert!(caixa_solicitante["compartilhamentos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["origem_ref"]
                == format!("resposta_revisao:{pedido_id}:ia:{ia_revisora_id}")));

        let resposta_id = resposta_revisao["resposta"]["id"].as_i64().unwrap();
        let (st, avaliacao) = post(
            &format!("/api/colmeia/compartilhamentos/{resposta_id}/aceitar-revisao"),
            json!({"comentario": "Revisão conferida e aceita."}),
        )
        .await;
        assert_eq!(st, 200, "{avaliacao}");
        assert_eq!(avaliacao["de_celula_id"], prog);
        assert_eq!(avaliacao["para_celula_id"], plan);
        assert_eq!(
            avaliacao["origem_ref"],
            format!("avaliacao_revisao:{pedido_id}:aceita")
        );
        assert!(avaliacao["conteudo"]
            .as_str()
            .unwrap()
            .contains("Revisão conferida e aceita."));
        let (st, repetida) = post(
            &format!("/api/colmeia/compartilhamentos/{resposta_id}/aceitar-revisao"),
            json!({}),
        )
        .await;
        assert_eq!(st, 400, "{repetida}");

        let (_, f) = get(format!("/api/colmeia/celulas/{prog}/funcoes")).await;
        assert_eq!(f["funcoes"].as_array().unwrap().len(), 2);

        // índice null remove; célula com histórico de compartilhamento não é excluída
        let (_, r) = put(
            &format!("/api/colmeia/celulas/{prog}"),
            json!({"indice": null}),
        )
        .await;
        assert!(r["celula"]["indice"].is_null());
        let (st, _) = del(&format!("/api/colmeia/celulas/{plan}")).await;
        assert_eq!(st, 400);
        let (st, _) = get("/api/colmeia/ambientes/999".into()).await;
        assert_eq!(st, 400);
        let (st, _) = del(&format!("/api/colmeia/ambientes/{amb}")).await;
        assert_eq!(st, 200);
        let (_, lista) = get("/api/colmeia/ambientes".into()).await;
        assert_eq!(lista["ambientes"], json!([]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
