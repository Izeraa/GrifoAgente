# Filesystem Manager

**Estado:** [ PARCIAL ] — bind mounts e tmpfs possuem implementação transacional inicial; o Process Manager agora prepara o plano no filho, após user/mount namespace e antes de exec. Agora há uma primeira implementação de `pivot_root` e desmontagem da raiz antiga; testes privilegiados de isolamento ainda estão pendentes.

## Modelo de armazenamento

O Sandbox usará diretórios reais para rootfs, sessões, temporários e volumes persistentes. O SQLite guardará metadados, configurações, estado, pilha LIFO e auditoria; não substituirá o filesystem.

Os caminhos serão configuráveis. Uma instalação poderá manter os dados operacionais em uma pasta própria do Grifo Sandbox, sem versionar imagens rootfs grandes no Git. O rootfs será preparado explicitamente; nenhuma distribuição será baixada ou instalada implicitamente.

## Responsabilidade

O Filesystem Manager valida e abre a raiz do ambiente, prepara destinos, mantém referências seguras a origens de bind mount, aplica mounts controlados, troca a raiz do processo e limpa operações parciais. Não executa comandos nem administra cgroups.

## Contrato implementado

Header: `include/grifo_sandbox/filesystem.h`
Implementação: `src/runtime/filesystem.c`

- `gs_filesystem_config_validate()` valida o plano declarativo sem tocar no filesystem: rootfs absoluto diferente de `/`, diretório de trabalho e destinos relativos, origem absoluta para bind, tmpfs com limite, flags conhecidas e ausência de destinos duplicados.
- `gs_filesystem_root_open()` abre um diretório existente caminhando cada componente a partir de `/` com `openat()`, `O_PATH`, `O_DIRECTORY` e `O_NOFOLLOW`.
- `gs_filesystem_root_open_directory()` resolve caminho relativo à raiz por descritores. Pode criar componentes ausentes com `mkdirat()`; cada componente é reaberto com `O_NOFOLLOW | O_DIRECTORY`.
- `gs_filesystem_open_bind_source()` abre uma origem absoluta de bind mount como diretório por descritores, rejeitando symlinks em qualquer componente.
- Os descritores retornados por `root_open_directory` e `open_bind_source` pertencem ao chamador e devem ser fechados com `close()`.
- `gs_filesystem_apply_mounts()` aplica bind mounts e tmpfs a partir de descritores expostos por `/proc/self/fd/N`; exige mount namespace já criado e tornado privado, além de `/proc/self/fd` utilizável.
- `gs_filesystem_prepare_pivot_root()` reserva `.grifo-oldroot` no rootfs antes do fork; falha se o nome já existir. O pai tenta remover o diretório reservado após a saída do filho.
- `gs_filesystem_pivot_root()` faz bind recursivo do rootfs sobre si mesmo, entra novamente pelo caminho configurado, executa `pivot_root`, muda para `/`, desmonta a raiz antiga com `MNT_DETACH` e remove o diretório reservado.
- `gs_process_run_with_filesystem()` integra a preparação ao ciclo do filho: o pai abre/pina rootfs e cria os pontos de montagem e diretório de trabalho; o filho aguarda os handshakes de cgroup/user namespace, entra no mount namespace privado, aplica os mounts, troca a raiz com `pivot_root`, muda para o diretório de trabalho relativo e só então chama `execvp()`.
- O parâmetro `spec->working_directory` deve ser NULL nessa API; use `filesystem->working_directory`, relativo ao rootfs. A raiz efetiva do processo passa a ser o rootfs após o pivot. O grupo cgroup e o user namespace são opcionais; o mount namespace é obrigatório.
- Bind mounts são read-only por padrão; a opção explícita READ_WRITE habilita escrita. Ambos recebem `nosuid,nodev,noexec`. O tmpfs usa `size=` e modo `0700`, também com `nosuid,nodev,noexec`.
- `gs_filesystem_mount_state_t` mantém descritores dos destinos montados. `gs_filesystem_unmount_all()` desmonta em ordem inversa. Se uma etapa falha durante a aplicação, a função tenta rollback e retorna erro; o chamador deve descartar o processo/namespace mesmo se o rollback falhar.

