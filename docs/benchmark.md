# Benchmark: o Lar frente aos outros servidores domésticos

Levantamento de 10/12/2026. Objetivo: saber o que o Lar precisa ter para substituir o Home io 2.0 no Pi do Lucas, e onde ele pode ficar à frente de todos.

Fontes ao final. Versões e datas são as que as fontes mostram nesta data; onde não consegui confirmar algo, está marcado com "?".

## Resumo

1. **O pacote básico virou padrão.** Loja de apps em Docker, HTTPS, acesso remoto, fotos com IA local, GPU para apps, máquinas virtuais e um servidor MCP para agentes de IA: umbrelOS 2.0, ZimaOS 1.8 e Home io 2.0 já têm quase tudo isso. Ter esses itens não diferencia, mas não tê-los desqualifica.
2. **O Lar precisa de todo o Home io 2.0, menos o `name.homeio.me`** (o serviço remoto pago deles). Isso soma uns 70 itens; o Lar tem hoje login, monitor, processos, arquivos (API), terminal e a interface inicial. O plano já cobre a maioria nas etapas 3 a 7, mas faltam 26 itens que não estão em nenhuma etapa (lista na seção 4).
3. **Acesso remoto e HTTPS são obrigatórios e o Lar pode fazer melhor que todos.** Tailscale, Cloudflare Tunnel, domínio próprio com Let's Encrypt, proxy reverso por app e HTTPS na rede local, tudo dentro do próprio binário, sem nginx, Caddy ou Traefik à parte. Nenhum concorrente junta os cinco.
4. **Desempenho é a vantagem que já existe.** O Lar usa 10 MB de RAM; o Home io 2.0 usa cerca de 370 MB (Node + Postgres) e compila no Pi a cada atualização. Os outros também carregam Node, Postgres, MongoDB ou um sistema operacional inteiro.
5. **Onde ninguém chegou:** confiança (linha do tempo com desfazer, atualização de app com volta automática, teste de restauração do backup), automações nativas, painel de exposição à internet, migração de outro sistema e celular como controle remoto. São os diferenciais propostos na seção 5.

## 1. Quem foi comparado

| Sistema | Versão (data) | Base e licença | Para quem | Ponto forte | Ponto fraco |
|---|---|---|---|---|---|
| **Home io 2.0** (upstream) | 2.0.0, dez/2026 | Next.js/Node + PostgreSQL + nginx + serviço de upload em Go; AGPL-3.0 | Quem quer um "desktop" do servidor no navegador | Interface de desktop, pacote 2.0 muito completo, adoção de contêineres soltos | Pesado (≈370 MB em repouso, 1,6 GB instalado), compila no aparelho a cada update, sem layout de celular na web, sem i18n, um usuário só até a 2.2 |
| **umbrelOS** | 2.0.0 (22/09), 2.1.0-beta.4 (08/12) | Sistema completo sobre Debian, Node.js + Docker; licença PolyForm (não comercial) | Leigos com o Umbrel Home ou um Pi | Acabamento, multiusuário, FailSafe (RAID e RAID-Z), Rewind, GPU automática, MCP por agente, apps para Mac/Android/Windows | Pesado em Pi com vários apps (relatos de 85% de RAM no Pi 5), licença restritiva, sem automações |
| **ZimaOS** | 1.8.1 (02/12) | Sistema imutável da IceWhale, serviços em Go; edição grátis e Plus paga (US$ 29) | Donos de hardware Zima e NAS caseiro em x86 | RAID 0/1/5/6, Galeria com busca, atualização A/B, controle de ventoinha, Zima Client | Parte dos recursos pagos, foco em hardware próprio, código não totalmente aberto |
| **CasaOS** | 0.4.15 (dez/2024) | Serviços em Go sobre Debian/Ubuntu; Apache-2.0 | Quem quer algo leve sobre um Linux já instalado | Leve, catálogo grande (a loja teve versão 2.0.0 em jul/2026) | Núcleo parado há quase 2 anos; a IceWhale migrou o esforço para o ZimaOS |
| **Cosmos Server** | 0.24.1 (29/11) | Binário Go + MongoDB; licença própria com partes pagas | Homelab técnico preocupado com segurança | Proxy reverso com HTTPS, SSO/OpenID para qualquer app, VPN Constellation, SmartShield (limite de taxa, bloqueio de bots), backup Restic | Interface técnica, CVE de bypass de autenticação corrigido em 0.22.19 |
| **Runtipi** | 4.12.0 (31/10) | Node + PostgreSQL + fila + Traefik; GPL-3.0 | Um usuário num VPS ou NUC | Update de app com volta se falhar, migrações de app com backup antes, HTTPS local com CA própria; MCP em pesquisa | Sem mobile, monitoramento simples, loja fechada para customização profunda |
| **YunoHost** | 12.x (12.0 em nov/2024) | Distribuição Debian, Python, pacotes nativos (sem Docker); AGPL-3.0 | Auto-hospedagem de e-mail, sites e apps web | SSO e portal do usuário, e-mail completo, catálogo enorme | Evolução lenta, não usa contêineres, sem foco em mídia ou NAS |
| **TrueNAS 26** | beta.2 (jun/2026), estável ainda não confirmada | Debian + ZFS; GPL | NAS sério | ZFS, LXC com GPU, WebShare com busca, proteção contra ransomware, MCP em prévia | Só x86, curva alta, pouco amigável |
| **Unraid** | 7.4.x (2026) | Slackware; pago | NAS caseiro com discos de tamanhos diferentes | Paridade com discos mistos, boot interno desde 7.3, limites de memória por contêiner, API e SSO | Pago, só x86 |
| **Olares** | 2026 | Kubernetes; AGPL-3.0 | IA local em hardware próprio | GPU compartilhada entre nós, agentes com modelos locais, Tailscale/Headscale/Cloudflare/FRP embutidos | Kubernetes num Pi é pesado demais |
| **StartOS** | 0.4.0 (jul/2026) | Distribuição própria; MIT | Bitcoin e privacidade | Backups criptografados, acesso por Tor, StartTunnel (WireGuard próprio) | Catálogo estreito |

