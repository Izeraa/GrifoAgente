//! Orçamento conservador de execução para máquinas com pouca memória.
use std::thread;

#[derive(Clone, Debug)]
pub struct ResourceBudget {
    pub io_workers: usize,
    pub cpu_workers: usize,
    pub network_workers: usize,
    pub queue_capacity: usize,
}

impl ResourceBudget {
    /// Perfil econômico: poucos workers assíncronos e filas limitadas.
    /// CPU fica em um worker por padrão para evitar competir com o modelo local.
    pub fn low_memory() -> Self {
        let cores = thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1);
        Self {
            io_workers: 2.min(cores.max(1)),
            cpu_workers: 1,
            network_workers: 1,
            queue_capacity: 16,
        }
    }

    pub fn total_workers(&self) -> usize {
        self.io_workers + self.cpu_workers + self.network_workers
    }
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self::low_memory()
    }
}
