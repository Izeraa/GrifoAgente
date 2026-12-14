# Resource Manager

**Estado:** primeira implementação Linux/cgroups v2; integração com o Process Manager e validação em ambiente delegado pendentes.

## Responsabilidade

Gerenciar um cgroup filho dentro de uma hierarquia cgroups v2 que já tenha sido delegada ao processo do Sandbox. O módulo não monta cgroups, não altera a hierarquia global e não tenta obter privilégios automaticamente.

## API

Interface pública: `include/grifo_sandbox/resource.h`.

- `gs_resource_group_create(root_path, name, group)`: verifica a presença de `cgroup.controllers` no diretório raiz, cria um subgrupo e mantém descritores abertos.
- `gs_resource_group_set_limits`: configura `memory.max` e `cpu.max`.
- `gs_resource_group_attach`: escreve o PID em `cgroup.procs`.
- `gs_resource_group_get_stats`: lê `memory.current`, `cpu.stat` e contadores OOM de `memory.events`.
- `gs_resource_group_destroy`: tenta remover o grupo. O kernel rejeita a remoção se ainda houver processos ou subgrupos.

### Limites

- `memory_max_bytes = 0`: memória sem limite explícito.
- `cpu_quota_us = 0`: quota de CPU ilimitada.
- `cpu_period_us = 0`: período padrão de 100000 microssegundos.
- O período de CPU aceito pela API fica entre 1000 e 1000000 microssegundos.
- Métrica de CPU é tempo acumulado em microssegundos, não percentual instantâneo.

## Delegação e permissões

O caminho raiz precisa ser um diretório cgroups v2 delegado, com controladores de memória e CPU habilitados para a hierarquia e permissões de escrita nos arquivos de controle. A existência de `cgroup.controllers` confirma cgroups v2, mas não garante que os controladores estejam habilitados ou que o processo tenha permissão para todos os arquivos.

O módulo usa operações relativas a descritores de diretório e rejeita nomes com barras ou componentes de caminho. A configuração de limites pode falhar parcialmente: se `memory.max` for aplicado e `cpu.max` falhar, o primeiro valor não é revertido automaticamente. O chamador deve tratar erro como configuração incompleta.

## Limitações atuais

- Ainda não cria nem configura uma hierarquia delegada.
- Ainda não integra o PID do Process Manager automaticamente.
- O processo pode começar a executar antes de ser anexado ao cgroup; portanto, esta API isolada não garante que toda a execução fique contabilizada sob os limites desde o primeiro instante.
- Não há limite de I/O, pids.max, swap ou política de dispositivos.
- Não é, isoladamente, uma fronteira de segurança.

Não executar workloads não confiáveis até que a criação do processo seja coordenada com a associação ao cgroup antes de `exec`, e até que o isolamento de filesystem, namespaces, privilégios e seccomp seja implementado e validado.

## Testes

Os testes atuais cobrem validação de argumentos sem exigir privilégios administrativos. Testes de integração precisam de um cgroup v2 delegado com controladores habilitados e devem verificar limites, métricas, associação de processos e remoção.
