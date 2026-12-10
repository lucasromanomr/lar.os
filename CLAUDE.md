# Lar: regras para agentes

Servidor doméstico pessoal (apps em Docker, arquivos, monitor, rede, backup) em Rust, com interface web. Roda num Raspberry Pi 5 (arm64, 8 GB). Repositório privado do Lucas.

## Idioma e rastro
- Responder ao Lucas em português. Código, nomes, comentários e mensagens de commit em inglês.
- Nunca adicionar `Co-Authored-By: Claude`, "Generated with Claude Code" ou qualquer rastro do Claude em commits, PRs ou textos. Commits com autor `Lucas Romano <3859282+lucasromanomr@users.noreply.github.com>`.
- Nunca criar branches com prefixo `claude/`. Usar `feature/<tema>`, `fix/<tema>`, `chore/<tema>`.

## Reescrita limpa (obrigatório)
- O Home io (doctor-io/homeio) é AGPL-3.0. **Nunca copiar, traduzir linha a linha ou adaptar código, CSS, textos, traduções, ícones ou testes dele.** Pode-se ler para entender o comportamento e descrever o recurso com palavras próprias em `docs/features/`; a implementação parte dessa descrição.
- Código do CasaOS (Apache-2.0) pode ser reaproveitado, mantendo o aviso de copyright e registrando em `CREDITS.md`.
- Dependências: só licenças permissivas (MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0). Nada GPL/AGPL linkado ao binário. Programas externos chamados por processo ou contêiner (ffmpeg, Samba, Immich ML) são aceitos.

## Arquitetura (clean architecture + responsabilidade única)
Workspace Cargo em `crates/`, dependências sempre apontando para dentro:

```
server  ──►  api  ──►  application  ──►  domain
   └──────►  infrastructure  ─────────────►  domain
```

- `domain`: entidades, value objects, erros de domínio e **portas** (traits). Sem I/O, sem tokio, sem axum, sem sqlx.
- `application`: **um caso de uso por arquivo**, uma struct com um `execute`. Recebe portas como `Arc<dyn Porta>`. Sem frameworks.
- `infrastructure`: **um adaptador por arquivo**, cada um implementa uma porta (procfs, Docker, SQLite, D-Bus...).
- `api`: rotas axum finas (um handler por arquivo), DTOs com `serde(rename_all = "camelCase")`, mapeamento de erros em `error.rs`. Nunca serializa tipos de domínio direto.
- `server`: raiz de composição; o único lugar que conhece adaptadores concretos.
- Cada recurso é um módulo com o mesmo nome em todas as camadas (`system`, `apps`, `files`, `auth`...).
- `scripts/check-architecture.sh` falha o CI se uma camada interna depender de uma externa.

## Ponytail dentro da arquitetura
O plugin ponytail está ativo: a menor mudança que resolve tudo. Ele respeita as camadas acima, que são a estrutura pedida; não crie camadas, traits, genéricos, builders ou configurações além delas. Uma porta só existe quando há um adaptador que toca o mundo de fora. Atalho com limite conhecido leva o comentário `// shortcut: <limite>, <quando melhorar>`.

## Rust
- Edição 2024, toolchain fixada em `rust-toolchain.toml`. `unsafe` proibido no workspace.
- Erros: `thiserror` nas bibliotecas, `anyhow` só em `server`. Sem `unwrap`/`expect` fora de testes.
- Dependências declaradas em `[workspace.dependencies]`; crates usam `.workspace = true`.
- Antes de concluir: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `scripts/check-architecture.sh`.
- Testes: unitários junto do código; casos de uso com portas falsas; adaptadores com fixtures (arquivos `/proc` falsos, SQLite em memória); rotas com `tower::ServiceExt::oneshot` em `crates/api/tests/`.
- Build do Pi: `aarch64-unknown-linux-gnu` via `cargo zigbuild` no CI. Nunca compilar no Pi.

## Skills
Ver `.claude/skills/README.md`. Para migrar um recurso: `port-to-rust` (contrato de paridade) + `rust-refactor`. Para revisar: `ponytail-review`, e `rust-review` antes de cada release.
