# Process Hive — PID Namespace e Supervisão de Processos

**Estado:** integração do PID namespace com Process Manager implementada. O launcher prepara `CLONE_NEWPID`, cria o primeiro filho como PID 1 e esse init executa o PID Manager como supervisor/reaper. A montagem opcional de `/proc` ocorre no PID 1 após `pivot_root`. Há testes de visibilidade direta e um teste do caminho completo com rootfs; a validação efetiva depende de o host permitir namespaces e mounts.

## 1. Ideia

A **Colmeia de Processos** é o modelo de execução em que cada ambiente do Grifo Sandbox possui sua própria árvore de processos, isolada por um PID namespace Linux e supervisionada por um processo init interno.

O objetivo não é apenas ocultar PIDs do host. É dar a cada ambiente:
- uma visão própria dos processos;
- um ponto único de supervisão;
- recolhimento de processos órfãos e zumbis;
- encaminhamento controlado de sinais;
- encerramento coordenado da árvore;
- integração com limites de recursos e filesystem do ambiente.

O nome informal **colmeia** descreve um ambiente e seus processos cooperantes. Não implica que processos de ambientes diferentes compartilhem o mesmo namespace.

## 2. Modelo conceitual

Cada colmeia tem um processo init que aparece como PID 1 dentro daquele PID namespace. O programa solicitado é iniciado como filho do init, por exemplo:

```text
Host / Grifo Sandbox
└── launcher do ambiente (PID visível no host)
    └── PID namespace da Colmeia A
        └── PID 1 — init/reaper do Sandbox
            ├── PID 2 — processo principal da missão
            ├── PID 3 — ferramenta auxiliar
            └── PID 4 — subprocesso da ferramenta
```

Os números internos são ilustrativos. O host enxerga os processos com PIDs do namespace ancestral; a colmeia enxerga os PIDs locais. O processo que cria ou solicita um PID namespace não passa a fazer parte dele automaticamente.

Cada colmeia independente recebe seu próprio PID namespace. Namespaces PID podem ser aninhados; processos em um namespace ancestral podem ter visibilidade sobre descendentes, mas um namespace filho não enxerga processos do ancestral.

## 3. Responsabilidades do PID Manager

O módulo **PID Manager** está iniciado em `include/grifo_sandbox/pid_manager.h` e `src/runtime/pid_manager.c`. A API `gs_pid_manager_supervise()` inicia o workload como filho, instala handlers para sinais de término, ativa `PR_SET_CHILD_SUBREAPER`, recolhe filhos adotados e encerra o grupo de processos após a saída da missão. O `Namespace Manager` agora aceita `GS_NAMESPACE_PID`; `gs_namespace_enter()` prepara `CLONE_NEWPID`, e o `Process Manager` faz o `fork()` obrigatório depois dessa chamada. O filho resultante é o PID 1 e chama `gs_pid_manager_supervise()`. O processo launcher permanece no namespace ancestral e aguarda o resultado do init.

As responsabilidades completas do módulo são:

1. Criar ou solicitar a criação de um PID namespace.
2. Garantir que o primeiro processo criado dentro dele seja o init interno (PID 1).
3. Iniciar o comando da missão como filho do init, e não substituir o init com `execvp`.
4. Recolher filhos encerrados usando `waitpid()` e tratar processos órfãos reparentados ao PID 1.
5. Encaminhar sinais de encerramento do host para o processo principal e, conforme a política, para os demais processos da colmeia.
6. Encerrar processos remanescentes quando a missão terminar ou exceder o prazo.
7. Aguardar a saída dos filhos e registrar código de saída, sinal e motivo de encerramento.
8. Expor ao Process Manager um resultado claro, sem confundir o PID do launcher, o PID 1 interno e o PID do processo principal.

O init/reaper deve ser pequeno e previsível. Não deve executar lógica de IA, interpretar comandos ou assumir responsabilidades de gerenciamento de recursos.

## 4. Comportamento do init/reaper

O PID 1 tem responsabilidades especiais no Linux. Em particular, deve instalar handlers explícitos para os sinais que precisa encaminhar; não se deve presumir que os comportamentos padrão de sinais sejam iguais aos de um processo comum.

Ciclo de vida proposto:

1. Iniciar o processo principal da missão.
2. Registrar a relação entre o processo principal e seus descendentes.
3. Receber sinais do launcher externo.
4. Encaminhar o sinal apropriado ao processo principal e iniciar o encerramento dos demais processos conforme a política.
5. Recolher continuamente todos os filhos que terminarem, inclusive órfãos reparentados ao PID 1.
6. Aplicar um prazo de graça para encerramento.
7. Se ainda houver processos, executar a estratégia de término forçado configurada.
8. Recolher os filhos restantes e sair com um resultado que represente a missão.