Também olhei, sem entrar na matriz: **HexOS** (interface sobre o TrueNAS, com "Buddy Backup" entre amigos), **Pangolin** (túnel com proxy reverso hospedado num VPS próprio, alternativa ao Cloudflare Tunnel) e **Talome** (IA como interface principal).

## 2. Desempenho e entrega

| Sistema | RAM em repouso | Instalação | Como atualiza | Pi (arm64) |
|---|---|---|---|---|
| **Lar** (hoje) | **10 MB** (pico 28 MB) | binário de 6,7 MB + interface de 664 KB | binário pronto, troca atômica com volta (etapa 7) | sim, alvo principal |
| Home io 2.0 | ≈370 MB (Node 224 + Postgres 145, medido) | ≈1,6 GB | `git pull` + build no aparelho; volta se o build falhar | sim |
| umbrelOS | ? (sistema completo + Node; usa zram) | imagem de sistema | imagem OTA | sim |
| ZimaOS | ? (Go, mais leve) | imagem de sistema | A/B com volta | foco x86 |
| CasaOS | baixo (Go) | script sobre Debian | script | sim |
| Cosmos | Go + MongoDB (o Mongo pesa) | contêiner | contêiner | sim |
| Runtipi | Node + Postgres + fila + Traefik | contêineres | CLI | sim |
| YunoHost | médio (Python + nginx + serviços) | distribuição | apt | sim |
| TrueNAS / Unraid | alto (ZFS, VMs) | sistema | imagem | não |

Números com "?" não foram medidos por mim. O orçamento do Lar é ficar abaixo de 60 MB com tudo ligado (`AGENTS.md`, seção 10). Esse número precisa virar argumento visível: um cartão no Monitor mostrando quanto o próprio Lar usa.

## 3. Matriz de funcionalidades

Legenda: ● tem · ◐ parcial ou pago · — não tem · ? não confirmado.
Coluna **Lar**: ✅ feito · 🔄 em andamento · ⏳N planejado na etapa N do `docs/plan.md` · ➕ **não está no plano** (proposta).
Colunas: **H** Home io 2.0 · **U** umbrelOS 2.0/2.1 · **Z** ZimaOS 1.8 · **C** CasaOS · **Co** Cosmos · **R** Runtipi · **Y** YunoHost · **N** TrueNAS/Unraid.

