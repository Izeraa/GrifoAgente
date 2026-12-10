//! Executor concorrente limitado. O núcleo agenda; handlers especializados executam.
use super::{
    resource_budget::ResourceBudget,
    task::{unix_timestamp, TaskClass, TaskSnapshot, TaskStatus},
};
use async_trait::async_trait;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};
use tokio::sync::{mpsc, Mutex};

#[async_trait]
pub trait TaskHandler: Send + Sync {
    async fn execute(&self, payload: Value) -> Result<Value, String>;
}

#[derive(Clone)]
struct HandlerEntry {
    class: TaskClass,
    handler: Arc<dyn TaskHandler>,
}

struct Job {
    id: u64,
    payload: Value,
    handler: Arc<dyn TaskHandler>,
}

pub struct TaskScheduler {
    queues: HashMap<TaskClass, mpsc::Sender<Job>>,
    handlers: RwLock<HashMap<String, HandlerEntry>>,
    tasks: Arc<tokio::sync::RwLock<HashMap<u64, TaskSnapshot>>>,
}

impl TaskScheduler {
    pub fn new(budget: ResourceBudget) -> Self {
        let tasks = Arc::new(tokio::sync::RwLock::new(HashMap::new()));
        let mut queues = HashMap::new();

        for (class, workers) in [
            (TaskClass::Io, budget.io_workers),
            (TaskClass::Cpu, budget.cpu_workers),
            (TaskClass::Network, budget.network_workers),
        ] {
            if workers == 0 {
                continue;
            }
            let (tx, rx) = mpsc::channel::<Job>(budget.queue_capacity.max(1));
            let receiver = Arc::new(Mutex::new(rx));
            for _ in 0..workers {
                tokio::spawn(worker_loop(receiver.clone(), tasks.clone()));
            }
            queues.insert(class, tx);
        }

        Self {
            queues,
            handlers: RwLock::new(HashMap::new()),
            tasks,
        }
    }

    pub fn register(
        &self,
        kind: impl Into<String>,
        class: TaskClass,
        handler: Arc<dyn TaskHandler>,
    ) -> Result<(), String> {
        let kind = kind.into();
        if kind.trim().is_empty() || kind.len() > 80 {
            return Err("Identificador de tarefa inválido.".into());
        }
        if !self.queues.contains_key(&class) {
            return Err("Não há workers configurados para essa classe de tarefa.".into());
        }
        let mut handlers = self
            .handlers
            .write()
            .map_err(|_| "Registro de tarefas indisponível.")?;
        if handlers.contains_key(&kind) {
            return Err(format!("A tarefa '{kind}' já está registrada."));
        }
        handlers.insert(kind, HandlerEntry { class, handler });
        Ok(())
    }

    /// Restaura o histórico recente e recoloca tarefas interrompidas na fila.
    /// O payload é persistido, portanto a retomada não depende do cliente reenviá-lo.
    pub async fn restore(&self) -> Result<usize, String> {
        let stored =
            tokio::task::spawn_blocking(|| crate::storage::task_repository::load_recent(256))
                .await
                .map_err(|error| format!("Falha ao carregar tarefas: {error}"))?
                .map_err(|error| format!("Falha ao carregar tarefas: {error}"))?;

        let mut restored = 0;
        for record in stored {
            let mut snapshot = record.snapshot;
            if snapshot.status == TaskStatus::Running {
                snapshot.status = TaskStatus::Queued;
                snapshot.started_at = None;
                persist_snapshot(snapshot.clone()).await?;
            }

            self.tasks
                .write()
                .await
                .insert(snapshot.id, snapshot.clone());

            if snapshot.status != TaskStatus::Queued {
                continue;
            }

            let entry = self
                .handlers
                .read()
                .map_err(|_| "Registro de tarefas indisponível.")?
                .get(&snapshot.kind)
                .cloned();

            let Some(entry) = entry else {
                snapshot.status = TaskStatus::Failed;
                snapshot.finished_at = Some(unix_timestamp());
                snapshot.error =
                    Some("Tarefa interrompida: handler não registrado nesta versão.".into());
                self.tasks
                    .write()
                    .await
                    .insert(snapshot.id, snapshot.clone());
                persist_snapshot(snapshot).await?;
                continue;
            };

            let Some(sender) = self.queues.get(&entry.class) else {
                snapshot.status = TaskStatus::Failed;
                snapshot.finished_at = Some(unix_timestamp());
                snapshot.error = Some("Tarefa interrompida: classe sem worker disponível.".into());
                self.tasks
                    .write()
                    .await
                    .insert(snapshot.id, snapshot.clone());
                persist_snapshot(snapshot).await?;
                continue;
            };

            if sender
                .send(Job {
                    id: snapshot.id,
                    payload: record.payload,
                    handler: entry.handler,
                })
                .await
                .is_err()
            {
                snapshot.status = TaskStatus::Failed;
                snapshot.finished_at = Some(unix_timestamp());
                snapshot.error = Some("Não foi possível restaurar a tarefa na fila.".into());
                self.tasks
                    .write()
                    .await
                    .insert(snapshot.id, snapshot.clone());
                persist_snapshot(snapshot).await?;
            } else {
                restored += 1;
            }
        }
        Ok(restored)
    }

