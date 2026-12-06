# Dados locais do usuário

O Grifo separa o código do programa dos dados pessoais e persistentes.

## Diretório de dados

Na raiz do projeto, o Grifo cria automaticamente:

    GrifoAgente/
    ├── grifo.sqlite3
    ├── tasks.sqlite3
    ├── grifo-config.json
    ├── grifo-secrets.json
    └── trees/
        └── *.sqlite

- `grifo.sqlite3`: histórico, memória relacional e conexões de provedores.
- `tasks.sqlite3`: tarefas, payloads, estados, resultados e evidências de execução.
- `grifo-config.json`: configurações pessoais do agente. Pode conter uma chave da configuração legada.
- `grifo-secrets.json`: chaves das conexões multi-provedor.
- `trees/`: bancos SQLite das árvores de conhecimento e subprojetos.

O diretório é criado no início do programa. Em sistemas Unix, recebe permissão `0700`; arquivos de configuração e credenciais recebem `0600`. Isso restringe o acesso ao usuário do sistema, mas **não é criptografia**.

## Migração

Na primeira inicialização desta versão, arquivos antigos na raiz (`grifo.sqlite3`, `grifo-config.json`, `grifo-secrets.json` e arquivos auxiliares WAL/SHM) são movidos para `GrifoAgente/`. Os bancos antigos em `trees/` também são movidos para `GrifoAgente/trees/`.

A migração não sobrescreve destinos existentes. Se o destino já existir, o arquivo antigo permanece no local anterior para recuperação manual. Faça backup antes de atualizar uma instalação com dados importantes.

## Git

O diretório inteiro `/GrifoAgente/` está no `.gitignore`. Assim, bancos, chaves, histórico e configurações pessoais não entram em commits ou pushes por acidente. O código, documentação e interface continuam versionados normalmente.

Não coloque código-fonte do projeto dentro desse diretório: ele é reservado aos dados locais do usuário.
