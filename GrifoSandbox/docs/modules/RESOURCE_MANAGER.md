# Resource Manager

**Estado:** primeira implementação Linux/cgroups v2; integração com o Process Manager disponível; validação em ambiente delegado pendente.

## Responsabilidade

Gerenciar um cgroup filho dentro de uma hierarquia cgroups v2 que já tenha sido delegada ao processo do Sandbox. O módulo não monta cgroups, não altera a hierarquia global e não tenta obter privilégios automaticamente.

## API

Interface pública: `include/grifo_sandbox/resource.h`.

- `gs_resource_group_create(root_path, name, group)`: verifica a presença de `cgroup.controllers` no diretório raiz, cria um subgrupo e mantém descritores abertos.
- `gs_resource_group_set_limits`: configura `memory.max` e `cpu.max`.
- `gs_resource_group_attach`: associa manualmente um PID em `cgroup.procs`.
- `gs_resource_group_kill`: solicita ao kernel o encerramento de todos os processos do grupo por `cgroup.kill` (Linux 5.14+). Retorna `GS_RESOURCE_ERROR_UNSUPPORTED` se o arquivo/controle não estiver disponível; o chamador deve então usar a estratégia de encerramento por PID namespace/grupo de processos.
- `gs_resource_group_get_stats`: lê `memory.current`, `cpu.stat` e contadores OOM de `memory.events`.
- `gs_resource_group_wait_empty`: aguarda `cgroup.events` informar `populated 0`; retorna `GS_RESOURCE_ERROR_TIMEOUT` se o prazo acabar com processos ainda presentes.
- `gs_resource_group_destroy`: tenta remover o grupo. O kernel rejeita a remoção se ainda houver processos ou subgrupos.

## Integração com Process Manager

Para iniciar um comando já associado ao cgroup, o cliente deve:

1. Criar o Resource Group.
2. Aplicar os limites com `gs_resource_group_set_limits`.
3. Executar com `gs_process_run_in_group`.
4. Monitorar o workload com `gs_resource_group_get_stats` enquanto ele estiver ativo.
5. Após o encerramento, confirmar `populated 0` com `gs_resource_group_wait_empty`.
6. Só então liberar o grupo com `gs_resource_group_destroy`.

A função integrada cria um filho bloqueado, associa o PID em `cgroup.procs` e só depois libera a chamada a `execvp`. Em caso de falha na associação, o comando não é executado. Durante timeout ou falha de supervisão, o Process Manager tenta `cgroup.kill` para encerrar também descendentes que escaparam do grupo de processos; se o controle não estiver disponível, mantém o encerramento tradicional do grupo. O grupo continua sob responsabilidade do chamador.

## Limites

- `memory_max_bytes = 0`: memória sem limite explícito.
- `cpu_quota_us = 0`: quota de CPU ilimitada.
- `cpu_period_us = 0`: período padrão de 100000 microssegundos.
- O período de CPU aceito pela API fica entre 1000 e 1000000 microssegundos.
- Métrica de CPU é tempo acumulado em microssegundos, não percentual instantâneo.

## Delegação e permissões

O caminho raiz precisa ser um diretório cgroups v2 delegado, com controladores de memória e CPU habilitados para a hierarquia e permissões de escrita nos arquivos de controle. A existência de `cgroup.controllers` confirma cgroups v2, mas não garante que os controladores estejam habilitados ou que o processo tenha permissão para todos os arquivos.

O módulo usa operações relativas a descritores de diretório e rejeita nomes com barras ou componentes de caminho. A configuração de limites pode falhar parcialmente: se `memory.max` for aplicado e `cpu.max` falhar, o primeiro valor não é revertido automaticamente. O chamador deve tratar erro como configuração incompleta.

## Encerramento em massa

`cgroup.kill` é uma camada complementar ao PID Manager. O kernel encerra todos os processos do cgroup e seus descendentes, inclusive processos que mudaram de grupo de processos ou sessão. A operação é restrita ao descritor do cgroup específico, evitando sinalização global. A API não faz fallback silencioso: quando o controle não existe ou não é suportado, informa `GS_RESOURCE_ERROR_UNSUPPORTED` para que o chamador aplique a estratégia de PID namespace. A hierarquia deve estar delegada e o processo precisa ter permissão de escrita no arquivo.

## Limitações atuais

- Ainda não cria nem configura uma hierarquia delegada.
- Não há limite de I/O, `pids.max`, swap ou política de dispositivos.
- A associação prévia ao `exec` está implementada na API integrada, mas precisa de teste de integração em cgroup v2 delegado.
- Não é, isoladamente, uma fronteira de segurança.

Ainda faltam isolamento de filesystem, namespaces, redução de privilégios e seccomp. Não executar workloads não confiáveis até que essas camadas sejam implementadas e validadas.

## Testes

Os testes unitários cobrem validação de argumentos sem exigir privilégios administrativos. Os testes de integração são ativados quando `GRIFO_TEST_CGROUP_ROOT` aponta para um diretório cgroup v2 delegado e gravável. O teste básico cria um grupo, move um processo bloqueado para ele, solicita a morte em massa e confirma `SIGKILL`. O teste de isolamento cria dois grupos independentes, associa um processo responsivo a cada um, encerra o grupo A com `cgroup.kill` e exige que o processo do grupo B continue respondendo a uma mensagem de verificação. Se `cgroup.kill` não estiver disponível, o teste de isolamento informa SKIP, pois matar A por sinal não provaria o isolamento da operação cgroup. Sem a variável de ambiente, ambos informam SKIP. Os testes condicionais também verificam que um grupo ocupado não é declarado vazio, que a morte do workload leva a `populated 0` e que cada grupo pode ser removido depois da confirmação. A validação de limites, métricas, associação prévia ao exec e remoção exige um cgroup v2 delegado.
