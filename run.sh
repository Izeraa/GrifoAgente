#!/bin/bash
# Grifo Agente - menu de controle
# Uso: ./cargo.sh        (abre o menu)
#      ./cargo.sh 1..4   (executa direto: 1 iniciar, 2 fechar, 3 build, 4 run)

cd "$(dirname "$(readlink -f "$0")")" || exit 1

BIN_NAME="grifo_agente"
BIN="target/debug/$BIN_NAME"
PID_FILE=".grifo.pid"
LOG_FILE="grifo.log"
URL="http://127.0.0.1:3000/"

server_pid() {
    # Devolve o PID se o servidor em segundo plano estiver vivo
    if [ -f "$PID_FILE" ]; then
        local pid
        pid=$(cat "$PID_FILE")
        if kill -0 "$pid" 2>/dev/null; then
            echo "$pid"
            return 0
        fi
        rm -f "$PID_FILE"
    fi
    return 1
}

iniciar_servidor() {
    local pid
    if pid=$(server_pid); then
        echo "O servidor já está rodando (PID $pid): $URL"
        return 0
    fi

    # Recompila só se algo mudou (se estiver atualizado, termina na hora)
    cargo build || { echo "Erro ao compilar."; return 1; }

    nohup setsid "./$BIN" > "$LOG_FILE" 2>&1 &
    echo $! > "$PID_FILE"
    sleep 1

    if pid=$(server_pid); then
        echo "Servidor iniciado (PID $pid): $URL"
        echo "Log: $LOG_FILE"
    else
        echo "O servidor não iniciou. Últimas linhas do log:"
        tail -n 15 "$LOG_FILE"
        return 1
    fi
}

fechar_servidor() {
    local pid
    if pid=$(server_pid); then
        kill "$pid" 2>/dev/null
        for _ in 1 2 3 4 5; do
            kill -0 "$pid" 2>/dev/null || break
            sleep 0.4
        done
        kill -9 "$pid" 2>/dev/null
        rm -f "$PID_FILE"
        echo "Servidor fechado."
    elif pkill -x "$BIN_NAME" 2>/dev/null; then
        echo "Servidor fechado (processo encontrado pelo nome)."
    else
        echo "Nenhum servidor rodando."
    fi
}

cargo_build() {
    cargo build
}

cargo_run() {
    local pid
    if pid=$(server_pid); then
        echo "O servidor já está rodando em segundo plano (PID $pid)."
        echo "Feche com a opção 2 antes de usar o cargo run."
        return 1
    fi
    echo "Página: $URL  (CTRL+C para parar)"
    cargo run
}

executar() {
    case "$1" in
        1) iniciar_servidor ;;
        2) fechar_servidor ;;
        3) cargo_build ;;
        4) cargo_run ;;
        0|q|Q) exit 0 ;;
        *) echo "Opção inválida." ;;
    esac
}

# Com argumento: executa e sai
if [ -n "$1" ]; then
    executar "$1"
    exit $?
fi

while true; do
    if pid=$(server_pid); then
        estado="rodando (PID $pid)"
    else
        estado="parado"
    fi

    echo
    echo "=============================="
    echo "   GRIFO AGENTE  -  $estado"
    echo "=============================="
    echo "  [1] Iniciar servidor"
    echo "  [2] Fechar servidor"
    echo "  [3] cargo build"
    echo "  [4] cargo run"
    echo "  [0] Sair"
    echo
    read -r -p "Escolha: " opcao
    echo
    executar "$opcao"
done
