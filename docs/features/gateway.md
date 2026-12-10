# Gateway (portas 80 e 443, proxy reverso e portão de login)

## Objetivo
Ser a única porta de entrada HTTP do servidor: atender a interface do Lar, entregar cada app no seu próprio endereço, terminar o HTTPS e barrar quem não fez login antes de chegar a um app publicado. Decisão de fazer isso no binário: [ADR 0004](../adr/0004-gateway-embutido.md).

## Escuta
| Variável | Padrão em desenvolvimento | Produção | Uso |
|---|---|---|---|
| `LAR_ADDR` | `0.0.0.0:3000` | `0.0.0.0:80` | HTTP (já existe) |
| `LAR_HTTPS_ADDR` | vazio (sem HTTPS) | `0.0.0.0:443` | HTTPS; só abre quando existe ao menos um certificado |

- Os dois ouvintes atendem o mesmo serviço. O HTTPS escolhe o certificado pelo nome pedido (SNI), conforme [`certificates.md`](certificates.md).
- No HTTP, `/.well-known/acme-challenge/<token>` responde o desafio ACME pendente e nada mais; token desconhecido dá 404.
- "Forçar HTTPS" (ajuste, desligado por padrão): pedidos HTTP para um nome que tem certificado válido recebem 308 para `https://`. Pedido por IP, ou para nome sem certificado, continua em HTTP para ninguém ficar trancado do lado de fora.

## Rotas por nome
Uma rota liga um nome de host a um destino.

| Campo | Regra |
|---|---|
| `hostname` | Nome completo em minúsculas, rótulos de 1 a 63 caracteres (`a-z`, `0-9`, `-`, sem começar nem terminar em `-`), até 253 no total, ao menos dois rótulos. Sem curinga, sem porta, sem IP. Único entre as rotas. |
| `target` | `http://` + host + porta. Host só pode ser `127.0.0.1`, `::1`, `localhost` ou um IP privado da própria rede; nada de nome externo (evita o Lar virar proxy aberto). |
| `gate` | Portão de login do Lar na frente do app. Padrão: ligado. |
| `appId` | App de origem, quando a rota foi criada pela Loja. Remover o app remove a rota. |
| `enabled` | Desligar mantém a rota salva mas deixa de atendê-la. |

Como o pedido é resolvido:
1. O host do pedido (cabeçalho `Host`, ou `:authority` no HTTP/2) é normalizado: minúsculas, sem porta, sem ponto final.
2. Se casa com uma rota ligada, o pedido vai para o app.
3. Caso contrário, é a interface e a API do Lar, como hoje.

Encaminhamento para o app:
- Método, caminho, consulta, corpo e cabeçalhos seguem como vieram, em streaming, sem carregar corpo na memória.
- Cabeçalhos de salto (`Connection`, `Keep-Alive`, `Transfer-Encoding`, `Upgrade` fora do WebSocket, `Proxy-*`, `TE`, `Trailer`) não passam.
- O Lar escreve `X-Forwarded-For` (o IP do cliente, conforme a regra abaixo), `X-Forwarded-Proto`, `X-Forwarded-Host` e `X-Real-IP`, apagando os que vieram do cliente.
- O cookie de sessão do Lar e o cabeçalho `Authorization` que o portão usou são retirados antes de chegar ao app.
- WebSocket passa (pedido `Upgrade: websocket` vira túnel bidirecional).
- App fora do ar: 502 com uma página simples do Lar. Sem resposta em 60 s para os cabeçalhos: 504. Corpo e streaming não têm limite de tempo.

## Portão de login
Para rotas com `gate` ligado:
- O gateway aceita o pedido se ele traz o cookie `lar_gate` daquele host e o token corresponde a uma sessão válida.
- Sem isso, um `GET` de navegador recebe 302 para `/.lar/login?next=<caminho>` no próprio host do app; os outros pedidos recebem 401.
- `/.lar/login` é uma página pequena do próprio Lar (não é o app). O formulário faz `POST /.lar/login` com usuário e senha, usa o mesmo login da conta, o mesmo limite de tentativas por IP e, se der certo, grava `lar_gate` só para aquele host (`HttpOnly`, `SameSite=Lax` para o redirecionamento funcionar, `Secure` em HTTPS, 30 dias) e redireciona para `next`.
- `next` só aceita caminho local que começa com uma única `/`; qualquer outra coisa vira `/`.
- `/.lar/logout` apaga a sessão do portão.
- Sair do Lar na interface principal não derruba portões; a lista de sessões (etapa 5d) vai mostrar cada uma.

## IP do cliente
- Por padrão é o IP da conexão TCP.
- Só quando a conexão vem do próprio servidor (loopback) e o túnel Cloudflare está ligado, o Lar usa `CF-Connecting-IP`. Só quando vem do endereço do Tailscale serve (loopback, com uma exposição ativa), usa `X-Forwarded-For` mais à direita. Nenhum outro cabeçalho de IP é aceito.
- Esse IP é o que conta no limite de tentativas de login.

## Cabeçalhos de segurança
Em toda resposta da interface e da API do Lar (não nas dos apps):
- `X-Frame-Options: DENY` e `Content-Security-Policy: frame-ancestors 'none'`;
- `X-Content-Type-Options: nosniff`;
- `Referrer-Policy: same-origin`;
- `Strict-Transport-Security: max-age=31536000` quando a resposta saiu por HTTPS com certificado público (Let's Encrypt, Tailscale). Nunca com o certificado local, para não travar o aparelho se a autoridade for trocada;
- `Cache-Control: no-store` em tudo que está em `/api/`.

## Limites
- Cabeçalhos até 64 KiB; pedido além disso recebe 431.
- Conexão parada sem enviar cabeçalhos por 30 s é fechada.
- HTTP/1.1 e HTTP/2 (por ALPN no HTTPS).

## API
Todas em `/api/v1/gateway`, com sessão.

| Rota | O que faz |
|---|---|
| `GET /status` | Ouvintes ativos, "forçar HTTPS" e quantas rotas existem |
| `GET /routes` | Lista de rotas |
| `POST /routes` | Cria `{ hostname, target, gate, appId? }`; 409 se o nome já existe |
| `PATCH /routes/{id}` | Muda `target`, `gate` ou `enabled` |
| `DELETE /routes/{id}` | Remove |
| `PUT /settings` | `{ forceHttps }` |

## Casos de borda
- Dois pedidos criando o mesmo nome ao mesmo tempo: um ganha, o outro recebe 409 (restrição única no banco).
- Nome de rota igual ao nome principal do Lar: recusado (400), senão a interface sumiria.
- Mudar uma rota vale para o próximo pedido, sem reiniciar.
- Pedido sem `Host`: vai para o Lar.
