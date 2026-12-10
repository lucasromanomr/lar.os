# Plano do Lar

Cada etapa termina com o `main` funcionando. Dentro de uma etapa, as trilhas rodam em paralelo, cada uma num worktree e numa branch própria, e viram um PR revisado antes do merge (ver `AGENTS.md`, seção 8). Uma etapa só começa depois que a anterior foi integrada.

Legenda: ✅ feito · 🔄 em andamento · ⏳ a fazer

What each competitor has and what this plan still lacks is in [`benchmark.md`](benchmark.md) (items L1–L26 and differentiators D1–D16).

## Etapa 0: Fundação ✅
Workspace em cinco crates, regra de dependência verificada, primeira fatia (`GET /api/v1/system/summary`), skills e plugins, créditos e ADRs.

## Etapa 1: Base compartilhada ✅
Branch `chore/foundation`, feita em sequência porque todas as trilhas dependem dela.
- `AGENTS.md` completo, `CLAUDE.md` importando-o, este plano, template de PR.
- `DomainError` com as variantes gerais e o mapeamento HTTP com `code`.
- SQLite (`sqlx`, WAL, migrações por timestamp) em `infrastructure/db.rs`, com `db::memory()` para testes.
- `Config` por variáveis `LAR_*`; o servidor serve `web/dist` para caminhos fora da API.
- Estado da API por recurso (`AppState { system: SystemState, ... }`).
- Tipos TypeScript gerados pelo `ts-rs` em `web/src/api/generated/`.
- `scripts/ci.sh` para validação local; GitHub Actions só manual.

## Etapa 2: Núcleo ✅
Integrada em 10/12/2026 (PRs 3 a 8). Servidor completo no teste: 10 MB de RAM em uso, pico de 28 MB, binário de 6,7 MB, interface de 664 KB.

| Trilha | Branch | Entrega | Arquivos próprios |
|---|---|---|---|
| 2a Login | `feature/auth` | Primeiro acesso cria o administrador; login e logout com cookie de sessão; middleware que protege `/api/v1` (menos `/api/v1/auth/*`); limite de tentativas de login | módulos `auth`, migração `auth_*` |
| 2b Monitor | `feature/system-monitor` | CPU por núcleo, memória, discos montados, rede, temperatura, lista de processos; SSE em `/api/v1/system/stream` a cada 2 s | módulo `system` |
| 2c Arquivos | `feature/files` | Raiz `LAR_FILES_ROOT`; listar, baixar com `Range`, enviar em streaming, criar pasta, renomear, mover, lixeira; proteção de caminho | módulo `files` |
| 2d Terminal | `feature/terminal` | Shell num PTY por WebSocket, com redimensionar e encerrar | módulo `terminal` |
| 2e Interface | `feature/web-shell` | `web/` com Vite + React: login, área de trabalho com janelas no desktop, tela inicial e janelas em tela cheia no iPhone/iPad, i18n pt-BR/en, janela de Monitor usando a API | pasta `web/` |

A interface trabalha contra os contratos descritos em `docs/features/` de cada trilha; onde a API ainda não existe, usa dados de exemplo atrás do mesmo cliente (`VITE_MOCK=1`).

A trilha 2f (Arquivos e Terminal na interface) foi absorvida pela etapa 3.

## Etapa 3: Visual estilo macOS, apps e Loja 🔄
Pedido do Lucas em 10/12/2026: interface bem próxima do macOS (janelas, Finder, Ajustes do Sistema), janelas que encaixam ao arrastar, cantos contínuos (squircle) e uma Loja baseada na loja mantida do CasaOS. Tudo escrito do zero (ver `docs/features/desktop.md`).

Fase A, em paralelo:

