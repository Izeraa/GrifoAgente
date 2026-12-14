# Filesystem Manager

**Estado:** [ PARCIAL ] — contrato C11 e validação lexical do plano implementados. Nenhuma montagem, resolução segura de symlinks ou troca de root filesystem é executada ainda.

## 1. Responsabilidade

O Filesystem Manager será responsável por preparar e aplicar a visão de arquivos apresentada a um processo do Sandbox. Ele deverá separar:

1. validação e preparação do diretório raiz do ambiente (rootfs);
2. definição declarativa dos mounts permitidos;
3. aplicação dos mounts dentro de um mount namespace privado;
4. troca da raiz do processo para o rootfs preparado;
5. desmontagem e limpeza, inclusive após falhas parciais.

O módulo não será responsável por executar comandos, administrar cgroups, escolher políticas de rede ou autenticar clientes.

## 2. Pré-requisitos de segurança

A implementação operacional depende de recursos que ainda não existem:

- User Namespace Manager com criação de user namespace e mapeamento controlado de UID/GID — implementação integrada e caminho de sucesso exercitado no CI Ubuntu;
- integração de user namespace antes de mount namespace, respeitando a ordem exigida pelo Linux;
- mount namespace privado (o Namespace Manager atual já oferece a flag de mount e define propagação private);
- política explícita de privilégios e capabilities durante a preparação;
- testes de integração em ambiente Linux descartável.

A primeira versão não deve exigir que o Grifo Sandbox inteiro seja executado como root. O caminho preferencial é criar um user namespace com mapeamento de identidade controlado e realizar as operações de montagem dentro dele. Se o ambiente hospedeiro não permitir user namespaces não privilegiados, a API deverá falhar explicitamente ou permitir um modo administrativo configurado pelo operador; nunca elevar privilégios silenciosamente.

## 3. Modelo de rootfs

O rootfs será um diretório previamente criado ou preparado por uma etapa explícita. A API não deve baixar distribuições, executar scripts de instalação ou preencher o rootfs implicitamente.

O contrato deverá distinguir:

- **rootfs de origem:** diretório preparado pelo operador ou por ferramenta de provisionamento;
- **rootfs da sessão:** visão montada e usada pelo ambiente durante sua execução;
- **dados persistentes:** diretórios explicitamente compartilhados e autorizados;
- **dados temporários:** diretórios da sessão, potencialmente em tmpfs, sujeitos aos limites de recursos.

A existência de um diretório rootfs não significa que ele esteja isolado. O isolamento só poderá ser afirmado depois que os mounts forem aplicados e a raiz do processo for trocada com sucesso.

## 4. Plano declarativo de mounts

A API futura deverá receber uma lista de mounts permitidos, em vez de aceitar comandos shell ou strings arbitrárias de mount.

Cada entrada deverá declarar, no mínimo:

- origem autorizada, quando aplicável;
- destino relativo à raiz do ambiente;
- tipo de operação: bind, tmpfs ou filesystem virtual explicitamente suportado;
- modo somente leitura ou leitura/escrita;
- flags de segurança permitidas;
- limite de tamanho para tmpfs, quando aplicável.

Regras:

- não aceitar destinos absolutos fora do rootfs;
- rejeitar componentes `.` e `..`;
- não seguir symlinks durante a resolução de caminhos;
- impedir que um destino escape do diretório raiz por troca de symlink ou corrida;
- não aceitar opções arbitrárias de mount vindas diretamente do cliente;
- bind mounts devem ser somente leitura por padrão;
- escrita persistente só poderá ocorrer em caminhos explicitamente autorizados;
- `/proc`, `/dev` e `/sys` não serão montados automaticamente; cada um exige decisão e política próprias;
- rede e mounts de volumes não serão inferidos a partir do nome do ambiente.

A implementação deverá usar resolução baseada em descritores de diretório e operações relativas a descritores sempre que possível. Uma validação textual isolada com `realpath()` não é suficiente contra symlink traversal e TOCTOU.

## 5. Ordem de preparação

O fluxo de alto nível previsto é:

1. validar a configuração inteira sem alterar o sistema;
2. abrir e manter descritores para os diretórios confiáveis;
3. criar o processo filho;
4. criar/entrar nos namespaces na ordem correta, incluindo user namespace e mapas UID/GID;
5. tornar a propagação de mounts privada;
6. preparar os diretórios de destino dentro do rootfs;
7. aplicar mounts declarados, verificando cada retorno;
8. preparar o diretório de trabalho;
9. executar `pivot_root` para tornar o rootfs a nova raiz;
10. desmontar a antiga raiz a partir do novo namespace;
11. reduzir capabilities e aplicar seccomp antes de executar o comando do cliente;
12. somente então executar o comando solicitado.

