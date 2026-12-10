# AGENTS.md: como trabalhar no Lar

Guia único para qualquer agente (Claude Code, Codex, Cursor...) e para pessoas. O `CLAUDE.md` só importa este arquivo.

O Lar é um servidor doméstico pessoal em Rust: apps em Docker, arquivos, monitor do sistema, rede, backup e uma interface web para desktop, iPhone e iPad. O alvo é um Raspberry Pi 5 (arm64, 8 GB). O repositório é privado e pertence ao Lucas Romano.

O plano de trabalho, com etapas e responsáveis, está em [`docs/plan.md`](docs/plan.md). Antes de começar qualquer tarefa, veja em que etapa ela está e o que ela não pode tocar.

---

## 1. Regras que nunca mudam

### Idioma e autoria
- Conversa com o Lucas, documentos em `docs/` e descrições de PR: **português**.
- Código, identificadores, comentários, mensagens de commit e mensagens de log: **inglês**.
- Commits com autor `Lucas Romano <3859282+lucasromanomr@users.noreply.github.com>`. Configure isso no clone antes do primeiro commit.
- **Nenhum rastro de IA**: nada de `Co-Authored-By: Claude`, "Generated with Claude Code", rodapés ou menções em commits, PRs, comentários ou textos.
- Branches: `feature/<tema>`, `fix/<tema>`, `chore/<tema>`, `docs/<tema>`. **Nunca** `claude/...` nem iniciais de agente.
- Mensagens de commit no estilo Conventional Commits: `feat(files): stream downloads with range support`.

### Reescrita limpa (licença)
O Lar se inspira no Home io (doctor-io/homeio, **AGPL-3.0**) e no CasaOS/ZimaOS (IceWhale, CasaOS **Apache-2.0**), mas não herda a AGPL. Por isso:

1. **Nunca** copiar, traduzir linha a linha ou adaptar código, CSS, textos de interface, traduções, ícones, imagens ou testes do Home io. Isso vale também para o fork `lucasromanomr/homeio`.
2. Pode-se usar o Home io para entender **o que** um recurso faz. Antes de implementar, escreva `docs/features/<recurso>.md` com palavras próprias: objetivo, comportamento, regras e casos de borda. A implementação parte desse texto, não do código de lá.
3. Código do CasaOS pode ser reaproveitado, com o aviso de copyright original no arquivo e uma linha em `CREDITS.md`.
4. Dependências só com licença permissiva: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, MPL-2.0. Nada GPL, LGPL ou AGPL linkado ao binário ou empacotado na interface. Programas externos chamados por processo ou contêiner (Docker, ffmpeg, Samba, smartctl, Immich ML) são aceitos.

### Segurança
- O Lar roda como root no servidor. Trate toda entrada vinda da rede como hostil.
- Caminhos de arquivo: sempre resolver dentro de uma raiz permitida e rejeitar `..`, links simbólicos para fora e caminhos absolutos do cliente.
- Processos externos: `tokio::process::Command` com argumentos separados. **Nunca** montar comando com `sh -c` e texto do usuário.
- Segredos (hash de senha, tokens, chaves) nunca vão para logs nem para respostas.
- Senhas com `argon2`; sessões com tokens aleatórios de 32 bytes (`rand`/`getrandom`), guardados como hash no banco.
- `unsafe` é proibido em todo o workspace (`unsafe_code = "forbid"`).

---

## 2. Arquitetura

Clean architecture com responsabilidade única. Workspace Cargo em `crates/`, dependências sempre apontando para dentro:

```
server  ──►  api  ──►  application  ──►  domain
   └──────►  infrastructure  ─────────────►  domain
```

| Crate | Contém | Não pode depender de |
|---|---|---|
| `lar-domain` | Entidades, value objects, `DomainError`, **portas** (traits) | tokio, axum, sqlx, qualquer I/O, outras crates do Lar |
| `lar-application` | Casos de uso: **um por arquivo**, uma struct com `new` e `execute` | axum, sqlx, tokio (exceto em testes), infrastructure, api |
| `lar-infrastructure` | Adaptadores: **um por arquivo**, cada um implementa uma porta; `db.rs` com o SQLite | axum, application, api |
| `lar-api` | Rotas axum (**um handler por arquivo**), DTOs, `error.rs` | infrastructure, sqlx |
| `lar-server` | Raiz de composição: lê `Config`, cria adaptadores, monta casos de uso e o `AppState`, serve HTTP e a interface | (pode tudo) |

