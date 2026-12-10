# Rede e Wi-Fi (network)

## Objetivo
Ver e mudar a rede do servidor pela interface: quais placas existem, que endereços têm, qual delas leva o tráfego para fora, e conectar, desconectar ou esquecer redes Wi-Fi. Tudo isso sem nunca deixar o dono trancado do lado de fora: o servidor costuma ficar num canto sem teclado nem tela, e a única forma de chegar nele é justamente pela rede que se está mexendo.

## De onde vêm os dados
O Lar não configura a rede sozinho. Ele conversa com o NetworkManager pelo barramento de sistema (D-Bus). Se o NetworkManager não estiver rodando (máquina sem ele, contêiner de desenvolvimento), o servidor sobe normalmente e as rotas deste recurso respondem 503 `unavailable`.

No Pi do Lucas os perfis de conexão são gerados pelo netplan e ficam em `/run`. Qualquer edição gravada neles some no próximo boot. Por isso o Lar **não grava nada nos perfis** para escolher a conexão principal: a mudança é só em tempo de execução, e o Lar guarda a escolha no próprio banco e a aplica de novo quando precisa.

## O que se vê
- **Interfaces**: nome (`eth0`, `wlan0`), tipo (cabo, Wi-Fi ou outro), estado (conectada, conectando, desconectada, indisponível, não gerenciada), MAC, endereços IPv4 e IPv6 com prefixo, gateway, nome da conexão ativa e se é a **principal** (a que tem rota padrão com a menor métrica, ou seja, por onde sai o tráfego).
- **Wi-Fi ligado ou desligado** (rádio).
- **Escolha de conexão principal** guardada: automática ou uma interface.
- **Mudança pendente**, se houver: tipo e segundos restantes para confirmar.
- **Redes Wi-Fi visíveis**: nome (SSID), sinal em %, segurança (aberta, WEP, WPA pessoal, WPA3 pessoal, corporativa), frequência e faixa (2,4, 5 ou 6 GHz), se já é conhecida (existe perfil salvo) e se está em uso. Uma mesma rede vista por vários pontos de acesso aparece uma vez só, com o sinal mais forte. Redes ocultas (sem nome) não aparecem na lista; para elas existe a opção de conectar informando o nome.

## O que se pode mudar
1. Procurar redes Wi-Fi de novo (o resultado chega alguns segundos depois na lista).
2. Conectar a uma rede Wi-Fi: nome, senha (quando não é aberta) e se é oculta. Rede conhecida é reativada com o perfil salvo; rede nova ganha um perfil novo.
3. Desconectar o Wi-Fi.
4. Esquecer uma rede (apagar os perfis salvos com aquele nome).
5. Ligar ou desligar o rádio Wi-Fi.
6. Escolher a conexão principal: uma interface conectada com gateway, ou automático (volta às métricas dos perfis).

### Como a conexão principal funciona
O Linux escolhe a rota padrão pela menor métrica. Para tornar uma interface principal, o Lar reaplica a conexão ativa dela com métrica menor que a de todas as outras (50, ou menos se algum perfil já usa um número abaixo disso). As demais voltam à métrica do próprio perfil. Isso vale só enquanto a conexão está ativa; por isso o Lar:
- guarda a escolha confirmada na tabela `network_settings`;
- aplica de novo ao subir o servidor;
- aplica de novo quando o NetworkManager avisa que uma interface terminou de conectar (por exemplo, depois que o cabo volta ou o Wi-Fi reconecta).

Só aplica onde a métrica atual é diferente da desejada, então reaplicar várias vezes não mexe em nada.

## Segurança: nunca cortar o próprio acesso
### Confirmação com volta automática
Toda mudança (conectar, desconectar, esquecer, ligar/desligar o Wi-Fi, conexão principal) segue a mesma sequência:
1. O Lar pede ao NetworkManager um **ponto de restauração** (checkpoint) das interfaces afetadas, com volta automática em 60 segundos.
2. Aplica a mudança. Se ela falhar, desfaz na hora e devolve o erro.
3. Responde `{ "token", "expiresInSeconds": 60 }`.
4. O navegador chama `POST /api/v1/network/confirm` com o token, já pela conexão nova se o endereço mudou. Isso prova que o dono ainda alcança o servidor; o ponto de restauração é descartado e a mudança fica.
5. Se ninguém confirmar em 60 segundos, **o próprio NetworkManager volta tudo** como estava. Isso funciona mesmo se o Lar travar ou reiniciar no meio, porque o relógio está no NetworkManager, não no Lar.

A escolha de conexão principal só vai para o banco **depois** da confirmação. Se fosse gravada antes, a reaplicação automática desfaria a volta do NetworkManager.