O PID 1 deve evitar deadlocks entre espera por filhos, leitura de pipes e encaminhamento de sinais. A implementação deverá definir se usa um loop baseado em `waitpid()`, `signalfd()`/poll ou outra estratégia compatível com o runtime.

## 5. Relação com os módulos existentes

| Módulo | Responsabilidade na colmeia |
|---|---|
| Process Manager | API pública para iniciar a missão e receber seu resultado. |
| PID Manager | PID namespace, init/reaper, sinais e ciclo de vida da árvore. |
| Namespace Manager | Configuração e criação coordenada dos namespaces. |
| User Namespace Manager | Mapeamento UID/GID antes de liberar a execução. |
| Resource Manager | Associar o launcher ao cgroup; os descendentes herdam a associação. |
| Filesystem Manager | Preparar rootfs, mounts, `pivot_root` e `/proc` próprio. |
| Security Manager | Aplicar no processo de workload a política de capabilities e seccomp apropriada. |
| FD Manager | Garantir que descritores internos de controle não vazem para o workload. |

O PID Manager não deve duplicar as funções de timeout, captura de stdout/stderr ou limites de memória/CPU. Ele coordena a árvore; os módulos existentes continuam responsáveis por suas próprias áreas.

## 6. Sequência de inicialização proposta

A implementação precisa preservar os handshakes já existentes para cgroups e user namespaces. Uma sequência conceitual possível é:

1. O processo pai valida a configuração e abre/prepara os recursos necessários.
2. O launcher é criado e aguarda o handshake de associação ao cgroup.
3. O pai associa o launcher ao cgroup antes de liberar a execução; os descendentes herdam essa associação.
4. O fluxo de user namespace cria o namespace e o pai grava os mapas UID/GID antes de liberar o launcher.
5. O launcher prepara os namespaces restantes, incluindo mount namespace privado.
6. O launcher solicita um novo PID namespace com `GS_NAMESPACE_PID`. Como `unshare(CLONE_NEWPID)` só afeta filhos futuros, o Process Manager cria o próximo filho, que será o PID 1 nesse namespace.
7. O launcher ancestral aguarda o init e traduz seu status de saída para o processo monitorado pelo Process Manager.
8. O processo init interno já recebe o rootfs preparado pelo launcher; futuramente, a montagem de `/proc` deverá ocorrer dentro do PID e mount namespace corretos.
9. O init aplica a política de supervisão e inicia o workload como filho.
10. O init recolhe filhos e comunica ao launcher externo o resultado final.

Esta ordem é um desenho inicial, não uma especificação de implementação fechada. Em especial, a posição exata de `pivot_root`, montagem de `/proc`, configuração de user namespace e instalação de seccomp precisa ser validada com testes de integração. O código não deve liberar o workload antes de todos os handshakes e preparações obrigatórias terminarem.

## 7. Encerramento e contenção

O encerramento precisa considerar processos que criam seus próprios filhos, ignoram sinais ou deixam descendentes em execução.

Estratégia a implementar e testar:
- quando for PID 1, encaminhar primeiro um sinal de término a todos os processos visíveis no namespace; fora dele, limitar o sinal ao grupo dedicado;
- aguardar um período de graça;
- terminar os processos restantes;
- recolher todos os filhos no init;
- usar o cgroup como camada adicional de contenção e limpeza, quando disponível.

Em cgroups v2, `cgroup.kill` pode ser uma opção para encerrar todos os processos do grupo, mas sua disponibilidade deve ser detectada e seu uso documentado. Não substituir a supervisão PID por cgroups: são mecanismos complementares.

O launcher externo também precisa tratar a morte inesperada do init. O kernel encerra os demais processos pertencentes ao PID namespace quando o processo init desse namespace termina. Ainda assim, o Sandbox deve limpar o cgroup, pipes, descritores e estado externo.

## 8. `/proc` dentro da colmeia

Se o ambiente disponibilizar `/proc`, ele deverá ser montado dentro do mount namespace e depois da criação do PID namespace, para que a visão de processos corresponda ao namespace da colmeia. Um `/proc` herdado ou montado no momento errado pode mostrar uma visão inconsistente.

