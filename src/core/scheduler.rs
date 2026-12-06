//! Executor concorrente limitado. O núcleo agenda; handlers especializados executam.
use super::{
    resource_budget::ResourceBudget,
    task::{unix_timestamp, TaskClass, TaskSnapshot, TaskStatus},
};
use async_trait::async_trait;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, RwLock,
    },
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
    kind: String,
    payload: Value,
    handler: Arc<dyn TaskHandler>,
}

pub struct TaskScheduler {
    queues: HashMap<TaskClass, mpsc::Sender<Job>>,
    handlers: RwLock<HashMap<String, HandlerEntry>>,
    tasks: Arc<tokio::sync::RwLock<HashMap<u64, TaskSnapshot>>>,
    next_id: AtomicU64,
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
            next_id: AtomicU64::new(1),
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
        let mut handlers = self.handlers.write().map_err(|_| "Registro de tarefas indisponível.")?;
        if handlers.contains_key(&kind) {
            return Err(format!("A tarefa '{kind}' já está registrada."));
        }
        handlers.insert(kind, HandlerEntry { class, handler });
        Ok(())
    }

    pub async fn submit(&self, kind: &str, payload: Value) -> Result<TaskSnapshot, String> {
        let entry = self.handlers
            .read()
            .map_err(|_| "Registro de tarefas indisponível.")?
            .get(kind)
            .cloned()
            .ok_or_else(|| format!("Tarefa não registrada: {kind}"))?;

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let now = unix_timestamp();
        let snapshot = TaskSnapshot {
            id,
            kind: kind.to_string(),
            class: entry.class,
            status: TaskStatus::Queued,
            submitted_at: now,
            started_at: None,
            finished_at: None,
            result: None,
            error: None,
        };

        {
            let mut tasks = self.tasks.write().await;
            if tasks.len() >= 256 {
                let mut finished: Vec<u64> = tasks.iter()
                    .filter(|(_, task)| matches!(task.status, TaskStatus::Succeeded | TaskStatus::Failed))
                    .map(|(id, _)| *id)
                    .collect();
                finished.sort_unstable();
                for old_id in finished.into_iter().take(64) {
                    tasks.remove(&old_id);
                }
            }
            tasks.insert(id, snapshot.clone());
        }

        let sender = self.queues.get(&entry.class).ok_or("Fila indisponível.")?;
        if sender.send(Job {
            id,
            kind: kind.to_string(),
            payload,
            handler: entry.handler,
        }).await.is_err() {
            if let Some(task) = self.tasks.write().await.get_mut(&id) {
                task.status = TaskStatus::Failed;
                task.finished_at = Some(unix_timestamp());
                task.error = Some("Fila de execução encerrada.".into());
            }
            return Err("Não foi possível encaminhar a tarefa.".into());
        }
        Ok(snapshot)
    }

    pub async fn get(&self, id: u64) -> Option<TaskSnapshot> {
        self.tasks.read().await.get(&id).cloned()
    }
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

        if let Some(task) = tasks.write().await.get_mut(&job.id) {
            task.status = TaskStatus::Running;
            task.started_at = Some(unix_timestamp());
        }

        let outcome = job.handler.execute(job.payload).await;
        if let Some(task) = tasks.write().await.get_mut(&job.id) {
            task.finished_at = Some(unix_timestamp());
            match outcome {
                Ok(result) => {
                    task.status = TaskStatus::Succeeded;
                    task.result = Some(result);
                }
                Err(error) => {
                    task.status = TaskStatus::Failed;
                    task.error = Some(error);
                }
            }
        }
        let _ = job.kind;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Echo;
    #[async_trait]
    impl TaskHandler for Echo {
        async fn execute(&self, payload: Value) -> Result<Value, String> {
            Ok(payload)
        }
    }

    #[tokio::test]
    async fn task_is_queued_and_completed() {
        let scheduler = TaskScheduler::new(ResourceBudget {
            io_workers: 1, cpu_workers: 1, network_workers: 1, queue_capacity: 4,
        });
        scheduler.register("echo", TaskClass::Io, Arc::new(Echo)).unwrap();
        let submitted = scheduler.submit("echo", json!({"ok":true})).await.unwrap();
        assert_eq!(submitted.status, TaskStatus::Queued);

        let mut completed = None;
        for _ in 0..50 {
            if let Some(task) = scheduler.get(submitted.id).await {
                if task.status == TaskStatus::Succeeded {
                    completed = Some(task);
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        let task = completed.expect("worker should finish the task");
        assert_eq!(task.result, Some(json!({"ok":true})));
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
        let scheduler = TaskScheduler::new(ResourceBudget {
            io_workers: 1, cpu_workers: 1, network_workers: 1, queue_capacity: 4,
        });
        let barrier = Arc::new(tokio::sync::Barrier::new(2));
        scheduler.register("io_gate", TaskClass::Io, Arc::new(BarrierHandler(barrier.clone()))).unwrap();
        scheduler.register("network_gate", TaskClass::Network, Arc::new(BarrierHandler(barrier))).unwrap();

        let (io, network) = tokio::join!(
            scheduler.submit("io_gate", json!({})),
            scheduler.submit("network_gate", json!({}))
        );
        let io = io.unwrap();
        let network = network.unwrap();

        for _ in 0..100 {
            let a = scheduler.get(io.id).await.unwrap();
            let b = scheduler.get(network.id).await.unwrap();
            if a.status == TaskStatus::Succeeded && b.status == TaskStatus::Succeeded {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        panic!("independent workers should reach the barrier and finish together");
    }

}
