# Tailscale

## Objetivo
Entrar no Lar de qualquer lugar pelos aparelhos do próprio tailnet, sem abrir porta no roteador, com HTTPS válido, e publicar apps no tailnet ou, por escolha explícita, na internet (Funnel). Tudo pela interface; o Lar nunca pede a senha da conta Tailscale.

## Peças
- O Lar usa o cliente oficial (`tailscale` e `tailscaled`) como programa externo. Nada é embutido.
- Comandos sempre com argumentos separados. O Lar lê o estado com `tailscale status --json` e `tailscale serve status --json`.

## Estados
| Estado | Quando | O que a interface mostra |
|---|---|---|
| `not_installed` | Não existe `tailscale` no PATH | Botão Instalar |
| `service_down` | Instalado, `tailscaled` não responde | Botão Iniciar serviço |
| `missing_tun` | `/dev/net/tun` não existe | Explicação (contêiner sem TUN); sem botão |
| `needs_login` | Serviço de pé, sem login | Link de login e QR code |
| `running` | Conectado | Nome no tailnet, IPs `100.x`, nome `*.ts.net`, aparelhos do tailnet |
| `stopped` | Logado mas desligado (`tailscale down`) | Botão Ligar |

O estado é lido sob demanda, com cache de 5 s; não há tarefa de fundo só para isso.

## Instalar
- Baixa o instalador oficial de `https://tailscale.com/install.sh` por HTTPS para um arquivo temporário e o executa com `sh <arquivo>`, depois `systemctl enable --now tailscaled`.
- Uma instalação por vez (trava na memória); a segunda chamada recebe 409.
- Saída do instalador vai para o log, não para a resposta.

## Login
Dois caminhos:
1. **Link** (padrão): o Lar roda `tailscale up` sem chave, em segundo plano, e lê a URL de login no estado (`AuthURL`). A interface mostra o link e um QR code para abrir no celular. Quando o estado vira `running`, a tela avança sozinha.
2. **Chave de autenticação**: o dono cola uma chave `tskey-auth-…`. O Lar grava a chave num arquivo `0600` temporário e passa `--auth-key=file:<arquivo>`, para a chave não aparecer na lista de processos; o arquivo é apagado em seguida, com sucesso ou erro. A chave não é guardada.

Opções enviadas no `up` (todas desligadas por padrão): `--hostname` (padrão: nome do servidor), `--ssh` (Tailscale SSH), `--advertise-exit-node` (o Lar vira saída para a internet de casa) e `--advertise-routes=<rede local>` (alcançar outros aparelhos de casa pelo tailnet). As duas últimas ainda precisam ser aprovadas no painel da Tailscale; a interface diz isso.

Sair: `tailscale logout`, com confirmação.

## HTTPS no tailnet
- Com o HTTPS habilitado no tailnet (painel da Tailscale, MagicDNS + HTTPS), o Lar pede o certificado do nome `*.ts.net` da máquina com `tailscale cert --cert-file … --key-file …` dentro de `LAR_DATA_DIR/certificates/tailscale/` e o entrega ao gateway. O endereço fica `https://<máquina>.<tailnet>.ts.net`.
- Pedido de novo todo dia (o próprio Tailscale só renova quando falta pouco).
- HTTPS desabilitado no tailnet: estado `https_disabled` com o link do painel.

## Publicar um app
Cada exposição liga uma rota do gateway (ver [`gateway.md`](gateway.md)) a uma porta HTTPS do nome `*.ts.net`.

| Modo | Quem alcança | Portas |
|---|---|---|
| `tailnet` | Só aparelhos do tailnet | qualquer porta livre (sugestão a partir de 8443) |
| `funnel` | Internet | só 443, 8443 e 10000 (limite do Funnel) |

- O gateway abre, para cada exposição, um ouvinte só em `127.0.0.1` preso àquela rota (portão de login incluído). O Lar roda `tailscale serve --bg --https=<porta> http://127.0.0.1:<porta interna>`, ou `tailscale funnel --bg …` no modo Funnel. Assim o tráfego sempre passa pelo portão do Lar.
- Funnel pede confirmação em vermelho com o endereço público e o nome do app. Funnel nunca vem herdado de outra exposição.
- As exposições ficam no banco (`tailscale_exposures`). Na partida o Lar confere o `serve status` e refaz só o que falta, sem duplicar.
- Remover o app remove a exposição.
- Com o Tailscale fora do ar, as exposições ficam marcadas como inativas e não somem.

## API
`/api/v1/tailscale`, com sessão.

| Rota | O que faz |
|---|---|
| `GET /status` | Estado, nome, IPs, nome `ts.net`, HTTPS do tailnet, URL de login quando houver |
| `POST /install` | Instala (202) |
| `POST /up` | `{ authKey?, hostname?, ssh, exitNode, advertiseLan }` |
| `POST /down`, `POST /logout` | Desliga / sai |
| `GET /exposures`, `POST /exposures`, `DELETE /exposures/{id}` | `{ routeId, mode, port }` |

## Depois
- "SSH só pelo tailnet": restringir o `sshd` ao IP `100.x`, com volta automática se a conexão cair. Fica para a etapa de rede (4c), que já tem o mecanismo de volta automática.
