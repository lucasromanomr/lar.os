# Lar

Servidor doméstico pessoal em Rust: apps em Docker, arquivos, monitor do sistema, rede e backup, com uma interface web pensada para desktop, iPhone e iPad. Feito para rodar leve num Raspberry Pi 5.

Projeto privado e em início. Inspirado no CasaOS/ZimaOS e no Home io; veja [CREDITS.md](CREDITS.md).

## Rodar

```sh
cargo run -p lar-server            # escuta em 0.0.0.0:3000 (LAR_ADDR para mudar)
curl localhost:3000/api/v1/system/summary
```

## Checar

```sh
scripts/ci.sh    # fmt, clippy, testes, arquitetura, tipos gerados
```

## Estrutura

```
crates/
  domain/          entidades, value objects, portas (traits). Sem I/O.
  application/     casos de uso, um por arquivo
  infrastructure/  adaptadores: /proc, Docker, SQLite, D-Bus...
  api/             rotas HTTP (axum) e DTOs
  server/          binário `lar`: monta tudo e serve
docs/adr/          decisões de arquitetura
.claude/           skills e plugins (ponytail, rust-analyzer) para agentes
```

Detalhes em [docs/architecture.md](docs/architecture.md) e regras para agentes e pessoas em [AGENTS.md](AGENTS.md). O plano em etapas está em [docs/plan.md](docs/plan.md).

## Licença

Por enquanto, todos os direitos reservados. A licença definitiva será escolhida antes de qualquer publicação.
