# Execution Control

**Estado:** controles iniciais implementados na API do Process Manager; validação de compilação e execução pendente.

## Objetivo

Aplicar limites básicos à execução de um processo sem confundir esses controles com isolamento de contêiner. O Execution Control faz parte do contrato atual do Process Manager; ainda não é um runtime de contêiner independente.

## Configuração

A estrutura `gs_process_spec_t` oferece:

| Campo | Significado |
|---|---|
| `timeout_ms` | Tempo máximo em milissegundos. Zero desativa o timeout. |
| `max_output_bytes` | Máximo capturado por fluxo (stdout e stderr, separadamente). Zero desativa o limite. |

## Resultado

A estrutura `gs_process_result_t` informa:

- `timed_out`: execução encerrada por expiração do prazo.
- `output_truncated`: pelo menos um fluxo excedeu o limite; os bytes excedentes foram descartados.
- `exit_code` e `term_signal`: resultado observado do processo principal.

O limite é por fluxo, não um orçamento combinado. Os pipes continuam sendo drenados depois do limite para evitar bloquear o processo apenas porque a aplicação produziu muita saída.

## Encerramento

Cada execução tenta criar um grupo de processos próprio. Ao expirar o prazo, o Process Manager envia SIGKILL ao grupo. Isso melhora a limpeza de processos descendentes que permanecem no mesmo grupo.

Grupos de processos POSIX não são uma fronteira de segurança. Um descendente pode criar outro grupo ou sessão e escapar desse mecanismo. Também não há garantia de limite de CPU ou memória: timeout controla duração observada, não contabiliza recursos.

## Limitações

Este recurso **não transforma o Process Manager em sandbox seguro**. O processo ainda herda a identidade, permissões, ambiente e visão do filesystem do hospedeiro. Não há namespaces, cgroups, seccomp, filesystem isolado ou política de rede.

Não executar código não confiável com base apenas nesses controles.

## Testes previstos

A suíte inclui cenários para execução normal, captura dos dois fluxos, código de saída não zero, truncamento e timeout, inclusive com o processo fechando stdout/stderr antes de terminar. A implementação dos testes não prova que eles foram compilados ou executados. A validação permanece pendente até registrar a saída real de `make test` em Linux.
