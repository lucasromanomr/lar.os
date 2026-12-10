# Acesso remoto e HTTPS (visão geral)

## Objetivo
Entrar no Lar e nos apps instalados com segurança, de casa ou de fora, sem depender de serviço pago de terceiros e sem mexer no roteador quando não for preciso. Este texto junta as peças; cada uma tem o seu documento:

| Peça | Documento | Para quê |
|---|---|---|
| Gateway | [`gateway.md`](gateway.md) | Portas 80 e 443, um endereço por app, portão de login, cabeçalhos de segurança |
| Certificados | [`certificates.md`](certificates.md) | Autoridade local para a LAN, Let's Encrypt com domínio próprio (HTTP-01 e DNS-01), renovação |
| Tailscale | [`tailscale.md`](tailscale.md) | Rede privada sem abrir porta, HTTPS no tailnet, publicar app no tailnet ou na internet (Funnel) |
| Túnel Cloudflare | [`cloudflare-tunnel.md`](cloudflare-tunnel.md) | Endereço público com HTTPS sem abrir porta, publicação de apps pela API da Cloudflare |

O serviço pago `name.homeio.me` do Home io fica de fora.

## Os modos de acesso
| Modo | Onde funciona | Certificado | Precisa de |
|---|---|---|---|
| LAN simples | Casa | Nenhum (HTTP) | Nada; continua disponível |
| LAN com HTTPS | Casa | Autoridade local do Lar | Instalar o certificado da autoridade uma vez em cada aparelho (perfil para iPhone e iPad) |
| Domínio próprio na LAN | Casa | Let's Encrypt por DNS-01 | Domínio com DNS na Cloudflare (outros provedores depois); nenhuma porta aberta |
| Domínio próprio na internet | Qualquer lugar | Let's Encrypt por HTTP-01 | Portas 80 e 443 abertas no roteador |
| Tailscale | Aparelhos no tailnet | Do Tailscale (`*.ts.net`) | Conta Tailscale |
| Tailscale Funnel | Qualquer lugar | Do Tailscale | Conta Tailscale, Funnel liberado no tailnet |
| Túnel Cloudflare | Qualquer lugar | Da Cloudflare | Conta Cloudflare e domínio nela |

## Regras gerais
- Tudo começa desligado. Quem atualiza e não mexe em nada continua com o Lar de ontem.
- Publicar algo na internet (Funnel, túnel, porta aberta) sempre pede confirmação explícita, mostra o endereço que vai ficar público e exige que a conta tenha segunda etapa de login quando ela existir (etapa 5d).
- Um app publicado na internet fica, por padrão, atrás do portão de login do Lar. Tirar o portão é uma escolha por app, com aviso.
- O painel "Exposição" lista, num lugar só, tudo o que está acessível de fora: o que, por qual caminho, com qual endereço e se tem portão. Desligar uma exposição não apaga a configuração.
- Quando o app é removido, as rotas e publicações dele somem junto.
- Segredos (token da Cloudflare, chave de autenticação do Tailscale, chave da conta ACME, chaves privadas) ficam no banco ou em arquivos com permissão `0600` dentro de `LAR_DATA_DIR`, nunca voltam para a interface depois de salvos (só "configurado: sim") e nunca vão para o log.

## O que o Lar faz a mais que os outros
- HTTPS e proxy no próprio binário, sem nginx nem Caddy.
- Certificado local com perfil pronto para iPhone e iPad, para ter HTTPS em casa sem domínio.
- Painel de exposição com tudo o que está aberto para fora e de onde.
- Portão de login do Lar na frente de qualquer app publicado, com limite de tentativas por endereço.
- Ninguém precisa editar ingress da Cloudflare nem `tailscale serve` à mão.
