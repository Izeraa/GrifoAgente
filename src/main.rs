mod ant_hat;
mod colmeia;
mod core;
mod database;
mod database_intelligence;
mod handoff;
mod history_memory;
mod indices;
mod intelligence;
mod local_guard;
mod modes;
mod octopus_hat;
mod sentinel;
mod server;
mod storage;
mod system;

use core::{resource_budget::ResourceBudget, scheduler::TaskScheduler};
use intelligence::config::{AgentConfig, SharedConfig};
use server::create_router;
use std::sync::Arc;
use system::config::{SharedSystemConfig, SystemConfig};
use tokio::sync::RwLock;

#[tokio::main]
async fn main() {
    println!("==================================");
    println!("       GRIFO AGENTE");
    println!("==================================");

    // Armazenamento local: bancos legados são preservados no local original. O startup não faz
    // backup/movimentação/migração automática; os módulos criam bancos novos com schemas versionados.
    let startup = match storage::startup::run() {
        Ok(report) => report,
        Err(error) => {
            eprintln!("Não foi possível preparar os dados locais: {error}");
            return;
        }
    };
    println!("{}", startup.summary());

    if let Err(error) = storage::catalog::prepare_layout() {
        eprintln!("Não foi possível preparar a estrutura Database/: {error}");
        return;
    }

    let saved_config =
        match tokio::fs::read_to_string(storage::paths::data_file("grifo-config.json")).await {
            Ok(data) => match serde_json::from_str::<AgentConfig>(&data) {
                Ok(config) => match config.validate() {
                    Ok(config) => {
                        println!("Configuração anterior carregada.");
                        Some(config)
                    }
                    Err(error) => {
                        eprintln!("Configuração anterior inválida: {error}");
                        None
                    }
                },
                Err(error) => {
                    eprintln!("grifo-config.json ilegível: {error}");
                    None
                }
            },
            Err(_) => None,
        };

    let legacy_folder = tokio::fs::read_to_string(storage::paths::data_file("grifo-config.json"))
        .await
        .ok()
        .and_then(|data| serde_json::from_str::<serde_json::Value>(&data).ok())
        .and_then(|value| {
            value
                .get("agent_folder")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        });

    // A pasta autorizada pertence ao domínio Sistema, não à configuração da IA.
    // Se ainda não existir o arquivo novo, recupera o caminho do JSON legado sem apagá-lo.
    let saved_system_config = match tokio::fs::read_to_string(storage::paths::data_file(
        "grifo-system-config.json",
    ))
    .await
    {
        Ok(data) => match serde_json::from_str::<SystemConfig>(&data) {
            Ok(config) => match config.validate() {
                Ok(config) => Some(config),
                Err(error) => {
                    eprintln!("Configuração do Sistema inválida: {error}");
                    None
                }
            },
            Err(error) => {
                eprintln!("grifo-system-config.json ilegível: {error}");
                None
            }
        },
        Err(_) => legacy_folder.and_then(|folder| {
            if folder.trim().is_empty() {
                None
            } else {
                SystemConfig {
                    agent_folder: folder,
                }
                .validate()
                .ok()
            }
        }),
    };

    if startup.degraded() {
        eprintln!(
            "Modo degradado: os bancos SQLite não foram inicializados para não criar bancos novos \
             ao lado de dados antigos com migração bloqueada."
        );
    } else {
        if let Err(error) = database::initialize() {
            eprintln!("Erro ao inicializar banco SQLite: {error}");
        }
        if let Err(error) = intelligence::providers::store::initialize() {
            eprintln!("Erro ao inicializar conexões de provedores: {error}");
        }
        if let Err(error) = system::git_history::initialize() {
            eprintln!("Erro ao inicializar histórico Git: {error}");
        }
        if let Err(error) = indices::initialize() {
            eprintln!("Erro ao inicializar catálogo de índices lógicos: {error}");
        }
        if let Err(error) = ant_hat::initialize() {
            eprintln!("Erro ao inicializar AntHAT: {error}");
        }
        if let Err(error) = colmeia::initialize() {
            eprintln!("Erro ao inicializar Modo Colmeia: {error}");
        }
        if let Err(error) = sentinel::initialize() {
            eprintln!("Erro ao inicializar diário do Sentinela: {error}");
        }
        if let Err(error) = system::workspace::projects::initialize() {
            eprintln!("Erro ao inicializar banco de projetos: {error}");
        }
        if let Err(error) = system::symbols::initialize() {
            eprintln!("Erro ao inicializar índice de símbolos: {error}");
        }
        if let Err(error) = storage::task_repository::initialize() {
            eprintln!("Erro ao inicializar banco de tarefas: {error}");
        }
        if let Err(error) = storage::catalog::write_catalog() {
            eprintln!("Não foi possível gerar DATABASE-CATALOG.txt: {error}");
        }
        match database_intelligence::initialize() {
            Ok(count) => println!("Database Intelligence: {count} banco(s) documentado(s)."),
            Err(error) => {
                eprintln!("Database Intelligence não conseguiu atualizar os TXT: {error}")
            }
        }
    }

    let state: SharedConfig = Arc::new(RwLock::new(saved_config));
    let system_state: SharedSystemConfig = Arc::new(RwLock::new(saved_system_config));
    let budget = ResourceBudget::low_memory();
    let scheduler = Arc::new(TaskScheduler::new(budget.clone()));
    if let Err(error) = scheduler.register(
        "workspace.inventory",
        system::workspace::inventory::task_class(),
        system::workspace::inventory::handler(system_state.clone()),
    ) {
        eprintln!("Não foi possível registrar inventário: {error}");
    }

    match scheduler.restore().await {
        Ok(count) if count > 0 => println!("{} tarefa(s) restaurada(s) da sessão anterior.", count),
        Ok(_) => {}
        Err(error) => eprintln!("Não foi possível restaurar tarefas: {error}"),
    }

    println!(
        "Executor modular iniciado: {} workers (I/O {}, CPU {}, rede {}).",
        budget.total_workers(),
        budget.io_workers,
        budget.cpu_workers,
        budget.network_workers
    );

    let app = create_router(state, system_state, scheduler);
    let address = "127.0.0.1:3000";
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("Não foi possível iniciar o servidor.");

    println!("Servidor iniciado!");
    println!("Página: http://{address}");
    println!("Pressione CTRL+C para encerrar.");

    axum::serve(listener, app)
        .await
        .expect("Erro no servidor HTTP.");
}