    pub async fn submit(&self, kind: &str, payload: Value) -> Result<TaskSnapshot, String> {
        let entry = self
            .handlers
            .read()
            .map_err(|_| "Registro de tarefas indisponível.")?
            .get(kind)
            .cloned()
            .ok_or_else(|| format!("Tarefa não registrada: {kind}"))?;

        let submitted_at = unix_timestamp();
        let kind_for_db = kind.to_string();
        let payload_for_db = payload.clone();
        let class = entry.class;
        let snapshot = tokio::task::spawn_blocking(move || {
            crate::storage::task_repository::create_task(
                &kind_for_db,
                class,
                submitted_at,
                &payload_for_db,
            )
        })
        .await
        .map_err(|error| format!("Falha ao persistir tarefa: {error}"))?
        .map_err(|error| format!("Falha ao persistir tarefa: {error}"))?;

        self.cache_task(snapshot.clone()).await;

        let sender = self.queues.get(&entry.class).ok_or("Fila indisponível.")?;
        if sender
            .send(Job {
                id: snapshot.id,
                payload,
                handler: entry.handler,
            })
            .await
            .is_err()
        {
            let mut failed = snapshot.clone();
            failed.status = TaskStatus::Failed;
            failed.finished_at = Some(unix_timestamp());
            failed.error = Some("Fila de execução encerrada.".into());
            self.tasks.write().await.insert(failed.id, failed.clone());
            persist_snapshot(failed).await?;
            return Err("Não foi possível encaminhar a tarefa.".into());
        }
        Ok(snapshot)
    }

    async fn cache_task(&self, snapshot: TaskSnapshot) {
        let mut tasks = self.tasks.write().await;
        if tasks.len() >= 256 {
            let mut finished: Vec<u64> = tasks
                .iter()
                .filter(|(_, task)| {
                    matches!(task.status, TaskStatus::Succeeded | TaskStatus::Failed)
                })
                .map(|(id, _)| *id)
                .collect();
            finished.sort_unstable();
            for old_id in finished.into_iter().take(64) {
                tasks.remove(&old_id);
            }
        }
        tasks.insert(snapshot.id, snapshot);
    }

    pub async fn get(&self, id: u64) -> Option<TaskSnapshot> {
        if let Some(task) = self.tasks.read().await.get(&id).cloned() {
            return Some(task);
        }
        tokio::task::spawn_blocking(move || crate::storage::task_repository::get_task(id))
            .await
            .ok()?
            .ok()?
    }

    pub async fn list(&self) -> Vec<TaskSnapshot> {
        let tasks = self.tasks.read().await;
        let mut result: Vec<_> = tasks.values().cloned().collect();
        result.sort_by_key(|task| std::cmp::Reverse(task.id));
        result.truncate(100);
        result
    }
}

async fn persist_snapshot(snapshot: TaskSnapshot) -> Result<(), String> {
    tokio::task::spawn_blocking(move || crate::storage::task_repository::update_task(&snapshot))
        .await
        .map_err(|error| format!("Falha ao persistir estado da tarefa: {error}"))?
        .map_err(|error| format!("Falha ao persistir estado da tarefa: {error}"))
}

