# Filesystem Manager

**Estado:** [ PARCIAL ] — contrato C11, validação lexical, abertura do rootfs por descritores e resolução/criação segura de diretórios por descritores implementados. Nenhuma montagem, troca de raiz ou isolamento efetivo é executado.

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

Os caminhos relativos aceitos não podem conter componentes vazios, `.` ou `..`. A implementação atual trata destinos e origens de bind como diretórios; bind de arquivos ainda não é suportado.

## Limites de segurança

A resolução por descritores evita seguir symlinks nos componentes percorridos e mantém referência aos diretórios abertos. Isso reduz traversal e substituição de caminho por symlink, mas ainda não implementa uma operação de mount. Também não oferece uma transação completa contra renomeações concorrentes feitas por processos com permissão para modificar a árvore. O diretório de sessão deve ser privado ao Sandbox durante a preparação.

Abrir uma origem ou destino por descritor não monta nada, não muda a raiz do processo, não esconde arquivos do host e não fornece isolamento. Não executar código não confiável com base apenas nessas APIs.

## Próxima sequência

1. [x] Contrato C11 e validação lexical.
2. [x] Abertura do rootfs por descritores, sem seguir symlinks no caminho.
3. [x] Resolver/criar diretórios relativos à raiz e abrir origens bind por descritores.
4. [ ] Bind mounts read-only e tmpfs com limites.
5. [ ] `pivot_root`, desmontagem da raiz antiga e rollback.
6. [ ] Integração com Process Manager e Resource Manager; manter o filho bloqueado durante toda a preparação.
7. [ ] Redução de capabilities e seccomp antes do comando do cliente.
8. [ ] Testes de symlink, mount escape, falha parcial e acesso ao host.

## Segurança e limites gerais

A preparação futura deve manter o filho bloqueado até concluir todas as etapas. Em qualquer falha, o comando do cliente não inicia; mounts são desmontados em ordem inversa e o processo/namespace é descartado se a limpeza falhar. Volumes persistentes e rootfs de origem nunca podem ser removidos pela limpeza da sessão.

Até que mounts, troca de raiz, redução de privilégios e seccomp sejam implementados e testados, o Grifo Sandbox não deve afirmar que possui filesystem isolado nem executar código não confiável. Para workloads de alto risco, avaliar execução em VM.