### 3.1 Acesso remoto, HTTPS e exposição (essencial para o Lucas)

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Tailscale: instalar, entrar na tailnet e ver estado pela interface | ● | ◐ (app) | ◐ (app) | — | — | ◐ (app) | — | ◐ (plugin/app) | ⏳5 |
| SSH aceito só pela tailnet | ● | — | — | — | — | — | — | — | ➕ |
| HTTPS dentro da tailnet (certificado `*.ts.net`, `tailscale serve`) | — | — | — | — | — | — | — | — | ➕ |
| Cloudflare Tunnel com token colado na interface | ● | ◐ (app) | ◐ (app) | — | — | ◐ | — | ◐ | ⏳5 |
| Publicar um app num hostname público pelo Tunnel (DNS + regra criados pela API) | ● | — | — | — | — | — | — | — | ➕ |
| Domínio próprio com Let's Encrypt (HTTP-01) | ● | — | ◐ (SSL 1.5) | — | ● | ● | ● | ● | ⏳5 |
| Certificado curinga por DNS-01 (Cloudflare e outros) | ? | — | — | — | ● | ● | — | ◐ | ➕ |
| Proxy reverso embutido, um subdomínio por app | ● (nginx) | ● | — | — | ● | ● (Traefik) | ● | ◐ | ➕ |
| HTTPS na rede local com CA própria (sem aviso do navegador depois de instalar a CA) | — | ● (HTTPS automático) | — | — | ◐ | ● | — | — | ➕ |
| DNS dinâmico (DDNS) | — | — | — | — | ● | — | ● | ◐ | ➕ |
| Servidor WireGuard próprio com QR code para o celular | — | — | — | — | — (VPN Constellation é Nebula) | — | — | ◐ | ➕ |
| App público atrás do login do servidor, com limite por endereço | ● | — | — | — | ● (SmartShield) | — | ● (SSO) | — | ➕ |
| Login único (SSO/OpenID) para os apps instalados | — | — | — | — | ● | — | ● | ◐ (Unraid) | ➕ |
| IP fixo que se desfaz sozinho se o servidor ficar inacessível | ● | — | — | — | — | — | — | — | ⏳4 |
| Wake-on-LAN de outras máquinas | ● | — | — | — | — | — | — | ◐ | ⏳4 |
| Serviço remoto da própria empresa (`name.homeio.me`, relay do Zima) | ● | — | ◐ | — | — | — | — | ◐ (Unraid Connect) | **fora do escopo** |

### 3.2 Núcleo, contas e segurança

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Primeiro acesso cria o administrador | ● | ● | ● | ● | ● | ● | ● | ● | ✅ |
| Assistente de primeira configuração (fuso, disco, acesso remoto, 2FA, primeiro app, restaurar backup) | ● | ● | ● | — | ● | — | ● | ● | ➕ |
| 2FA por TOTP com códigos de reserva | ● | ● | — | — | ● | ● | — | ● | ⏳5 |
| Passkeys (Face ID, Windows Hello) | — | — | — | — | — | — | — | — | ➕ |
| Vários usuários com pasta pessoal e apps compartilhados | — (2.2) | ● | ◐ | — | ● | — | ● | ● | ⏳5 |
| Dispositivos conectados, acessos recentes, senha pedida de novo antes de ação irreversível | ● | ◐ | — | — | — | — | — | ◐ | ⏳5 |
| Aviso de tentativas de login repetidas | ● | — | — | — | ● | — | ● (fail2ban) | — | ⏳5 |
| Exportar e importar as configurações num arquivo com senha | ● | — | — | — | ● | — | ● | ● | ➕ |
| Atualização do próprio sistema com volta automática | ● | ● | ● (A/B) | — | — | — | — | ● | ⏳7 |
| Canal beta de atualização | ● | ● | ● | — | ● | ● | ● | ● | ➕ |
| Interface traduzida (pt-BR) | — | ● (17+) | ● | ● | ◐ | ● | ● | ◐ | ✅ (pt-BR, en) |
| Uso de memória baixo o bastante para Pi de 1 GB | — | — | ? | ● | — | — | ◐ | — | ✅ |

