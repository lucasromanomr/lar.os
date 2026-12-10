# Créditos

O Lar é um projeto novo, escrito do zero em Rust. Ele se inspira em ideias e recursos de dois projetos, a quem agradecemos:

- **[CasaOS](https://github.com/IceWhaleTech/CasaOS)** e **ZimaOS**, da IceWhale Technology: a ideia de um sistema pessoal de nuvem com loja de apps em Docker. O CasaOS é Apache-2.0; se algum trecho dele for reaproveitado, ele vem com o aviso de copyright e a licença originais, listado aqui.
- **[Home io](https://github.com/doctor-io/homeio)**, do doctor-io: a experiência de desktop no navegador, a organização de recursos e muitas das funções que o Lar pretende oferecer. O Home io é AGPL-3.0, e por isso **nenhum código, estilo, texto ou tradução dele é copiado** para cá: ele serve só como referência de comportamento (ver `docs/adr/0002-reescrita-limpa.md`).

Trechos de terceiros incluídos neste repositório:

| O quê | Origem | Licença |
|---|---|---|
| `.claude/skills/*` | ver `.claude/skills/README.md` | MIT, BSD-3-Clause, CC BY-SA 4.0 |
| `crates/infrastructure/tests/fixtures/casaos/Apps/*/docker-compose.yml` (4 apps, só para testes) | [IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore), © IceWhale Technology | Apache-2.0 (ver `LICENSE` na mesma pasta) |

## CasaOS AppStore
O catálogo de apps da Loja é lido de [IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore), licença Apache-2.0, © IceWhale Technology. O Lar baixa o catálogo em tempo de execução; do repositório só há quatro arquivos de exemplo usados nos testes, listados na tabela acima.