A montagem depende de mount namespace, permissões e preparação do rootfs. O comportamento deve ser configurável; não presumir que todo rootfs já contém ou precisa de `proc`.

## 9. Segurança e limites

- PID namespace não é, sozinho, uma sandbox completa.
- Namespaces compartilham o kernel do host.
- PID namespace não limita CPU, memória, I/O ou número de processos; cgroups e outros controles continuam necessários.
- O processo PID 1 precisa ser robusto: uma falha nele pode encerrar a colmeia inteira.
- O launcher e o init devem validar mensagens e estados do protocolo interno.
- Não confiar apenas em nomes de processos ou PIDs para autorização.
- A política de sinais não deve permitir que um cliente encerre processos de outra colmeia.
- Para workloads de alto risco, avaliar VM ou outra fronteira mais forte.

## 10. Plano de implementação

### Fase A — contrato e núcleo do supervisor
- [x] Definir contrato C11 inicial e estrutura de resultado do supervisor.
- [x] Implementar supervisor de workload, handlers de sinais e subreaper.
- [x] Integrar módulo e teste unitário ao Makefile.
- [ ] Definir protocolo launcher ↔ init e distinguir PIDs host/internos.
- [ ] Testar múltiplos filhos, órfãos, zumbis e saída inesperada do init.
- [ ] Integrar o supervisor ao Process Manager.

### Fase B — PID namespace
- [x] Preparar PID namespace e criar o primeiro filho como PID 1.
- [x] Integrar o init/reaper ao caminho do Process Manager.
- [x] Preservar o fluxo existente de associação ao cgroup e handshake de user namespace antes da criação do PID namespace.
- [x] Adicionar opção explícita para montar `/proc` depois da criação do PID 1, quando solicitada com filesystem rootfs.
- [x] Adicionar teste do caminho completo com dois rootfs, `pivot_root`, PID 1 e procfs concorrentes; execução privilegiada depende do host/CI.
- [x] Montar `/proc` no PID/mount namespace correto quando solicitado; validação privilegiada ainda pendente.

### Fase C — sinais e encerramento
- [ ] Encaminhar SIGTERM e outros sinais documentados.
- [ ] Implementar prazo de graça e término forçado.
- [ ] Limpar a árvore e o cgroup após timeout ou falha.
- [x] Testar término forçado de descendente que ignora SIGTERM após o prazo de graça.
- [x] Adicionar teste de integração para descendente que escapa do grupo com `setsid()` e ignora `SIGTERM`; execução depende de host que permita PID namespace.
- [x] Adicionar teste de integração de encerramento independente entre duas colmeias concorrentes; execução depende de host que permita PID namespaces.

### Fase D — integração completa
- [x] Encadear a preparação existente de Filesystem Manager, Security Manager e FD Manager antes de criar o init PID 1.
- [x] Integrar montagem opcional de `/proc` ao Filesystem Manager.
- [x] Adicionar teste de integração de visibilidade do procfs, com SKIP explícito quando o host não permitir namespaces/mounts.
- [x] Adicionar teste do caminho completo `gs_process_run_with_filesystem()` com rootfs temporários, `pivot_root`, PID namespace e procfs montado pelo PID 1.
- [ ] Validar em mais de uma distribuição/kernel.
- [ ] Atualizar documentação e roadmap com evidências reais.

## 11. Critérios para considerar implementado

O PID Manager só poderá ser marcado como concluído quando:
- a missão executar como descendente do init PID 1;
- o init recolher filhos normais e órfãos sem deixar zumbis;
- sinais e timeout encerrarem a árvore conforme a política;
- duas colmeias não enxergarem os processos internos uma da outra;
- o cgroup continuar contendo todos os descendentes;
- falhas de inicialização impedirem a execução do workload;
- testes de integração demonstrarem a visão correta de `/proc` quando habilitado.

**Resumo:** a Colmeia de Processos transforma o PID namespace em um ambiente supervisionado, e não apenas em uma opção de isolamento. O PID Manager já pode operar como supervisor/reaper do PID 1 quando `GS_NAMESPACE_PID` é solicitado pelo Process Manager. O próximo passo é fechar os detalhes de `/proc`, sinais e contenção, e provar isolamento entre colmeias com testes de integração. O Process Manager continuará sendo a porta de entrada para executar missões.


### Implementação inicial de procfs

