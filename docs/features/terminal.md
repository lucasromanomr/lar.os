# Terminal

## Objetivo
Dar ao Lucas um shell do próprio servidor dentro da interface web, sem precisar de SSH. A janela de terminal do navegador (xterm.js) conversa com o servidor por um WebSocket; do outro lado há um shell de verdade rodando num pseudoterminal (PTY).

## Como funciona
- `GET /api/v1/terminal/ws?cols=<n>&rows=<n>` abre o WebSocket. Antes de aceitar a conexão, o servidor confere o tamanho pedido e se ainda há vaga; só então inicia o shell.
- O shell roda com o mesmo usuário do servidor (no Pi, root). Programa: `$SHELL`; se não houver, `/bin/bash`; se não existir, `/bin/sh`. Diretório inicial: `$HOME`, ou `/`. Variável `TERM=xterm-256color`.
- Tamanho: colunas de 10 a 500 e linhas de 5 a 200. Sem parâmetros, 80×24. Fora da faixa, ou texto que não é número, a resposta é 400 com `code: "invalid"`, sem abrir o WebSocket.
- No máximo 8 terminais abertos ao mesmo tempo no servidor inteiro. O nono recebe 409 com `code: "conflict"`. A vaga é devolvida assim que a sessão termina, por qualquer motivo.

## Protocolo
- **Quadros binários** levam bytes crus nos dois sentidos: do navegador para a entrada do shell e da saída do PTY para o navegador. O servidor não interpreta nem converte texto.
- **Quadros de texto** do navegador são mensagens de controle em JSON. Hoje existe uma:
  - `{ "type": "resize", "cols": 120, "rows": 40 }` muda o tamanho do PTY (mesmas faixas de cima; tamanho inválido ou JSON desconhecido é ignorado).
- Quando o shell termina (o usuário digitou `exit`, por exemplo), o servidor envia o resto da saída, depois um quadro de texto `{ "type": "exit", "code": 0 }` e fecha o WebSocket. `code` é `null` quando o shell morreu por sinal.
- Quando o navegador fecha o WebSocket (ou a conexão cai), o servidor encerra o shell e recolhe o processo: nada de processos zumbis, threads ou descritores esquecidos.

## Regras e casos de borda
- A rota fica atrás da sessão de login como todo o `/api/v1`; o cookie é conferido no pedido de upgrade.
- Um processo em segundo plano que continua preso ao terminal depois do `exit` mantém a sessão aberta até ele terminar (mesmo comportamento de um SSH).
- Encerrar o shell manda `SIGHUP`, o sinal normal de "o terminal fechou". Um programa que ignora esse sinal sobrevive à sessão; se isso aparecer na prática, passa-se a mandar `SIGKILL` depois de um tempo.
- Mensagens de controle inválidas não derrubam a sessão.