A ordem exata entre montagem, redução de capabilities e seccomp deverá ser refinada no desenho de implementação. As permissões necessárias para montar devem ser removidas antes de executar código do cliente.

## 6. Falhas e rollback

Preparação de filesystem é uma operação transacional no sentido operacional: se qualquer etapa falhar, o comando do cliente não pode iniciar.

- O filho deve permanecer bloqueado durante a preparação.
- Cada mount aplicado deve ser registrado para limpeza.
- Em falha, desmontar em ordem inversa sempre que possível e encerrar o filho.
- Se a limpeza dentro do namespace falhar, encerrar o processo e descartar o namespace; não reutilizar aquele ambiente como saudável.
- O pai deve receber um estado de erro específico, não apenas um código de saída genérico 125.
- Não marcar o ambiente como pronto antes de completar `pivot_root` e as verificações finais.
- Limpeza do rootfs da sessão não pode remover a origem ou volumes persistentes do operador.

## 7. API pública — contrato inicial implementado

Header: `include/grifo_sandbox/filesystem.h`

Implementação: `src/runtime/filesystem.c`

- `gs_filesystem_config_t`: caminho absoluto do rootfs de sessão, diretório de trabalho relativo e plano de mounts;
- `gs_filesystem_mount_t`: tipo bind/tmpfs, origem quando aplicável, destino relativo, limite de bytes e flags explícitas;
- `gs_filesystem_config_validate()`: validação lexical sem efeitos colaterais;
- `gs_filesystem_status_t`: estados para argumento inválido, caminho inseguro, destino duplicado, tipo/flags não suportados e limite excedido.

Regras atuais do contrato:

- `rootfs_path` deve ser absoluto, não pode ser `/` e não pode conter componentes vazios, `.` ou `..`;
- `working_directory` é relativo ao rootfs; `NULL` ou vazio significa a raiz;
- destinos de mount são relativos e rejeitam `.` e `..`;
- bind exige origem absoluta; por padrão é somente leitura e só aceita escrita com `GS_FILESYSTEM_MOUNT_READ_WRITE`;
- tmpfs exige limite de tamanho não zero e não aceita origem nem flags de bind;
- no máximo 64 mounts e nenhum destino duplicado.

A validação é lexical: ela não abre os caminhos, não detecta symlinks, não elimina TOCTOU e não comprova que o rootfs existe ou pertence a uma sessão exclusiva. Não usar esse validador como substituto da futura resolução segura baseada em descritores.

Ainda não existem `gs_filesystem_prepare()` ou `gs_filesystem_cleanup()`, e a API de execução ainda não recebe configuração de filesystem. A execução sem filesystem continua sem isolamento de arquivos.

## 8. Decisões ainda abertas

- Rootfs preparado externamente versus ferramenta própria de provisionamento.
- Suporte inicial a bind mounts e tmpfs; outros tipos devem ficar fora da primeira versão.
- Política de `/proc`, `/dev` e `/sys`.
- Estratégia de limpeza para sessões persistentes.
- Como limitar tamanho, inodes e consumo de tmpfs.
- Como representar volumes persistentes compartilhados por múltiplas IAs.
- Como reportar erro detalhado do filho ao pai durante a preparação.

## 9. Etapas de implementação

1. [x] User Namespace Manager: criar user namespace, configurar UID/GID maps e validar o caminho de sucesso em CI Ubuntu.
2. [x] Contrato de filesystem em C: estruturas, validação lexical de argumentos e testes sem privilégios.
3. Preparação de rootfs: diretórios e resolução segura de caminhos por descritores.
4. Montagens controladas: bind read-only e tmpfs com limites.
5. `pivot_root`, desmontagem da raiz antiga e rollback.
6. Integração com Process Manager e Resource Manager.
7. Redução de capabilities e seccomp antes de executar o comando do cliente.
8. Testes negativos de traversal, symlink, mount escape, falha parcial e acesso ao host.

## 10. Limite de segurança

Até que as etapas acima sejam implementadas e testadas, o Grifo Sandbox não deve afirmar que possui filesystem isolado nem executar código não confiável. Namespaces e cgroups são camadas de contenção, não uma garantia absoluta contra falhas do kernel. Para workloads de alto risco, avaliar execução em VM.