O Filesystem Manager agora expõe `mount_proc`, desativado por padrão. Quando habilitado, o Process Manager cria `/proc` no rootfs durante a preparação, exige `GS_NAMESPACE_PID` e delega a montagem de procfs ao primeiro filho do PID namespace (PID 1), depois do pivot_root. A montagem usa `nosuid,nodev,noexec`. O comportamento está implementado, mas ainda precisa de teste de integração em host que permita criar PID e mount namespaces; não considerar a validação privilegiada concluída.


## Concorrência entre colmeias

O teste `test_process` inicia dois supervisores externos em paralelo. Cada um cria sua própria execução com `GS_NAMESPACE_PID`; o workload verifica que não está no PID 1 e permanece ativo por um curto intervalo, permitindo sobreposição real das duas sessões. Isso valida concorrência básica entre PID namespaces, mas ainda não comprova isolamento de visibilidade via procfs. Se o host/runner negar `unshare`, o teste é marcado como SKIP (código 125); o CI não transforma essa limitação do ambiente em aprovação de isolamento.

### Teste de identidade e visibilidade do procfs

O teste `test_process` inicia dois supervisores externos simultaneamente. Cada um cria um PID namespace e um mount namespace próprios. O PID 1 de cada colmeia recebe uma identidade de processo distinta via `PR_SET_NAME` e monta seu próprio procfs por `gs_filesystem_mount_proc()`.

Cada PID 1 percorre sua visão de `/proc` e confirma que:
- sua própria identidade aparece;
- a identidade exclusiva do PID 1 da outra colmeia não aparece;
- `/proc/1` e `/proc/self` estão disponíveis.

Isso testa diretamente a visibilidade de processos entre dois PID namespaces independentes, sem depender de comparar números de PID que podem coincidir em namespaces diferentes. O teste retorna SKIP (125) quando o host/kernel não permite criar namespaces ou montar procfs; um SKIP não é evidência de isolamento validado.

**Limite conhecido:** o teste exercita a API de montagem do procfs dentro de um PID 1 real, mas ainda não percorre o caminho completo `gs_process_run_with_filesystem()` com rootfs, `pivot_root` e mounts declarados. Essa integração continua pendente.


### Teste completo com rootfs e duas colmeias

O teste de integração completo cria dois rootfs temporários independentes e copia para cada um um pequeno helper estático. O helper estático é intencional: os bind mounts do Filesystem Manager permanecem `noexec` por padrão, portanto o teste não precisa enfraquecer essa política para executar um shell ou binário vindo de um mount.

Cada sessão chama `gs_process_run_with_filesystem()` com `GS_NAMESPACE_MOUNT | GS_NAMESPACE_PID` e `mount_proc = 1`. O caminho exercitado inclui a preparação do rootfs, `pivot_root`, criação do PID 1 interno, montagem de procfs pelo PID 1 e execução do helper como PID 2. O helper atribui uma identidade exclusiva ao próprio processo e percorre `/proc`, confirmando que sua identidade aparece e a identidade da outra sessão não aparece.

As duas sessões são iniciadas em paralelo, cada uma com seu próprio rootfs. O Makefile compila o helper com ligação estática e o fornece ao teste `test_process`.

**Interpretação:** o teste distingue sucesso de falhas de configuração e só usa o código 125 como SKIP para restrições de namespace/mount reportadas pelo caminho de execução. O resultado do CI precisa ser lido junto com as mensagens de SKIP: compilação e execução do teste não equivalem a prova de isolamento quando o host bloqueia as operações privilegiadas.


### Teste de encaminhamento de sinais e limpeza de descendentes

O teste `test_pid_manager` agora cria um supervisor em processo separado e inicia uma missão que mantém um processo descendente ativo em segundo plano. Depois que o descendente registra seu PID, o teste envia `SIGTERM` ao supervisor.

Critérios verificados:
- o supervisor recebe e registra `SIGTERM`;
- o sinal é encaminhado ao grupo de processos da missão;
- o processo descendente termina junto com a missão;
- o supervisor recolhe seus filhos;
- o resultado informa `interrupted = SIGTERM` e `descendants_reaped = 1`.

Este teste exercita o caminho de encaminhamento por grupo de processos fora de um PID namespace. Ele não substitui o teste privilegiado de encerramento de toda a árvore dentro de um PID namespace, especialmente para descendentes que escapem do grupo de processos. Essa validação continua pendente.


### Teste de término forçado após prazo de graça

O teste adicional cria um descendente que ignora explicitamente `SIGTERM`, registra seu PID e permanece ativo. O processo principal termina, iniciando o encerramento coordenado do grupo. O PID Manager deve aguardar o prazo configurado e aplicar `SIGKILL` aos processos remanescentes; em seguida, deve recolher os descendentes adotados.

