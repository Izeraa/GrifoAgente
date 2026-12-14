# FD Manager

**Estado:** implementação inicial integrada ao Process Manager; teste automatizado de não-herança incluído.

## Responsabilidade

Impedir que o programa iniciado por `execvp` receba descritores abertos do processo hospedeiro que não fazem parte de sua interface padrão.

## API

A interface está em `include/grifo_sandbox/fd_manager.h`:

- `gs_fd_close_from(first_fd)`: fecha todos os descritores abertos cujo número seja maior ou igual a `first_fd`.
- `gs_fd_status_string(status)`: converte o estado em texto.

Valores negativos são rejeitados. A operação atua somente no processo chamador.

## Estratégia

1. O Process Manager conclui os handshakes de cgroup e user namespace.
2. O filho entra nos namespaces e prepara filesystem/rootfs.
3. Os pipes de captura são duplicados para stdout e stderr.
4. Os descritores internos que já não são necessários são fechados.
5. `gs_fd_close_from(3)` remove todos os descritores restantes acima de stdin, stdout e stderr.
6. Se a limpeza falhar, o filho termina sem executar o comando.

No Linux, a implementação tenta `close_range(3, UINT_MAX, 0)`. Se a syscall não estiver disponível ou estiver bloqueada, usa um loop limitado por `RLIMIT_NOFILE` (ou `_SC_OPEN_MAX` quando o limite é infinito). Erros inesperados fazem a operação falhar.

## Limites e segurança

- Os descritores 0, 1 e 2 são preservados.
- O fechamento ocorre no filho; os descritores do pai permanecem intactos.
- A limpeza é feita imediatamente antes de `execvp`, portanto não remove descritores enquanto os handshakes e a preparação do Sandbox ainda precisam deles.
- `O_CLOEXEC` continua recomendado em todo descritor interno, como defesa adicional.
- A etapa não controla permissões de arquivos, não impede acesso por caminhos e não substitui namespaces, capabilities ou seccomp.
- O fallback percorre o intervalo de descritores permitido pelo limite do processo; em ambientes com limites extremamente altos pode ser menos eficiente que `close_range`.

## Testes

O teste do Process Manager abre `/dev/null` no pai, remove `FD_CLOEXEC` deliberadamente e executa um shell que verifica a ausência do descritor em `/proc/self/fd`. O teste confirma a limpeza na fronteira de exec. Não é um teste de isolamento privilegiado.
