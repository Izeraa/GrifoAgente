//! Modo Colmeia: ambiente visual para organizar células de trabalho e a colaboração entre IAs.
//!
//! Conceito (docs/verdades/COLMEIA.md):
//! - **Colmeia** (`colmeia_ambientes`): ambiente que reúne células, redes e conexões.
//! - **Célula**: unidade de trabalho com identidade e contexto próprios. Não é uma IA; pode usar
//!   uma, várias ou nenhuma IA ao mesmo tempo (`colmeia_celula_ias`).
//! - **Função**: o que a célula faz (texto livre; as mudanças ficam em `colmeia_celula_funcoes`).
//! - **Rede**: conjunto lógico de células. Uma célula pode estar em várias redes sem duplicação.
//! - **Conexão**: relação tipada e direcionada entre duas células
//!   (`recebe`, `envia`, `depende_de`, `revisa`, `colabora_com`).
//!
//! Princípios que o código faz valer (e os testes provam):
//! 1. **Posição na tela não é lógica.** x/y/tamanho/cor vivem em `colmeia_celula_layout`, tabela
//!    separada; arrastar uma célula nunca toca em conexões, redes ou IAs.
//! 2. **Conexão não compartilha contexto por padrão.** Toda conexão nasce com `compartilha='nada'`.
//!    Só circula o que o usuário liberou (mensagem, resumo, artefato, resultado, referência ou
//!    seleção) e cada envio fica registrado em `colmeia_compartilhamentos`.
//! 3. **A Colmeia não executa IAs.** Quem seleciona, delega e executa continua sendo o
//!    Orquestrador. Este módulo só guarda e organiza; não chama provedores nem o Tree.
//!
//! Um único banco (`Database/colmeia.sqlite3`) guarda todas as Colmeias; o módulo é dono dele.

pub mod routes;
pub mod store;

pub use store::initialize;