| Trilha | Branch | Entrega | Arquivos próprios |
|---|---|---|---|
| 3a Área de trabalho | `feature/macos-shell` | Tokens de design claro/escuro, squircle com reserva para WebKit, barra de menus, Dock com ampliação, janelas com semáforos, arrastar com encaixe (metades, quartos, maximizar), redimensionar, Mission Control simples, layout de iPhone/iPad; apps Finder (Arquivos) e Terminal (xterm.js) ligados às APIs | pasta `web/` |
| 3b Apps e Loja | `feature/apps-store` | Docker via `bollard` (lista, iniciar, parar, reiniciar, logs, uso); catálogo da loja do CasaOS (Apache-2.0) baixado e convertido para formato próprio; instalar, atualizar e remover com `docker compose` | módulos `apps` e `store`, migrações `apps_*`/`store_*` |
| 3c Ajustes | `feature/settings` | Nome do servidor, idioma, tema (claro/escuro/automático), cor de destaque, papel de parede (embutidos e enviado), fuso horário | módulo `settings`, migração `settings_*` |

Fase B, depois da fase A integrada:

| Trilha | Branch | Entrega |
|---|---|---|
| 3d Telas | `feature/macos-apps` | Ajustes no estilo Ajustes do Sistema, Loja no estilo App Store, app de Apps instalados, ícones de apps na área de trabalho e no Dock |
| 3e Notificações | `feature/notifications` | Central de notificações, e-mail (`lettre`) e webhooks |

## Etapa 4: Sistema ⏳
- 4a Discos: uso, saúde SMART (`smartctl --json`), alertas, montagem de USB.
- 4b Compartilhamentos de rede (Samba).
- 4c Rede e Wi-Fi via NetworkManager (`zbus`), com volta automática se a conexão cair.
- 4d Energia: reiniciar, desligar, agenda, Wake-on-LAN.
- 4e Interface dessas telas.

## Etapa 5: Acesso e dados ⏳
Acesso remoto e HTTPS começou antes, em 10/12/2026, a pedido do Lucas (thread própria). Visão geral em `docs/features/remote-access.md`; decisão em `docs/adr/0004-gateway-embutido.md`.

| Trilha | Branch | Entrega | Arquivos próprios |
|---|---|---|---|
| 5a.1 Gateway ✅ | `feature/gateway` | Proxy reverso por nome no próprio binário, portão de login, cabeçalhos de segurança, IP real do cliente | módulo `gateway`, migração `gateway_*` |
| 5a.2 Certificados | `feature/certificates` | Ouvinte HTTPS (`rustls`), autoridade local com perfil para iOS, Let's Encrypt (`instant-acme`) por HTTP-01 e DNS-01 na Cloudflare, renovação | módulo `certificates`, migração `certificates_*` |
| 5b.1 Tailscale | `feature/tailscale` | Instalar, login por link ou chave, opções do `up`, certificado `ts.net`, exposições `serve`/`funnel` | módulo `tailscale`, migração `tailscale_*` |
| 5b.2 Túnel Cloudflare | `feature/cloudflare-tunnel` | Conector em contêiner, publicação de nomes pela API (ingress + DNS) | módulo `cloudflare`, migração `cloudflare_*` |
| 5e.1 Telas | `feature/remote-access-ui` | Ajustes › Rede › Acesso remoto, painel de exposição | pasta `web/` (só as telas do recurso) |
- 5c Backup criptografado e agendado, com restauração.
- 5d Segurança da conta: 2FA (TOTP), dispositivos, vários usuários com permissões por pasta.
- 5e Interface dessas telas.

## Etapa 6: Mídia e extras ⏳
- 6a Vídeo e música no navegador (ffmpeg, HLS).
- 6b Fotos com busca e rostos (contêiner de ML do Immich).
- 6c Máquinas virtuais (libvirt).
- 6d MCP com chaves por agente e aprovação de ações.

## Etapa 7: Entrega ⏳
- Instalador e serviço systemd; atualização por binário pronto, com troca atômica e volta automática.
- Verificação de licenças das dependências (`cargo deny`).
- `rust-review` completo antes da primeira versão.
- Importação dos dados do Home io 2.0 (usuários, apps, compartilhamentos, configurações) e troca no Pi do Lucas, com caminho de volta.