### Recusas diretas
- Desconectar o Wi-Fi, esquecer a rede em uso ou desligar o rádio são recusados (409 `conflict`) quando o Wi-Fi é a **única** interface conectada com rota padrão. O dono precisa ligar outra conexão antes.
- Conexão principal só pode ser uma interface conectada e com gateway (400 `invalid`).

### Uma mudança por vez
- Só existe uma mudança pendente por vez. Outra mudança enquanto uma está aplicando ou esperando confirmação recebe 409 `conflict`, sem esperar na fila.
- A reaplicação automática também respeita essa regra: enquanto há mudança pendente, ela não age.
- Quando a janela de 60 segundos passa sem confirmação, a pendência é descartada na próxima mudança (e o Lar pede ao NetworkManager para desfazer o ponto de restauração antigo, caso ainda exista).

### Token
- 32 bytes aleatórios do sistema, em hexadecimal (64 caracteres). Fica só na memória, comparado em tempo constante. Token errado, vencido ou sem pendência: 404 `not_found`.
- Se o NetworkManager já desfez a mudança quando a confirmação chega (no limite dos 60 segundos), a resposta é 409 `conflict`.

### Senhas
- Senha de Wi-Fi: de 8 a 63 caracteres ASCII imprimíveis (frase), ou exatamente 64 dígitos hexadecimais (chave pronta).
- A senha vai direto para o NetworkManager. Nunca aparece em log, em resposta ou em mensagem de erro, e não é devolvida por nenhuma rota.

### Pedido interrompido
Uma mudança de rede pode derrubar a conexão do próprio navegador no meio do pedido. Por isso a mudança roda numa tarefa separada que vai até o fim mesmo se o cliente sumir. Se a resposta com o token se perder, ninguém confirma e o NetworkManager desfaz: é o comportamento desejado, porque o dono de fato perdeu o acesso.

## Endpoints
Todos exigem sessão. Erros no formato comum `{ "error", "code" }`.

| Método e caminho | Corpo | Resposta |
|---|---|---|
| `GET /api/v1/network/status` | — | 200 `{ interfaces, wifiEnabled, primary, pending }` |
| `POST /api/v1/network/wifi/scan` | — | 202 |
| `GET /api/v1/network/wifi/networks` | — | 200 lista de redes |
| `POST /api/v1/network/wifi/connect` | `{ ssid, password?, hidden? }` | 200 `{ token, expiresInSeconds }` |
| `POST /api/v1/network/wifi/disconnect` | — | 200 `{ token, expiresInSeconds }` |
| `DELETE /api/v1/network/wifi/networks/{ssid}` | — | 200 `{ token, expiresInSeconds }` |
| `PUT /api/v1/network/wifi/enabled` | `{ enabled }` | 200 `{ token, expiresInSeconds }` |
| `PUT /api/v1/network/primary` | `{ interface: "eth0" \| null }` | 200 `{ token, expiresInSeconds }` (`null` = automático) |
| `POST /api/v1/network/confirm` | `{ token }` | 204 |

## Casos de borda
- SSID: de 1 a 32 bytes. Redes cujo nome não é UTF-8 válido aparecem com os bytes inválidos trocados por `�` e não podem ser escolhidas pela interface.
- Rede já salva: conecta com a senha guardada no perfil; uma senha enviada junto é ignorada. Para trocar a senha, esquecer a rede e conectar de novo.
- Conectar espera a rede terminar de entrar (até 30 segundos). Senha errada ou rede que não responde: 400, e a volta automática é feita na hora (o perfil novo criado na tentativa é apagado junto).
- Rede segura nova sem senha: 400. Rede WEP ou corporativa (802.1X): 400, não suportadas por enquanto.
- Rede oculta: o tipo de segurança é deduzido da senha (com senha, WPA pessoal; sem, aberta).
- Sem placa Wi-Fi: as rotas de Wi-Fi respondem 503.
- Esquecer rede sem perfil salvo: 404.
- Vários perfis com o mesmo SSID: esquecer apaga todos.
- Chamadas ao D-Bus têm limite de 10 segundos; passado isso, erro 500 genérico (detalhe no log).
- Ponto de restauração recusado pelo NetworkManager porque já existe outro (por exemplo, criado antes de o Lar reiniciar): 409, tentar de novo depois de 60 segundos.
- Com o Pi do Lucas (eth0 e wlan0 na mesma rede /24), trocar a principal para o Wi-Fi muda por onde saem as respostas; se o navegador parar de alcançar o servidor, a volta automática resolve.

## Fora do escopo por enquanto
IP fixo, DNS, VPN, ponto de acesso (hotspot), redes corporativas e WEP.
