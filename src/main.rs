
mod config;
mod git;
mod knowledge;
mod symbols;
mod database;
mod runner;
mod llm;
mod server;
mod tree;
mod providers;
mod provider_catalog;

use config::AgentConfig;
use server::{create_router, SharedConfig};

use std::sync::Arc;
use tokio::sync::RwLock;

#[tokio::main]
async fn main() {
    println!("==================================");
    println!("       GRIFO AGENTE");
    println!("==================================");

    // Carregar configuração anterior, se existir
    let saved_config = match tokio::fs::read_to_string("grifo-config.json").await {
        Ok(data) => {
            match serde_json::from_str::<AgentConfig>(&data) {
                Ok(config) => match config.validate() {
                    Ok(valid) => {
                        println!("Configuração anterior carregada.");
                        Some(valid)
                    }
                    Err(error) => {
                        println!("Configuração anterior inválida: {}", error);
                        None
                    }
                },
                Err(error) => {
                    println!("grifo-config.json ilegível: {}", error);
                    None
                }
            }
        }
        Err(_) => None,
    };

    if let Err(error) = database::initialize() {
        eprintln!("Erro ao inicializar banco SQLite: {}", error);
    }

    let state: SharedConfig = Arc::new(RwLock::new(saved_config));

    let app = create_router(state);

    let address = "127.0.0.1:3000";

    let listener = tokio::net::TcpListener::bind(address)
    .await
    .expect("Não foi possível iniciar o servidor.");

    println!("Servidor iniciado!");
    println!("Página: http://{}", address);
    println!("Pressione CTRL+C para encerrar.");

    axum::serve(listener, app)
    .await
    .expect("Erro no servidor HTTP.");
}
