# Plano do Lar

Cada etapa termina com o `main` funcionando. Dentro de uma etapa, as trilhas rodam em paralelo, cada uma num worktree e numa branch própria, e viram um PR revisado antes do merge (ver `AGENTS.md`, seção 8). Uma etapa só começa depois que a anterior foi integrada.

Legenda: ✅ feito · 🔄 em andamento · ⏳ a fazer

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

Próxima: **2f Interface de Arquivos e Terminal** ⏳ (`feature/web-files-terminal`), ligando as janelas às APIs das trilhas 2c e 2d.

## Etapa 3: Apps ⏳
- 3a Motor Docker (`bollard`): contêineres, iniciar/parar/reiniciar, logs, uso de CPU e memória.
- 3b Loja: catálogo em formato próprio, importação de compose no estilo CasaOS, instalar e remover com `docker compose`, atualizações.
- 3c Notificações: central no app, e-mail (`lettre`) e webhooks.
- 3d Configurações: nome do servidor, idioma, tema, papel de parede.
- 3e Interface: janelas de Apps, Loja e Configurações.

## Etapa 4: Sistema ⏳
- 4a Discos: uso, saúde SMART (`smartctl --json`), alertas, montagem de USB.
- 4b Compartilhamentos de rede (Samba).
- 4c Rede e Wi-Fi via NetworkManager (`zbus`), com volta automática se a conexão cair.
- 4d Energia: reiniciar, desligar, agenda, Wake-on-LAN.
- 4e Interface dessas telas.

## Etapa 5: Acesso e dados ⏳
- 5a HTTPS com domínio próprio (`instant-acme`, `rustls`).
- 5b Acesso remoto: Cloudflare Tunnel e Tailscale.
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