async fn worker_loop(
    receiver: Arc<Mutex<mpsc::Receiver<Job>>>,
    tasks: Arc<tokio::sync::RwLock<HashMap<u64, TaskSnapshot>>>,
) {
    loop {
        let job = {
            let mut rx = receiver.lock().await;
            rx.recv().await
        };
        let Some(job) = job else { break };

        let running = {
            let mut tasks = tasks.write().await;
            tasks.get_mut(&job.id).map(|task| {
                task.status = TaskStatus::Running;
                task.started_at = Some(unix_timestamp());
                task.clone()
            })
        };
        if let Some(snapshot) = running {
            if let Err(error) = persist_snapshot(snapshot).await {
                eprintln!("{error}");
            }
        }

        let outcome = job.handler.execute(job.payload).await;
        // Persiste o estado terminal antes de publicá-lo no cache. Assim, uma
        // consulta que já observa Succeeded/Failed também pode confiar no SQLite.
        let completed = {
            let tasks = tasks.read().await;
            tasks.get(&job.id).cloned().map(|mut task| {
                task.finished_at = Some(unix_timestamp());
                match outcome {
                    Ok(result) => {
                        task.status = TaskStatus::Succeeded;
                        task.result = Some(result);
                        task.error = None;
                    }
                    Err(error) => {
                        task.status = TaskStatus::Failed;
                        task.error = Some(error);
                    }
                }
                task
            })
        };
        if let Some(snapshot) = completed {
            match persist_snapshot(snapshot.clone()).await {
                Ok(()) => {
                    tasks.write().await.insert(snapshot.id, snapshot);
                }
                Err(error) => {
                    eprintln!("{error}");
                    let mut failed = snapshot;
                    failed.status = TaskStatus::Failed;
                    failed.error = Some(format!(
                        "Não foi possível persistir o resultado da tarefa: {error}"
                    ));
                    tasks.write().await.insert(failed.id, failed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn init_task_db() {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| {
            crate::storage::task_repository::initialize().expect("task DB initializes")
        });
    }

    struct Echo;
    #[async_trait]
    impl TaskHandler for Echo {
        async fn execute(&self, payload: Value) -> Result<Value, String> {
            Ok(payload)
        }
    }

    #[tokio::test]
    async fn task_is_queued_and_completed() {
        init_task_db();
        let scheduler = TaskScheduler::new(ResourceBudget {
            io_workers: 1,
            cpu_workers: 1,
            network_workers: 1,
            queue_capacity: 4,
        });
        scheduler
            .register("echo", TaskClass::Io, Arc::new(Echo))
            .unwrap();
        let submitted = scheduler.submit("echo", json!({"ok":true})).await.unwrap();
        assert_eq!(submitted.status, TaskStatus::Queued);

        let mut completed = None;
        for _ in 0..500 {
            if let Some(task) = scheduler.get(submitted.id).await {
                if task.status == TaskStatus::Succeeded {
                    completed = Some(task);
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let task = completed.expect("worker should finish the task");
        assert_eq!(task.result, Some(json!({"ok":true})));
        let persisted =
            tokio::task::spawn_blocking(move || crate::storage::task_repository::get_task(task.id))
                .await
                .unwrap()
                .unwrap()
                .expect("task should survive in SQLite");
        assert_eq!(persisted.status, TaskStatus::Succeeded);
        assert_eq!(persisted.result, Some(json!({"ok":true})));
    }

    struct BarrierHandler(Arc<tokio::sync::Barrier>);

    #[async_trait]
    impl TaskHandler for BarrierHandler {
        async fn execute(&self, _payload: Value) -> Result<Value, String> {
            self.0.wait().await;
            Ok(json!({"passed":true}))
        }
    }

    #[tokio::test]
    async fn independent_resource_classes_run_in_parallel() {
        init_task_db();
        let scheduler = TaskScheduler::new(ResourceBudget {
            io_workers: 1,
            cpu_workers: 1,
            network_workers: 1,
            queue_capacity: 4,
        });
        let barrier = Arc::new(tokio::sync::Barrier::new(2));
        scheduler
            .register(
                "io_gate",
                TaskClass::Io,
                Arc::new(BarrierHandler(barrier.clone())),
            )
            .unwrap();
        scheduler
            .register(
                "network_gate",
                TaskClass::Network,
                Arc::new(BarrierHandler(barrier)),
            )
            .unwrap();

        let (io, network) = tokio::join!(
            scheduler.submit("io_gate", json!({})),
            scheduler.submit("network_gate", json!({}))
        );
        let io = io.unwrap();
        let network = network.unwrap();

        // Workers independentes podem demorar mais em runners compartilhados de CI.
        // Cinco segundos evitam falso negativo sem mascarar deadlocks reais.
        for _ in 0..500 {
            let a = scheduler.get(io.id).await.unwrap();
            let b = scheduler.get(network.id).await.unwrap();
            if a.status == TaskStatus::Succeeded && b.status == TaskStatus::Succeeded {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("independent workers should reach the barrier and finish together");
    }
}