### 3.3 Interface

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Área de trabalho com janelas, Dock, encaixe | ● | ◐ (sem janelas) | ◐ | — | — | — | — | — | 🔄3 |
| Layout de celular e tablet na web | — (só app fechado) | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ✅ (base) / 🔄3 |
| App nativo (iOS/Android) | ● (fechado) | ● (iOS, Mac, Android, Windows) | ● (Zima Client) | — | — | — | — | — | ⏳ (Tauri, sem etapa) |
| Busca global (⌘K) | ● | ● (busca por conteúdo) | ● (Spotlight) | — | — | — | — | — | ➕ |
| Monitor com histórico de 1 h e 1 dia | ● | ● | ● | ◐ | ● | ◐ | — | ● | ◐ (tempo real ✅, histórico ➕) |
| Processos do servidor | ● | — | — | — | — | — | — | ◐ | ✅ |
| Terminal no navegador | ● | ● | ● | ● | ● | — | — | ● | ✅ (API) / 🔄3 |
| Central de notificações, "não perturbe" | ● | ● | ● | ◐ | ● | ◐ | — | ● | ⏳3 |
| Atalhos de link na área de trabalho | ● | ● | — | ● | ● | — | ● | — | ➕ |
| Papel de parede, tema, cor de destaque, relógio 24 h, local do clima | ● | ● | ● | ● | — | — | ◐ | — | 🔄3 |

### 3.4 Apps e Loja

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Loja própria revisada | ● | ● | ● | ● | ● | ● | ● | ● | 🔄3 (catálogo CasaOS) |
| Lojas extras (CasaOS e outras) | ● | ● (community stores) | ● | ● | ● | ● | — | ◐ | 🔄3 |
| App próprio por Compose, URL, `docker run` ou formulário, validado antes de gravar | ● | ◐ | ● | ● | ● | ● | — | ● | ➕ |
| Contêineres que o sistema não instalou: nome, ícone, link, iniciar/parar, logs | ● | — | ● | ◐ | ● | — | — | ● | 🔄3 |
| Logs ao vivo com nível e filtro | ● | ● | ● | ◐ | ● | ● | ● | ● | 🔄3 |
| Atualização automática de apps (desligada por padrão) | ● | ● | ● | — | ● | ◐ | ● | ◐ | ➕ |
| Atualização de app com cópia antes e volta automática se o app não subir | — | — | — | — | — | ● (4.10) | ● (backup antes) | — | ➕ |
| Política de reinício por app, limite de memória, pastas só leitura | ● | — | ◐ | ◐ | ● | — | — | ● (Unraid 7.4) | ➕ |
| Rede do app (própria ou do servidor) | ● | — | ◐ | ◐ | ● | — | — | ● | ➕ |
| GPU passada automaticamente para Jellyfin, Ollama, Immich | ◐ | ● (NVIDIA, AMD, Intel, eGPU) | ◐ | — | ◐ | ◐ | — | ● | ➕ |
| Checagem antes de instalar (arquitetura, RAM, portas) | ◐ | ● | ● | ◐ | — | ◐ | ● | — | 🔄3 (arquitetura e portas) |
| Armazenamento por app (mover app para outro disco, pasta externa) | ◐ | ● | ◐ | — | ◐ | — | — | ● | ➕ |

### 3.5 Arquivos, mídia e fotos

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Gerenciador com upload em streaming, lixeira, mover, renomear | ● | ● | ● | ● | — | — | — | ● | ✅ (API) / 🔄3 |
| Editor de texto e código | ● | ● (2.1: documentos) | ● | ◐ | — | — | — | ◐ | ➕ |
| Prévia de PDF e imagens | ● | ● | ● | ◐ | — | — | — | ◐ | 🔄3 |
| Links de compartilhamento | ● | ◐ | ● (1.8.1) | — | — | — | — | ● (WebShare) | ➕ |
| Vídeo e música no navegador (ffmpeg, HLS), música que segue tocando | ● | ● | ● | ◐ | — | — | — | — | ⏳6 |
| Fotos com rostos, mapa e busca por conteúdo | ● | ● | ● | — | — | — | — | — | ⏳6 |
| Importar fotos de um pendrive, copiar o pendrive inteiro | ● | — | ◐ | — | — | — | — | ◐ | ➕ |
| Google Drive como local no gerenciador | ● | ◐ (em breve) | ● | — | — | — | — | — | ➕ |
| Sincronizar com Dropbox, OneDrive, iCloud, WebDAV (rclone) | — | ● | ● | — | — | — | — | ● (Cloud Sync) | ➕ |
| Busca por nome e conteúdo, indexada | ◐ | ● | ● | — | — | — | — | ● | ➕ |
| Compartilhamento Samba | ● | ● | ● | ● | — | — | ◐ | ● | ⏳4 |
| Time Machine pela rede | — | ● | ● | — | — | — | — | ● | ➕ |
| Montar compartilhamento SMB/NFS de outra máquina | ● | ● | ● | ● | ◐ | — | — | ● | ➕ |
| Servir WebDAV (montar o Lar como drive no Finder/Explorer) | — | ◐ (app Mac) | ◐ (Zima Client) | — | — | — | ◐ | ● | ➕ |

