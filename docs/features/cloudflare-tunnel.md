# Túnel Cloudflare

## Objetivo
Dar ao Lar e aos apps endereços públicos com HTTPS, sem abrir porta no roteador e sem IP fixo, usando um túnel da Cloudflare. O Lar sobe o conector, cria os nomes públicos e os registros de DNS pela API, e ninguém precisa editar o ingress no painel da Cloudflare.

## Conector
- O dono cola o token do túnel. Aceitamos o token puro ou o comando inteiro que a Cloudflare mostra (`cloudflared service install <token>`, `cloudflared tunnel run --token <token>`, `docker run … --token <token>`): o Lar extrai o token.
- Validação do token: base64 de um JSON com `a` (conta), `t` (id do túnel, UUID) e `s` (segredo). Qualquer outra coisa é recusada com 400 sem ecoar o que foi colado.
- O conector roda como contêiner `cloudflare/cloudflared` (versão fixada pelo Lar), com `--network host`, reinício `unless-stopped`, rótulo `lar.component=cloudflare-tunnel` e o token por variável de ambiente (`TUNNEL_TOKEN`), nunca na linha de comando. O contêiner é peça do Lar: não aparece como app.
- Ligar, desligar e trocar o token recriam o contêiner. O estado vem do Docker (rodando, reiniciando, parado) e das conexões que a API da Cloudflare informa.
- Desligar o túnel não apaga as publicações salvas.

## Publicar pela API
Requer um token de API da Cloudflare com permissões "Cloudflare Tunnel: Edit" na conta e "DNS: Edit" na zona. O mesmo token pode servir ao desafio DNS-01 ([`certificates.md`](certificates.md)). O Lar confere as permissões ao salvar.

Publicar `<nome público>` para uma rota do gateway:
1. Lê a configuração do túnel (`ingress`).
2. Acrescenta `{ hostname: <nome>, service: "http://localhost:<porta HTTP do Lar>" }` antes da regra final, mantendo a regra pega-tudo (`http_status:404`) por último.
3. Cria um CNAME com proxy da Cloudflare de `<nome>` para `<id do túnel>.cfargotunnel.com`. Se já existe um registro com esse nome que não aponta para o túnel, para e responde 409 em vez de sobrescrever.
4. Garante a rota no gateway com o mesmo `hostname`, para o gateway entregar ao app certo. O portão de login vem ligado.
5. Guarda o id do registro DNS criado (`cloudflare_publications`). Despublicar apaga só o que o Lar criou.

- Publicar a própria interface do Lar é permitido, com aviso; o login do Lar já protege.
- Como a origem é o gateway em `localhost`, o túnel funciona com vários conectores e não depende do IP da rede local.
- Remover o app despublica.

## IP do cliente
Pelo túnel, toda conexão chega de `localhost`. O gateway usa `CF-Connecting-IP` só nesse caso (ver [`gateway.md`](gateway.md)), para o limite de tentativas valer por visitante e não para todos de uma vez.

## API
`/api/v1/cloudflare`, com sessão.

| Rota | O que faz |
|---|---|
| `GET /tunnel` | `{ configured, running, tunnelId, connections, apiTokenConfigured }` |
| `PUT /tunnel` | `{ token }` (ou comando inteiro); sobe o conector |
| `DELETE /tunnel` | Para e remove o conector |
| `PUT /api-token` | `{ apiToken }`; conferido antes de salvar |
| `GET /publications`, `POST /publications`, `DELETE /publications/{id}` | `{ hostname, routeId }` |

## Casos de borda
- Nome público fora das zonas que o token enxerga: 400 dizendo quais zonas estão disponíveis.
- Duas publicações ao mesmo tempo: uma trava serializa as escritas no ingress, para uma não apagar a outra.
- Token de API revogado: as publicações ficam como estão na Cloudflare; a interface mostra o erro ao tentar mudar.