`scripts/check-architecture.sh` verifica essas regras e falha se alguma for quebrada.

### Recurso = o mesmo módulo em todas as camadas
Um recurso (`system`, `auth`, `files`, `terminal`, `apps`...) é uma pasta com o mesmo nome em cada crate:

```
crates/domain/src/files/          mod.rs, entry.rs (entidade), file_store.rs (porta)
crates/application/src/files/     mod.rs, list_directory.rs, upload_file.rs ...
crates/infrastructure/src/files/  mod.rs, local_file_store.rs
crates/api/src/files/             mod.rs (FilesState + routes), list.rs, upload.rs ...
crates/api/tests/files.rs         testes de rota
docs/features/files.md            descrição do recurso com palavras próprias
```

### Receita: adicionar um recurso
1. Escreva `docs/features/<recurso>.md`.
2. **Domínio**: entidades e value objects (validação no construtor, newtypes no lugar de `String` solta quando houver regra) e a porta como trait:
   ```rust
   #[async_trait]
   pub trait FileStore: Send + Sync {
       async fn list(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError>;
   }
   ```
   Uma porta só existe quando há algo do mundo de fora (disco, processo, banco, rede, relógio, aleatoriedade) atrás dela.
3. **Aplicação**: um arquivo por caso de uso, recebendo portas como `Arc<dyn Porta>`, com testes usando portas falsas no próprio arquivo.
4. **Infraestrutura**: o adaptador, com testes usando fixtures (`tempfile`, `/proc` falso, `db::memory()`).
5. **API**: em `api/src/<recurso>/mod.rs`, a struct `<Recurso>State` com os casos de uso e `pub fn routes(state: <Recurso>State) -> Router`, que já aplica o próprio estado; handlers recebem `State<<Recurso>State>`, nunca o `AppState` inteiro. Um arquivo por handler com seu DTO (`#[derive(Serialize, TS)] #[serde(rename_all = "camelCase")] #[ts(export)]`). Testes em `crates/api/tests/<recurso>.rs` montam só `Router::new().nest("/api/v1/<recurso>", <recurso>::routes(state))` com portas falsas e usam `tower::ServiceExt::oneshot`.
6. **Registro** (os únicos arquivos compartilhados; mexa só na sua linha):
   - `crates/api/src/state.rs`: um campo `pub <recurso>: crate::<recurso>::<Recurso>State`.
   - `crates/api/src/lib.rs`: `pub mod <recurso>;` e um `.nest("/api/v1/<recurso>", <recurso>::routes(state.<recurso>))` dentro do grupo `protect(...)` (rotas que exigem sessão).
   - `crates/server/src/main.rs`: a montagem do `<Recurso>State`.
   - `crates/*/src/lib.rs`: `pub mod <recurso>;`.
   - `Cargo.toml` da raiz: novas dependências em `[workspace.dependencies]`, em ordem alfabética dentro do bloco.
7. Rode `cargo test` para regenerar os tipos TypeScript e commite `web/src/api/generated/`.

### Erros
- `DomainError` (em `lar-domain`) é o único tipo de erro que atravessa camadas: `Invalid`, `NotFound`, `Conflict`, `Unauthorized`, `Forbidden`, `RateLimited`, `Unavailable`, `Read`, `External`.
- Adaptadores convertem seus erros com `DomainError::external("docker", e)` ou variantes mais específicas.
- `lar-api/src/error.rs` é o único lugar que traduz para HTTP. Corpo de erro: `{ "error": "mensagem", "code": "not_found" }`. Erros 500 nunca mostram detalhes ao cliente; o detalhe vai para o log.
- `thiserror` nas bibliotecas, `anyhow` só em `lar-server`. Sem `unwrap`, `expect` ou `panic!` fora de testes (o clippy avisa).

### Assíncrono
- Runtime `tokio`. Nada bloqueante dentro de `async`: arquivos com `tokio::fs`, trabalho pesado de CPU ou chamadas bloqueantes em `spawn_blocking`.
- Tarefas de fundo recebem um `tokio_util::sync::CancellationToken` ou terminam com o shutdown do servidor.
- Estado compartilhado mutável: prefira mensagens (`mpsc`, `broadcast`, `watch`) a `Arc<Mutex<_>>`.

---

## 3. Convenções de API