### 3.6 Discos, rede e hardware

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Listar, particionar, formatar, montar e apagar discos | ● | ● | ● | ◐ | ◐ | — | — | ● | ⏳4 |
| Saúde SMART com alertas | ● | ● | ● | — | — | — | — | ● | ⏳4 |
| USB: montar, ejetar, formatar | ● | ● | ● | ● | — | — | — | ● | ⏳4 |
| Juntar discos com tolerância a falha (RAID, MergerFS + SnapRAID) | — | ● (FailSafe, RAID-Z) | ● (RAID 0/1/5/6) | — | ● (MergerFS + paridade) | — | — | ● | ➕ |
| Wi-Fi e cabo, conexão principal, DNS e hostname | ● | ● | ● | — | — | — | ◐ | ● | ⏳4 |
| Controle de ventoinha, temperatura por sensor | ◐ | ◐ (limites térmicos Intel) | ● | ◐ | — | — | — | ● | ➕ |
| Reiniciar, desligar, agendar | ● | ● | ● | ● | ● | ● | ● | ● | ⏳4 |
| Máquinas virtuais (Home Assistant OS em poucos cliques, USB passado) | ● | ● | ● | — | — | — | — | ● | ⏳6 |
| Contêineres LXC | — | — | — | — | — | — | — | ● | — (sem plano) |

### 3.7 Backup

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Backup agendado e restauração (banco, configurações, apps) | ● | ● | ● | — | ● | ● | ● | ● | ⏳5 |
| Criptografado, para compartilhamento de rede | ● | ● | ● | — | ● | — | — | ● | ⏳5 |
| Criptografado para S3, B2, SFTP (Restic ou Kopia) | — | ◐ | ◐ | — | ● | — | ◐ | ● | ⏳5 |
| Versões com linha do tempo e restauração no lugar (Rewind) | — | ● | — | — | ◐ | — | — | ● (snapshots) | ➕ |
| Perfis de backup e pastas excluídas (feito no fork) | ◐ (fork) | — | — | — | — | — | — | ● | ➕ |
| Teste de restauração automático | — | — | — | — | — | — | — | — | ➕ |
| Backup entre amigos (um guarda o do outro) | — | — | — | — | — | — | — | ◐ (HexOS, previsto) | ➕ |

### 3.8 Notificações, automação e IA

| Funcionalidade | H | U | Z | C | Co | R | Y | N | Lar |
|---|---|---|---|---|---|---|---|---|---|
| Notificações por e-mail (SMTP) e webhooks (Discord, Slack, Home Assistant) | ● | ◐ | ◐ | — | ● | — | ● (e-mail) | ● | ⏳3 |
| Horário de silêncio | ● | — | — | — | — | — | — | — | ⏳3 |
| Tarefas agendadas (comando, reiniciar app, backup, atualizar imagens) | ● | — | — | — | ● | — | — | ● (cron/User Scripts) | ➕ |
| Automações "quando isto, faça aquilo" | — | — | — | — | — | — | — | ◐ (plugin) | ➕ |
| Servidor MCP com chave de leitura e de ação, aprovação a cada ação | ● | ● (token por agente) | — | — | — | ◐ (pesquisa) | — | ◐ (prévia) | ⏳6 |
| Busca semântica em arquivos e fotos | ◐ (fotos) | ● | ● | — | — | — | — | ● | ⏳6 (fotos) |
| Agente embutido que diagnostica e propõe correção | — | — | — | — | — | — | — | — | ➕ |

## 4. O que falta no plano para cobrir o Home io 2.0 e o essencial

Itens que o Home io 2.0 tem (ou que o Lucas pediu como essenciais) e que **não estão em nenhuma etapa** do `docs/plan.md`. Esforço: **P** dias, **M** 1 a 3 semanas, **G** mais de um mês.