O teste confirma que o descendente não existe mais após o retorno do supervisor e que a supervisão terminou dentro de um limite temporal amplo. Ele cobre resistência a `SIGTERM` dentro do grupo de processos, mas não cobre processos que escapem desse grupo com `setsid()`; esse caso exige a contenção pelo PID namespace e permanece pendente.


### Teste de descendente que escapa com setsid()

Foi adicionado um teste de integração que solicita um PID namespace real com `unshare(CLONE_NEWPID)`. Dentro dele, o processo PID 1 executa o PID Manager e inicia um helper. O helper cria um descendente que chama `setsid()`, instala um handler que ignora `SIGTERM` e sinaliza por um pipe que já escapou do grupo de processos.

O processo principal do helper termina. O PID 1 deve então iniciar o encerramento da colmeia usando a visão completa do PID namespace, aguardar o prazo de graça e aplicar `SIGKILL` ao descendente resistente. O pipe externo funciona como testemunha: se o descendente sobreviver tempo suficiente para escrever sua mensagem tardia, o teste falha.

Quando o host não permite `CLONE_NEWPID`, o caso é reportado como SKIP. Esse teste cobre a contenção de um descendente que escapou do grupo de processos, mas continua dentro do PID namespace. Não prova contenção de processos que escapem também do PID namespace (o que não é permitido por esse mecanismo).


### Teste de independência entre duas colmeias concorrentes

O teste de integração cria dois PID namespaces independentes no mesmo processo de teste. Cada namespace recebe seu próprio PID 1 e executa uma missão que anuncia prontidão por pipe, aguarda e depois emite um heartbeat.

O teste envia `SIGTERM` somente ao PID 1 da colmeia A e aguarda sua saída completa. Em seguida, exige receber o heartbeat da colmeia B e confirma que o PID 1 de B continua vivo. Só então encerra B separadamente.

Esse cenário verifica que o encerramento iniciado pelo PID 1 de A, inclusive o uso de `kill(-1, ...)` dentro do namespace, não alcança processos da colmeia B. Se o host negar a criação de qualquer um dos PID namespaces, o caso é reportado como SKIP e não conta como prova de isolamento em runtime.


## 12. Encerramento complementar por cgroup v2

O Resource Manager expõe `gs_resource_group_kill()`, que escreve `1` em `cgroup.kill` no cgroup associado ao objeto. Em kernels com suporte ao controle (Linux 5.14 ou posterior, sujeito à configuração do kernel) e com cgroup v2 delegado e gravável, o kernel encerra os processos pertencentes àquele cgroup, inclusive descendentes que tenham mudado de grupo de processos ou sessão.

A integração no Process Manager tenta essa operação durante o caminho de limpeza quando há um Resource Group associado. Se o controle não estiver disponível, a API retorna `GS_RESOURCE_ERROR_UNSUPPORTED` e o fluxo mantém a estratégia anterior baseada em sinais/grupo de processos. O cgroup deve ser exclusivo da missão: `cgroup.kill` encerra todos os processos daquele grupo, não apenas o PID principal.

Essa camada complementa, mas não substitui:
- PID namespace e o init/reaper;
- encaminhamento de sinais e prazo de graça;
- recolhimento de filhos pelo PID 1;
- limpeza de descritores, pipes e estado pelo launcher externo.

### Teste e evidência

O teste `test_resource` inclui um caso de integração condicional. Quando `GRIFO_TEST_CGROUP_ROOT` aponta para uma hierarquia cgroup v2 delegada e gravável, ele cria um grupo, inicia um filho bloqueado, associa o filho ao grupo e solicita `gs_resource_group_kill()`. Em seguida, verifica que o filho terminou por `SIGKILL` e remove o grupo. Sem a variável de ambiente, o caso informa SKIP.

O CI do commit `39658964c8de760bb79c952ec44924f55257997b` compilou a biblioteca com C11 estrito, mas a suíte parou ao compilar `test_resource.c`: faltava expor a declaração POSIX de `kill()`. A correção foi enviada no commit `a1a239e94666bfb4f5db2eb7caf4aa9e1ecbc205`. O workflow **Grifo Sandbox CI** desse commit concluiu com sucesso, incluindo compilação C11 estrita e execução da suíte. Isso confirma o comportamento dos testes executados nesse ambiente, mas não comprova o caminho condicional em cgroup delegado, que depende de `GRIFO_TEST_CGROUP_ROOT`.

## 13. Morte inesperada do PID 1