- Prefixo `/api/v1/<recurso>/...`. `GET /api/health` fica fora da autenticação.
- JSON em `camelCase`. Números grandes (`u64` de bytes) saem como `number` no TypeScript (`#[ts(type = "number")]`).
- Datas em RFC 3339 UTC (`time` ou `chrono` com serde), durações em segundos inteiros.
- Tempo real: SSE (`axum::response::sse`) para fluxos só de leitura, como métricas; WebSocket só quando o cliente também envia, como o terminal.
- Autenticação: cookie `lar_session` (HttpOnly, SameSite=Strict, Secure quando atrás de HTTPS). Tudo em `/api/v1` exige sessão, exceto `/api/v1/auth/*`.
- Uploads e downloads grandes em streaming; nada de carregar arquivo inteiro na memória.
- Os tipos TypeScript em `web/src/api/generated/` são gerados pelo `ts-rs` ao rodar `cargo test` e nunca editados à mão.

## 4. Banco de dados

- SQLite via `sqlx` (modo WAL, chaves estrangeiras ativas), arquivo `<LAR_DATA_DIR>/lar.db`. Abrir com `lar_infrastructure::db::open`; em testes, `db::memory()`.
- Migrações em `crates/infrastructure/migrations/`, nome `<YYYYMMDDHHMMSS>_<recurso>_<o_que>.sql`, sempre só para frente. Cada recurso cria só as suas tabelas, com o nome do recurso como prefixo (`auth_users`, `auth_sessions`).
- Consultas com `sqlx::query`/`query_as` em tempo de execução e `#[derive(sqlx::FromRow)]` em structs de linha do próprio adaptador; não use as macros `query!` (exigem banco na compilação).
- Linhas do banco nunca saem do adaptador: converta para entidades do domínio.

## 5. Configuração

Tudo por variáveis `LAR_*`, lidas uma vez em `crates/server/src/config.rs`:

| Variável | Padrão | Uso |
|---|---|---|
| `LAR_ADDR` | `0.0.0.0:3000` | Endereço HTTP |
| `LAR_DATA_DIR` | `./data` (produção: `/var/lib/lar`) | Banco e estado |
| `LAR_WEB_DIR` | `web/dist` | Interface compilada |
| `LAR_HTTPS_ADDR` | empty (no HTTPS) (production: `0.0.0.0:443`) | HTTPS listener; certificates per `docs/features/certificates.md` |
| `LAR_FILES_ROOT` | `./data/files` (produção: `/DATA`) | Raiz do recurso de arquivos; nada fora dela é acessível |
| `LAR_SAMBA_CONF` | `./data/samba/lar.conf` (production: `/etc/samba/lar.conf`) | Samba include file that Lar rewrites from its database (shares, Time Machine) |
| `LAR_HOMEIO_ENV` | `/opt/home-server/.env` | `.env` of a Home io install to migrate from (`lar migrate homeio`) |
| `RUST_LOG` | `info` | Nível de log (`tracing`) |

Variável nova: adicione o campo em `Config`, uma linha nesta tabela e um padrão que funcione em desenvolvimento.

## 6. Interface web (`web/`)

- React 19 + Vite + TypeScript 7 estrito, sempre nas versões mais recentes. Componentes com Radix UI (`radix-ui`) e estilo próprio, sem copiar nada do Home io.
- **Design system** em `web/src/design/` (ver [`docs/features/design-system.md`](docs/features/design-system.md)): tokens, squircle, componentes e layouts. Apps importam só de `@/design`; um componente por pasta com `.tsx` + `.module.css`; nada de cor, espaço ou raio fora dos tokens.
- Apps em `web/src/apps/<app>/`, um arquivo por componente, lógica pura em arquivos `.ts` próprios com teste. Shell (área de trabalho, Dock, janelas, tela inicial) em `web/src/shell/`.
- Lint com oxlint (`web/.oxlintrc.json`): no máximo 200 linhas por arquivo e 90 por função, sem `any`, sem `export default`, sem ciclos de import.
- Chamadas à API só por `web/src/api/` (cliente `fetch` fino) usando os tipos gerados.
- Funciona em três formatos: desktop com janelas, iPad e iPhone (toque, safe areas, teclado virtual). Teste em 390, 820 e 1440 px de largura.
- Textos sempre por chaves de tradução (`pt-BR` e `en` de início); nada de texto solto em componente.
- Scripts em `web/package.json`: `dev`, `build`, `typecheck`, `lint`, `test` e `check` (os três juntos).

## 7. Testes