| # | Item | Frente | Esforço | Observação técnica |
|---|---|---|---|---|
| L1 | Proxy reverso embutido no binário, um subdomínio por app | Acesso remoto/HTTPS | M | `hyper` + `rustls` dentro do `lar-server`; sem nginx nem Caddy. Rotas vêm dos apps instalados |
| L2 | Certificado curinga por DNS-01 (Cloudflare primeiro) | Acesso remoto/HTTPS | P | `instant-acme` já suporta; token do Cloudflare guardado criptografado |
| L3 | HTTPS na rede local com CA própria e botão "instalar certificado" para iPhone/Mac | Acesso remoto/HTTPS | P | `rcgen` gera a CA; perfil `.mobileconfig` para o iPhone |
| L4 | Publicar app no Cloudflare Tunnel (DNS + regra de entrada pela API) | Acesso remoto/HTTPS | P | `cloudflared` como processo ou contêiner; regra curinga sempre por último |
| L5 | Tailscale: SSH só pela tailnet e HTTPS `*.ts.net` (`tailscale serve`/`cert`) | Acesso remoto/HTTPS | P | Chamadas ao CLI com argumentos separados; chave de autenticação em arquivo 0600 |
| L6 | App público atrás do login do Lar (forward auth) com limite por endereço | Acesso remoto/HTTPS | M | Fica no proxy do L1. O cookie `lar_session` nunca vai para os subdomínios dos apps: o proxy emite um cookie próprio por app, de escopo restrito (só libera aquele app), e remove cookies do Lar antes de encaminhar o pedido |
| L7 | DDNS (Cloudflare, DuckDNS) | Acesso remoto/HTTPS | P | Tarefa de fundo com `CancellationToken` |
| L8 | Assistente de primeira configuração | Interface + núcleo | M | Junta fuso, disco, acesso remoto, 2FA, primeiro app e restaurar backup |
| L9 | Exportar e importar configurações com senha | Núcleo | P | `age` ou AES-GCM; inclui lojas extras, atalhos, túneis |
| L10 | Canal beta de atualização | Núcleo | P | Junto com a etapa 7 |
| L11 | Busca global ⌘K (apps, arquivos, ajustes) | Interface | M | Índice de arquivos em SQLite FTS5 |
| L12 | Histórico do Monitor (1 h e 1 dia) | Núcleo | P | Amostra a cada 5 s em anel na memória; cabe no orçamento de RAM |
| L13 | Atalhos de link na área de trabalho | Interface | P | Nome, endereço, ícone opcional |
| L14 | App próprio por Compose, URL, `docker run` ou formulário | Apps/Loja | M | Validar antes de gravar; conferir conflito de portas |
| L15 | Atualização automática de apps, política de reinício, limite de memória, pastas só leitura, rede do app | Apps/Loja | M | Tudo vira campos do app instalado, gravados no YAML do compose (`restart`, `mem_limit`, volumes `:ro`, `network_mode`) |
| L16 | GPU passada para apps (NVIDIA, AMD, Intel; no Pi, `/dev/dri` e V4L2) | Apps/Loja | M | Detectar e injetar `devices`/`runtime` no compose |
| L17 | Links de compartilhamento de arquivo | Disco/ajustes (arquivos) | P | Token aleatório com validade, senha opcional |
| L18 | Importar fotos do pendrive e copiar o pendrive inteiro | Disco/ajustes | P | Junto com 4a |
| L19 | Google Drive como local no Arquivos | Disco/ajustes (arquivos) | M | Ou entra no L20 via rclone |
| L20 | Montar SMB/NFS de outra máquina | Disco/ajustes | P | `mount` com argumentos separados, credencial em arquivo 0600 |
| L21 | Tarefas agendadas | Núcleo | M | Base para as automações (D3) |
| L22 | Time Machine pela rede | Disco/ajustes | P | Opção no Samba (4b) |
| L23 | Música que segue tocando, miniaturas de PDF | Interface | P | Junto com 6a |
| L24 | Migração do Home io 2.0 completa (não só usuários e apps: atalhos, túneis, lojas, notificações, backups) | Migração | M | Ler o banco do Home io e o `.env`; testar no Pi com caminho de volta |
| L25 | Servidor WireGuard com QR code para o celular | Acesso remoto/HTTPS | M | `wg` e `ip` como processos externos com argumentos separados; chaves em arquivo 0600 |
| L26 | Editor de texto e código no Arquivos | Interface | M | CodeMirror (MIT) carregado sob demanda; salvar com checagem de versão |

## 5. Onde o Lar pode ficar à frente

