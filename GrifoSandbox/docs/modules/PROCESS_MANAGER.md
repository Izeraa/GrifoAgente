# Process Manager

**Estado:** implementação inicial POSIX/Linux.

## Responsabilidade
Executar um processo filho, capturar separadamente stdout e stderr e informar código de saída ou sinal.

## Contrato
A interface pública está em `include/grifo_sandbox/process.h`.
- Recebe vetor de argumentos terminado em NULL.
- Usa execvp para iniciar o executável diretamente; não invoca shell implicitamente.
- Permite diretório de trabalho opcional.
- A chamada é síncrona.
- O chamador libera os buffers com gs_process_result_free.

## Limitações de segurança
Este módulo **não é um sandbox**. O processo herda usuário, permissões, ambiente e visão do sistema do processo pai. Ainda não há timeout, limite de memória/CPU, limite de tamanho de saída, isolamento de filesystem, namespaces, cgroups, seccomp ou limpeza garantida de toda a árvore de processos descendentes. Não executar código não confiável com esta API antes de implementar e validar as camadas de isolamento.

O teste usa /bin/sh apenas para produzir stdout, stderr e um código de saída não zero previsível; a API não usa shell automaticamente.

## Testes
make test executa os testes do Core e do Process Manager. A presença dos testes não comprova sua execução em todos os sistemas ou configurações.
