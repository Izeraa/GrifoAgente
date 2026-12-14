# Filesystem Manager

**Estado:** [ PARCIAL ] — contrato C11, validação lexical e abertura do diretório rootfs por descritores implementados. Nenhuma montagem, troca de raiz ou isolamento efetivo é executado.

## Modelo de armazenamento

O Sandbox usará diretórios reais para rootfs, sessões, temporários e volumes persistentes. O SQLite guardará metadados, configurações, estado, pilha LIFO e auditoria; não substituirá o filesystem.

Os caminhos serão configuráveis. Uma instalação poderá manter os dados operacionais em uma pasta própria do Grifo Sandbox, sem versionar imagens rootfs grandes no Git. O rootfs será preparado explicitamente; nenhuma distribuição será baixada ou instalada implicitamente.

## Responsabilidade

O Filesystem Manager valida e abre a raiz do ambiente, prepara destinos, aplica mounts controlados, troca a raiz do processo e limpa operações parciais. Não executa comandos nem administra cgroups.

## Contrato atual

Header: `include/grifo_sandbox/filesystem.h`
Implementação: `src/runtime/filesystem.c`

`gs_filesystem_config_validate()` valida o plano declarativo sem tocar no filesystem: rootfs absoluto diferente de `/`, diretório de trabalho e destinos relativos, origem absoluta para bind, tmpfs com limite, flags conhecidas e ausência de destinos duplicados.

`gs_filesystem_root_open(rootfs_path, &root)` abre um diretório existente caminhando cada componente a partir de `/` com `openat()`, `O_PATH`, `O_DIRECTORY` e `O_NOFOLLOW`. Symlinks em componentes intermediários ou no final não são seguidos. O descritor final mantém a referência ao diretório aberto.

O objeto deve ser inicializado com `GS_FILESYSTEM_ROOT_INIT` e liberado com `gs_filesystem_root_close()`. O chamador deve fechar o handle antes de reutilizá-lo.

Essa abertura segura não monta nada, não muda a raiz do processo, não esconde arquivos do host e não fornece isolamento. Também não impede que outro processo autorizado modifique o conteúdo do diretório.

## Próxima sequência

1. [x] Contrato C11 e validação lexical.
2. [x] Abertura do rootfs por descritores, sem seguir symlinks no caminho.
3. [ ] Resolver origens e destinos por descritores; criar destinos sem symlink traversal.
4. [ ] Bind mounts read-only e tmpfs com limites.
5. [ ] `pivot_root`, desmontagem da raiz antiga e rollback.
6. [ ] Integração com Process Manager e Resource Manager.
7. [ ] Redução de capabilities e seccomp antes do comando do cliente.
8. [ ] Testes de symlink, mount escape, falha parcial e acesso ao host.

## Segurança e limites

A preparação deve manter o filho bloqueado até concluir todas as etapas. Em qualquer falha, o comando do cliente não inicia; mounts são desmontados em ordem inversa e o processo/namespace é descartado se a limpeza falhar. Volumes persistentes e rootfs de origem nunca podem ser removidos pela limpeza da sessão.

Até que mounts, troca de raiz, redução de privilégios e seccomp sejam implementados e testados, o Grifo Sandbox não deve afirmar que possui filesystem isolado nem executar código não confiável. Para workloads de alto risco, avaliar execução em VM.