Lacunas que **nenhum concorrente cobre bem**, priorizadas por valor e esforço. A ordem respeita dependências: a linha do tempo e a volta automática vêm antes de deixar uma IA agir.

| # | Diferencial | O que é | Quem chega perto | Valor | Esforço | Frente |
|---|---|---|---|---|---|---|
| D1 | **Leve de verdade** | Tudo rodando em menos de 60 MB, cabendo num Pi de 1 GB ou num Pi Zero 2; cartão no Monitor com o consumo do próprio Lar | CasaOS (mas parado) | Alto | P (já está feito, falta mostrar) | Núcleo |
| D2 | **Linha do tempo com desfazer** | Registro único de toda mudança (instalação, edição de compose, ajuste, update, ação de agente), com quem fez, o que mudou e botão Desfazer quando der | Ninguém | Alto | M | Núcleo |
| D3 | **Update de app com volta automática** | Antes de atualizar, copia volumes e compose; se o app não ficar saudável em N minutos, volta sozinho e avisa | Runtipi (parcial) | Alto | M | Apps/Loja |
| D4 | **Acesso remoto em um lugar só** | Uma tela "Acesso de fora" que junta Tailscale, Cloudflare Tunnel, domínio próprio, WireGuard e DDNS, com um teste "consigo abrir de fora?" e o estado de cada caminho | Ninguém junta os cinco | Alto | M (somando L1–L7 e L25) | Acesso remoto/HTTPS |
| D5 | **Painel de exposição** | Responde "o que está aberto para a internet?": portas publicadas, hostnames do túnel, apps sem login na frente, senhas padrão, imagens com CVE (Trivy/Grype por contêiner), com botão de correção | Cosmos (parcial) | Alto | M | Acesso remoto/HTTPS |
| D6 | **Teste de restauração automático** | Todo mês restaura o backup num diretório temporário, sobe os apps isolados e confere que respondem; manda relatório | Ninguém | Alto | M | Núcleo (backup) |
| D7 | **Migrar de qualquer um** | Importa Home io, CasaOS, umbrelOS e Runtipi lendo os contêineres e volumes existentes, sem reinstalar | Home io adota contêineres soltos | Alto | M | Migração |
| D8 | **Automações "quando, então"** | Gatilhos (disco acima de 90%, app caiu, backup falhou, horário, webhook, celular entrou na rede) e ações (parar app, rodar tarefa, notificar, chamar webhook) | Ninguém nativo | Alto | M | Núcleo + Interface |
| D9 | **Celular como controle remoto** | Push com ações (aprovar o agente, reiniciar app, adiar update), widgets, Atalhos da Siri, via Tauri | Umbrel e Zima têm app, sem ações | Médio | M a G | Interface |
| D10 | **Passkeys e login único para os apps** | Entrar com Face ID; proteger qualquer app com o mesmo login (aproveita o L6) | Cosmos e YunoHost têm SSO; passkey, ninguém | Médio | M | Núcleo + Acesso remoto |
| D11 | **Agente com escopo por app e modo ensaio** | Chave MCP limitada a apps ou pastas; modo que mostra o que o agente faria sem executar; tudo registrado no D2 | Umbrel (token por agente, sem ensaio) | Médio | M | Núcleo |
| D12 | **Saúde em linguagem simples** | Cartão na tela inicial com frases curtas ("2 apps sem backup", "disco 3 esquenta à noite") e um botão Resolver em cada uma | Parcial em todos | Médio | P a M | Interface |
| D13 | **Energia e custo em reais** | Consumo estimado ou lido de tomada inteligente, custo mensal pela tarifa, spin-down de discos | Unraid (spin-down) | Médio | P a M | Disco/ajustes |
| D14 | **Copiloto embutido** | Chat no próprio Lar (Ollama local ou chave própria) que lê métricas, logs e a linha do tempo, explica e propõe correção com aprovação | Talome | Médio | G | Núcleo + Interface |
| D15 | **Backup entre amigos** | Dois servidores Lar guardam o backup criptografado um do outro pela tailnet | HexOS (prometido) | Médio | M | Núcleo (backup) |
| D16 | **Catálogo brasileiro** | Seção da loja com apps e guias úteis no Brasil, tudo em português | Ninguém | Baixo | P | Apps/Loja |

### Sequência sugerida

