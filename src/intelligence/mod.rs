//! Módulo de Inteligências: tudo que administra e executa modelos de IA.
//!
//! Responsabilidades: configuração da IA, provedores e credenciais, seleção da IA
//! principal e alternativas (`orchestrator`), chamadas simples (`llm`), runtimes locais
//! (`runtime`) e a execução do chat com ferramentas (`single`).
//!
//! Regra de dependência: uma IA não acessa o computador por conta própria. Tudo que toca
//! arquivos, Git, símbolos ou Tree passa por `crate::system`, que valida o escopo.
//! Single IA e Orquestrador são duas formas de usar inteligências; ambos usam as mesmas
//! capacidades do Sistema.

pub mod config;
pub mod llm;
pub mod orchestrator;
pub mod providers;
pub mod runtime;
pub mod single;
