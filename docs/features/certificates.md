# Certificados (autoridade local e Let's Encrypt)

## Objetivo
Ter HTTPS de verdade em todo caminho de acesso: em casa sem domínio (autoridade local), com domínio próprio (Let's Encrypt) e no tailnet (certificado do Tailscale, ver [`tailscale.md`](tailscale.md)). O Lar cria, guarda, escolhe e renova os certificados sozinho.

## Autoridade local (HTTPS em casa sem domínio)
- Ligada por um botão. Na primeira vez o Lar cria uma autoridade própria: chave ECDSA P-256, validade de 10 anos, nome "Lar <nome do servidor> (local)".
- A autoridade tem restrição de nomes: só pode assinar `<nome>.local`, `*.home.arpa`, `localhost` e IPs das faixas privadas (10/8, 172.16/12, 192.168/16, 100.64/10, fc00::/7). Mesmo que a chave vaze, ela não serve para se passar por outros sites.
- Com ela o Lar emite o certificado do servidor: validade de 90 dias, nomes `<nome>`, `<nome>.local`, `localhost` e todos os IPs privados atuais das placas de rede. Renovado com 30 dias restantes ou quando a lista de IPs muda (conferida a cada hora).
- Downloads (com sessão):
  - `GET /api/v1/certificates/local-ca.crt`: certificado da autoridade em DER, para Android, Windows e macOS;
  - `GET /api/v1/certificates/local-ca.mobileconfig`: perfil para iPhone e iPad com o mesmo certificado. A interface explica o passo extra do iOS: depois de instalar, ligar a confiança em Ajustes › Geral › Sobre › Ajustes de Confiança de Certificados.
- Recriar a autoridade invalida o que foi instalado nos aparelhos; a interface avisa antes.
- A chave privada da autoridade nunca sai do servidor.

## Domínio próprio (Let's Encrypt)
O dono informa um domínio principal (por exemplo `casa.exemplo.com`). O Lar fica em `casa.exemplo.com` e cada app pode ganhar `<app>.casa.exemplo.com`.

### Conta ACME
- Criada na primeira emissão, com o e-mail opcional do dono. A chave da conta fica em `LAR_DATA_DIR/certificates/acme-account.json` (`0600`).
- Ambiente: produção do Let's Encrypt. Um ajuste "Testar com o ambiente de testes" usa o staging, para não gastar o limite de emissões enquanto o dono acerta a configuração.

### Desafio HTTP-01
- Para quem abriu as portas 80 e 443 no roteador. Um certificado por nome (sem curinga).
- O Lar guarda o token pendente em memória e responde em `/.well-known/acme-challenge/` (ver [`gateway.md`](gateway.md)).
- Antes de pedir, o Lar confere se o nome resolve para algum IP; se não resolver, avisa sem gastar tentativa.

### Desafio DNS-01
- Não precisa abrir porta e permite curinga: um certificado para `casa.exemplo.com` e `*.casa.exemplo.com`.
- Primeiro provedor: Cloudflare, com um token de API com permissão de editar DNS da zona (o mesmo token pode servir ao túnel). Outros provedores entram depois pela mesma porta.
- O Lar cria o registro TXT `_acme-challenge`, espera ele aparecer nos servidores de nome autoritativos da zona (consulta direta, até 2 minutos), pede a validação e apaga o TXT no fim, com sucesso ou erro.
- Opcional: "Usar este domínio em casa" cria também um registro A para o IP local do servidor. Alguns roteadores bloqueiam respostas DNS com IP privado (proteção contra rebinding); a interface avisa se o nome não resolver depois de criado.

### Renovação
- Uma tarefa diária renova o que tem menos de 30 dias, ou antes se o Let's Encrypt pedir pela janela de renovação (ARI).
- Falha: nova tentativa em 1 h, 6 h e depois a cada 24 h, com notificação quando a central existir. O certificado antigo continua em uso até vencer.
- O novo certificado entra no ar na hora, sem derrubar conexões.

## Escolha do certificado
Para cada conexão HTTPS, pelo nome pedido:
1. certificado com o nome exato;
2. curinga que cobre o nome (um nível só);
3. certificado do Tailscale, se o nome é o do tailnet;
4. certificado local, se existir;
5. sem nenhum, a conexão é recusada.

Sem nome (acesso por IP) usa o local.

## Guarda
- Cada certificado fica em `LAR_DATA_DIR/certificates/<id>/` com `cert.pem` (cadeia) e `key.pem` (`0600`). O banco (`certificates_*`) guarda nomes, origem, validade, estado e último erro.
- Chaves privadas nunca passam pela API.

## API
`/api/v1/certificates`, com sessão.

| Rota | O que faz |
|---|---|
| `GET /` | Lista: nomes, origem (`local`, `acme`, `tailscale`), validade, estado (`active`, `pending`, `failed`) e último erro |
| `POST /local` | Liga a autoridade local e emite o certificado do servidor |
| `DELETE /local` | Desliga (apaga autoridade e certificado) |
| `GET /local-ca.crt`, `GET /local-ca.mobileconfig` | Downloads acima |
| `PUT /acme` | `{ email?, staging, domain, challenge: "http01" \| "dns01", dnsProvider?: "cloudflare", lanRecord }` |
| `POST /acme/issue` | Emite agora (resposta 202; o andamento aparece em `GET /`) |
| `DELETE /{id}` | Remove um certificado ACME |
| `PUT /dns/cloudflare` | `{ apiToken }`; o Lar confere o token na API antes de salvar e só devolve `{ configured: true }` |

## Casos de borda
- Domínio com letras maiúsculas ou ponto final: normalizado. IP no lugar de domínio: recusado.
- Duas emissões ao mesmo tempo para o mesmo domínio: a segunda espera a primeira.
- Relógio do Pi atrasado (sem RTC antes do NTP): se a data do sistema é anterior à de compilação do Lar, emissão e renovação ficam suspensas com aviso.