1. **Agora (etapa 3 em andamento):** D1 (cartão de consumo), L13 atalhos, L12 histórico do Monitor, L14 e L15 na Loja.
2. **Etapa 5 antecipada para logo depois da 3**, porque o Lucas disse que é essencial: L1–L7 e L25 juntos como D4, mais 2FA. Ficam prontos antes de discos e rede.
3. **Rede de segurança:** D2 linha do tempo, D3 update com volta, D6 teste de restauração.
4. **Etapa 4** (discos, Samba, Wi-Fi), incluindo L17, L18, L20, L22 e D13.
5. **Segurança e automação:** D5, D8 (sobre L21), D10.
6. **Mídia, fotos, VMs e MCP** (etapa 6), com D11.
7. **Entrega e migração** (etapa 7), com D7 e L24.
8. **Depois:** D9, D14, D15, D16.

## 6. Fora do escopo

- **Serviço remoto pago próprio** (`name.homeio.me`, relay do Zima, Unraid Connect): o Lucas pediu para deixar de fora. Tailscale e Cloudflare Tunnel cobrem o mesmo caso sem servidor nosso.
- **Sistema operacional próprio com atualização A/B** (ZimaOS, umbrelOS): o Lar roda sobre Raspberry Pi OS/Debian; a troca atômica do binário com volta dá o mesmo resultado para o que é nosso.
- **ZFS e LXC** (TrueNAS): pesados para o Pi; MergerFS + SnapRAID ou `mdadm` atendem o caso doméstico, se o Lucas quiser pool de discos.
- **Kubernetes** (Olares): não cabe no orçamento de memória.

## Fontes

- Home io 2.0: `CHANGELOG.md` e `ROADMAP.md` do upstream (lidos no fork `lucasromanomr/homeio`, só para entender os recursos); medições de RAM feitas no projeto.
- umbrelOS: [releases no GitHub](https://github.com/getumbrel/umbrel/releases) (2.0.0 a 2.1.0-beta.4); [relato de 85% de RAM no Pi 5](https://community.umbrel.com/t/rpi-5-8gb-ram-running-all-time-at-85/23508); [guia de desempenho](https://umbrel.com/support/troubleshooting/performance-troubleshooting).
- ZimaOS: [releases no GitHub](https://github.com/IceWhaleTech/ZimaOS/releases) (1.7.0 a 1.8.1); [1.8 no Notebookcheck](https://www.notebookcheck.com/ZimaOS-1-8-bringt-eine-private-Google-Fotos-Alternative-auf-das-eigene-NAS.1425206.0.html); [1.5 vira pago](https://www.notebookcheck.net/ZimaOS-1-5-0-goes-paid-community-reacts-with-dissapointment.1122850.0.html).
- CasaOS: [situação do desenvolvimento (página da Zima)](https://shop.zimaspace.com/pt/pages/is-casaos-abandoned-development-status).
- Cosmos: [releases](https://github.com/azukaar/Cosmos-Server/releases); [documentação de URLs e proxy](https://cosmos-cloud.io/docs/urls); [CVE-2026-49446](https://osv.dev/vulnerability/CVE-2026-49446).
- Runtipi: [releases](https://github.com/runtipi/runtipi/releases) (4.10.2 a 4.12.0).
- YunoHost: [12.0 no AlternativeTo](https://alternativeto.net/news/2024/11/yunohost-12-0-released-with-debian-12-base-and-reworked-sso-system-and-user-portal).
- TrueNAS: [26 BETA.2](https://www.truenas.com/blog/truenas-26-beta2-next-step/); [planos para 2026](https://www.truenas.com/blog/truenas-plans-for-2026).
- Unraid: [notas da 7.4.0](https://docs.unraid.net/unraid-os/release-notes/7.4.0/); [7.3.0 no Notebookcheck](https://www.notebookcheck.net/Unraid-OS-7-3-0-comes-with-critical-security-updates-and-a-setup-wizard-redesign.1295625.0.html).
- Olares: [README](https://github.com/beclab/olares). StartOS: [documentação](https://docs.start9.com/). HexOS: [notas de 13/05/2026](https://docs.hexos.com/release-notes/command-deck/2026-05-13.html). Pangolin: [comparação com Cloudflare Tunnel e Tailscale](https://contabo.com/blog/pangolin-vs-cloudflare-tunnels-vs-tailscale/).
- Análises anteriores do projeto: "Home io: lacunas frente ao Umbrel e ao ZimaOS" (09/12/2026) e "Home io: ideias de diferencial" (10/12/2026).
