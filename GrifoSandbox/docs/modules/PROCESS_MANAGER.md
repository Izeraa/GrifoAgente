# Process Manager

**Estado:** implementação inicial POSIX/Linux.

## Responsabilidade

Executar um processo filho em um grupo de processos próprio, capturar separadamente stdout e stderr e informar o resultado da execução.

## Contrato

A interface pública está em `include/grifo_sandbox/process.h`.

- Recebe vetor de argumentos terminado em NULL.
- Usa `execvp` para iniciar o executável diretamente; não invoca shell implicitamente.
- Permite diretório de trabalho opcional.
- A chamada é síncrona.
- `timeout_ms = 0` significa sem timeout.
- `max_output_bytes = 0` significa sem limite; quando definido, o limite é aplicado separadamente a stdout e stderr.
- Quando a saída excede o limite, os bytes excedentes são descartados, os pipes continuam sendo drenados e `output_truncated` é marcado.
- Quando o timeout expira, o grupo de processos recebe SIGKILL e `timed_out` é marcado.
- O chamador libera os buffers com `gs_process_result_free`.

## Limitações de segurança

Este módulo **não é um sandbox seguro**. O processo ainda herda usuário, permissões, ambiente e visão do sistema do processo pai. Não há isolamento de filesystem, namespaces, cgroups, seccomp, limites de memória/CPU ou política de rede.

O grupo de processos ajuda a encerrar processos descendentes pertencentes ao grupo, mas não é uma fronteira de segurança: um descendente pode criar outro grupo/sessão. O timeout também pode ser acionado enquanto descendentes mantêm stdout/stderr abertos.

Não executar código não confiável com esta API antes de implementar e validar as camadas de isolamento.

O teste usa `/bin/sh` para produzir stdout, stderr, saída grande e um processo com duração controlada; a API não usa shell automaticamente.

## Testes

`make test` executa os testes do Core e do Process Manager. Os testes cobrem execução normal, captura dos dois fluxos, código de saída, truncamento e timeout. A presença dos testes não comprova sua execução em todos os sistemas ou configurações.