Os caminhos relativos aceitos não podem conter componentes vazios, `.` ou `..`. A implementação atual trata destinos e origens de bind como diretórios; bind de arquivos ainda não é suportado.

## Limites de segurança

A resolução por descritores evita seguir symlinks nos componentes percorridos e mantém referência aos diretórios abertos. Isso reduz traversal e substituição de caminho por symlink, mas ainda não implementa uma operação de mount. Também não oferece uma transação completa contra renomeações concorrentes feitas por processos com permissão para modificar a árvore. O diretório de sessão deve ser privado ao Sandbox durante a preparação.

A aplicação dos mounts e a troca de raiz dependem de um mount namespace privado. A troca usa novamente o caminho `rootfs_path` depois do bind recursivo; o diretório de sessão e seus ancestrais precisam permanecer protegidos contra renomeações concorrentes durante a preparação. A API usa `/proc/self/fd` para endereçar os diretórios já abertos; se procfs não estiver disponível ou as permissões do kernel não permitirem montar, a operação falha. A implementação ainda não troca a raiz do processo nem esconde automaticamente o restante do host. Não executar código não confiável com base apenas nessas APIs.

## Próxima sequência

1. [x] Contrato C11 e validação lexical.
2. [x] Abertura do rootfs por descritores, sem seguir symlinks no caminho.
3. [x] Resolver/criar diretórios relativos à raiz e abrir origens bind por descritores.
4. [x] Bind mounts read-only por padrão (read-write explícito) e tmpfs com limite, nosuid, nodev e noexec; rollback em falhas de aplicação.
5. [x] Implementação inicial de `pivot_root`, desmontagem da raiz antiga e remoção de `.grifo-oldroot`.
6. [x] Integração inicial com Process Manager: manter o filho bloqueado até cgroup e mapeamento UID/GID; preparar mounts e cwd no filho antes de exec.
7. [ ] Testes privilegiados de pivot, falha parcial, mount escape e acesso ao host; validar limpeza após encerramento abrupto.
8. [ ] Redução de capabilities e seccomp antes do comando do cliente.
9. [ ] Testes privilegiados de bind/tmpfs, symlink, mount escape, falha parcial e acesso ao host.

## Segurança e limites gerais

A preparação futura deve manter o filho bloqueado até concluir todas as etapas. Em qualquer falha, o comando do cliente não inicia; mounts são desmontados em ordem inversa e o processo/namespace é descartado se a limpeza falhar. Volumes persistentes e rootfs de origem nunca podem ser removidos pela limpeza da sessão.

Até que mounts, troca de raiz, redução de privilégios e seccomp sejam implementados e testados, o Grifo Sandbox não deve afirmar que possui filesystem isolado nem executar código não confiável. Para workloads de alto risco, avaliar execução em VM.


## Procfs por colmeia

A opção `mount_proc` é desativada por padrão e exige `GS_NAMESPACE_PID`. O diretório `/proc` é preparado no rootfs e montado pelo PID 1 depois de `pivot_root`, de modo que a visão de processos pertença ao PID namespace da colmeia. A montagem usa `nosuid,nodev,noexec`.

Quando `mount_proc` está ativo, o validador rejeita diretório de trabalho e destinos de mount iguais a `proc` ou abaixo dele. Isso evita mounts ocultos pelo procfs e cwd apontando para a árvore subjacente.

A configuração `mount_proc` (desativada por padrão) solicita a montagem de procfs em `/proc`. A API de execução com filesystem prepara o diretório no rootfs antes do pivot; depois que o launcher cria o PID namespace e faz fork do init, o próprio PID 1 monta procfs. Isso garante que a visão de processos seja associada ao PID namespace da colmeia. A opção exige `GS_NAMESPACE_PID`; sem ela, a chamada é rejeitada antes de iniciar o workload. A montagem usa `nosuid,nodev,noexec`. A operação ainda depende das permissões de montagem do kernel e deve ser validada em hosts com namespaces habilitados.
