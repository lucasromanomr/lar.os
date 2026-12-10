# Arquitetura

## Camadas

| Crate | Responsabilidade | Pode depender de |
|---|---|---|
| `lar-domain` | Regras e vocabulário do sistema; portas | `thiserror`, `async-trait` |
| `lar-application` | Casos de uso (um por arquivo) | `lar-domain` |
| `lar-infrastructure` | Adaptadores do mundo real (um por porta) | `lar-domain`, crates de I/O |
| `lar-api` | HTTP: rotas, DTOs, erros HTTP | `lar-application`, `lar-domain`, axum |
| `lar-server` | Raiz de composição e binário `lar` | todas |

O compilador garante a direção das dependências entre crates; `scripts/check-architecture.sh` garante que frameworks não vazem para dentro.

## Fatia de exemplo: resumo do sistema

Um pedido `GET /api/v1/system/summary` atravessa tudo:

1. `api/system/get_summary.rs` recebe o pedido e chama o caso de uso.
2. `application/system/get_system_summary.rs` pede à porta `SystemProbe`.
3. `infrastructure/system/procfs_probe.rs` lê `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo` e `/etc/hostname`.
4. O handler converte `SystemSummary` em `SystemSummaryDto` (JSON camelCase).

Cada recurso novo copia esse formato: entidade e porta no domínio, caso de uso, adaptador, handler e testes em cada camada.

## Mapa de crates previsto

| Área | Crate |
|---|---|
| HTTP, WebSocket, SSE | axum, tower-http |
| Banco | sqlx + SQLite (WAL) |
| Docker | bollard; `docker compose` por processo |
| Terminal | portable-pty |
| Rede, systemd | zbus |
| Discos | `smartctl --json` por processo |
| HTTPS | instant-acme, rustls |
| E-mail, webhooks | lettre, reqwest |
| MCP | rmcp |
| Senhas, 2FA | argon2, totp-rs |
| Imagens | image, fast_image_resize |
| Tipos para a interface | ts-rs ou specta |

## Interface

Aplicação web (React + Vite + TypeScript) em `web/`, escrita do zero, servida como arquivos estáticos pelo binário. Usa só bibliotecas de licença permissiva (Radix, shadcn/ui, xterm.js, hls.js). Ver `docs/adr/0003-interface-web.md`.