No Linux, a saída do processo que é PID 1 de um PID namespace provoca o encerramento dos demais processos daquele namespace pelo kernel. Isso é uma propriedade do kernel, não uma garantia fornecida pelo PID Manager. O launcher externo ainda precisa tratar o status de saída do init e limpar recursos fora do namespace, especialmente cgroup, pipes, descritores e diretórios temporários.

Foi adicionado a `test_pid_manager` um teste condicional de integração. Ele cria um PID namespace, inicia um processo descendente que anuncia prontidão e mantém aberto um pipe, e faz o PID 1 sair sem executar a rotina normal de supervisão. O processo externo aguarda a saída do PID 1 e verifica EOF no pipe: se o descendente sobrevivesse, manteria o descritor aberto e escreveria um byte tardio. Se o host negar `CLONE_NEWPID`, o caso informa SKIP.

Esse teste verifica a limpeza de processos pelo kernel após a saída do PID 1. Ele ainda não comprova a limpeza do cgroup, pipes adicionais, diretórios temporários ou demais recursos do launcher externo; essas responsabilidades precisam de testes próprios. O novo teste foi compilado e executado pelo workflow Grifo Sandbox CI do commit `44401a06f40d009d5af43e31b5291e6d4c8a0f18`. O caso reportou SKIP porque o runner negou a criação do PID namespace. Portanto, a implementação do teste está validada pela compilação e pela execução do restante da suíte, mas a propriedade do kernel ainda não foi exercitada nesse CI.

## 14. Ciclo de vida e confirmação de limpeza do cgroup

O Resource Manager agora oferece `gs_resource_group_wait_empty(group, timeout_ms)`, que consulta `cgroup.events` até o kernel informar `populated 0`. A função retorna `GS_RESOURCE_ERROR_TIMEOUT` quando o prazo termina e ainda existem processos no grupo. Com timeout zero, faz apenas uma verificação imediata.

Fluxo recomendado para uma colmeia associada a um Resource Group:

1. **Criar:** `gs_resource_group_create()` abre a hierarquia delegada e cria o cgroup exclusivo da missão.
2. **Configurar:** `gs_resource_group_set_limits()` aplica os limites antes de iniciar o workload.
3. **Iniciar:** `gs_process_run_in_group()` associa o launcher ao cgroup antes de liberar a execução do comando.
4. **Monitorar:** enquanto a chamada síncrona estiver em execução, outro supervisor/processo pode acompanhar métricas por `gs_resource_group_get_stats()`; após o retorno, as métricas acumuladas continuam disponíveis enquanto o grupo existir.
5. **Encerrar:** timeout/falha no Process Manager aciona a estratégia de encerramento disponível; `gs_resource_group_kill()` pode encerrar todos os processos do cgroup quando `cgroup.kill` estiver disponível.
6. **Confirmar:** `gs_resource_group_wait_empty()` exige que o kernel reporte `populated 0`. A saída do processo principal, isoladamente, não substitui essa confirmação.
7. **Liberar:** `gs_resource_group_destroy()` remove o cgroup e fecha os descritores mantidos pelo Resource Manager.

O Resource Group continua pertencendo ao chamador; o Process Manager não o destrói automaticamente. Se a confirmação de vazio expirar, não se deve tratar a colmeia como limpa nem liberar o recurso à força: o chamador precisa investigar e decidir a estratégia de encerramento.

O teste condicional de Resource Manager verifica os estados ocupado/vazio após a associação e o encerramento, e o teste de isolamento verifica que matar a colmeia A não encerra o processo da colmeia B. Esses cenários só exercitam o caminho real de cgroup quando `GRIFO_TEST_CGROUP_ROOT` aponta para uma hierarquia delegada adequada.

## 15. Matriz de validação pendente

| Cenário | Estado documental |
|---|---|
| Compilação C11 estrita da biblioteca | Passou no CI do commit `3965896` |
| Suíte completa após correção de `kill()` | Passou no workflow Grifo Sandbox CI do commit `a1a239e` |
| `cgroup.kill` em cgroup v2 delegado | Teste condicional implementado; execução positiva pendente |
| Morte inesperada do PID 1 | Teste compilado e executado; SKIP no CI por bloqueio de PID namespace; execução positiva pendente |
| Duas colmeias com cgroups distintos | Teste condicional implementado; execução positiva depende de cgroup v2 delegado com `cgroup.kill` |
| Execução privilegiada de namespaces/mounts | Depende de host que permita as operações; SKIP não é prova positiva |