| Camada | Como testar |
|---|---|
| domain | Testes unitários das regras, no próprio arquivo |
| application | Casos de uso com portas falsas (structs que implementam o trait) |
| infrastructure | Fixtures reais: `tempfile`, `/proc` falso, `db::memory()`; nada de mock de sistema de arquivos |
| api | `crates/api/tests/<recurso>.rs` com `router(...)` e `oneshot`, cobrindo sucesso, erro de validação e falta de sessão |
| web | Vitest para lógica; checagem visual com Playwright nas três larguras quando mexer em layout |

Lógica nova não trivial (laço, parser, regra de segurança, dinheiro, caminho de arquivo) sempre sai com teste. Mudança trivial não precisa.

## 8. Fluxo de trabalho

### Checagens
O GitHub Actions está **só manual** por enquanto. Toda validação é local:

```sh
scripts/ci.sh      # fmt, clippy -D warnings, testes, arquitetura, tipos gerados, web
```

Um PR só é aberto com `scripts/ci.sh` passando, e o resultado vai na descrição.

### Branches, worktrees e PRs
- Uma tarefa do plano = uma branch = um PR contra `main`.
- Trabalho em paralelo usa um **git worktree por tarefa** (`git worktree add ../lar-<tema> -b feature/<tema> origin/main`), para nunca disputar o mesmo diretório.
- Cada tarefa mexe só nos arquivos do seu recurso, mais as linhas de registro da seção 2. Conflitos nessas linhas são resolvidos por quem integra, mantendo as duas entradas.
- PR com o template `.github/pull_request_template.md`, em português. Merge por *squash*, depois de revisão.
- Antes de pedir revisão: `rebase` (ou merge) com o `main` mais recente e `scripts/ci.sh` de novo.

### Revisão
- Toda mudança passa por `/ponytail-review` (correção, segurança, carga, testes, excesso de código).
- Antes de qualquer release: `rust-review` (skill da Trail of Bits) no workspace.
- Quem revisa confere também a reescrita limpa: nada que pareça vindo do Home io.

### Definição de pronto
- [ ] `docs/features/<recurso>.md` escrito ou atualizado
- [ ] Código nas camadas certas, um caso de uso / adaptador / handler por arquivo
- [ ] Testes nas quatro camadas quando houver lógica
- [ ] `scripts/ci.sh` verde
- [ ] Tipos TypeScript regenerados e commitados
- [ ] Sem dependência de licença proibida
- [ ] `docs/plan.md` com a tarefa marcada

## 9. Ferramentas de agente

- **Plugins** (`.claude/settings.json`): `ponytail` (menor mudança completa, revisão e auditoria; precisa de `node` no PATH) e `rust-analyzer-lsp`.
- **Skills** (`.claude/skills/`, lista em [`.claude/skills/README.md`](.claude/skills/README.md)):
  - escrever Rust: `rust-best-practices`, `rust-patterns`, `idiomatic-rust`, `ownership-not-clone`
  - erros e async: `rust-errors`, `m06-error-handling`, `rust-async-patterns`, `m07-concurrency`
  - concurrency: `tokio-async-code-review` (with `review-verification-protocol`), `async-rust`, `rust-concurrency`. Use them to write and review any code with `tokio::spawn`, `select!`, locks, channels, atomics or `spawn_blocking`.
  - arquitetura: `clean-architecture`, `hexagonal-architecture`, `solid`
  - web: `domain-web`
  - testes: `rust-testing`
  - migração de recursos: `port-to-rust`, `rust-refactor`
  - revisão e segurança: `m15-anti-pattern`, `rust-review`
  - build do Pi: `rust-cross`
  - interface: `vercel-react-best-practices`, `vercel-composition-patterns`, `vercel-react-view-transitions`, `typescript-advanced-types`, `web-design-guidelines`, `accessibility`
- Quando uma skill contradiz este arquivo, vale este arquivo.

### Ponytail dentro da arquitetura
O ponytail pede a menor mudança que resolve tudo, e ele respeita a estrutura existente. As camadas acima **são** a estrutura pedida: não crie camadas, traits, genéricos, builders, fábricas ou opções além delas. Atalho com limite conhecido leva um comentário:

```rust
// shortcut: lists at most 10k entries per directory; paginate if someone hits it.
```

## 10. Build e entrega

- Toolchain fixada em `rust-toolchain.toml` (Rust 1.97, edição 2024).
- Binário do Pi: `cargo zigbuild --release --target aarch64-unknown-linux-gnu -p lar-server`. **Nunca** compilar no Pi.
- Perfil `release` com LTO fino, `codegen-units = 1` e `strip`.
- Orçamento no Pi: memória em repouso abaixo de 60 MB para o servidor inteiro; meça quando um recurso novo cria tarefas de fundo.
