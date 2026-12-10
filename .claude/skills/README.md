# Skills do projeto

Cópias fixadas das skills de Rust e arquitetura mais usadas no [skills.sh](https://skills.sh), lidas antes de entrar aqui. Atualizar é manual: comparar com o upstream, ler o diff, copiar de novo e trocar o commit abaixo.

Instalações contadas no skills.sh em 10/12/2026.

| Skill | Para quê | Origem (commit) | Licença | Instalações |
|---|---|---|---|---:|
| rust-best-practices | Base de Rust idiomático | apollographql/skills (02e1fc5) | MIT | 25.841 |
| rust-async-patterns | tokio, async, cancelamento | wshobson/agents (31c8c6b) | MIT | 23.358 |
| rust-testing | Unitários, integração, async, property tests | affaan-m/ecc (4adeee6) | MIT | 16.163 |
| rust-patterns | Padrões: ownership, traits, erros | affaan-m/ecc (4adeee6) | MIT | 14.073 |
| hexagonal-architecture | Portas e adaptadores | affaan-m/ecc (4adeee6) | MIT | 12.940 |
| m15-anti-pattern | Anti-padrões e code smells | actionbook/rust-skills (5c40d3a) | MIT (README) | 9.787 |
| clean-architecture | Regra de dependência, camadas | wondelai/skills (436074a) | MIT | 8.943 |
| m07-concurrency | Send/Sync, canais, locks | actionbook/rust-skills (5c40d3a) | MIT (README) | 4.185 |
| m06-error-handling | Result, thiserror, anyhow | actionbook/rust-skills (5c40d3a) | MIT (README) | 4.156 |
| solid | SOLID, responsabilidade única, TDD | ramziddin/solid-skills (94978c9) | MIT (README) | 3.879 |
| rust-review | Revisão de segurança (usa vários agentes; rodar antes de release) | trailofbits/skills (c8b8821) | CC BY-SA 4.0 | 3.788 |
| domain-web | axum, middleware, auth | actionbook/rust-skills (5c40d3a) | MIT (README) | 3.772 |
| rust-cross | Compilar para arm64 (Pi 5) | mohitmishra786/low-level-dev-skills (92ded2d) | MIT | 677 |
| rust-refactor | Refatoração e migração incremental | pproenca/dot-skills (cf93c57) | MIT | 342 |
| rust-errors | Tipos de erro e política de panic | rewrite-rs/skills (3401e96) | BSD-3-Clause | 174 |
| ownership-not-clone | Evitar clone/Arc<Mutex> desnecessários | rewrite-rs/skills (3401e96) | BSD-3-Clause | 168 |
| idiomatic-rust | Rust que não parece tradução | rewrite-rs/skills (3401e96) | BSD-3-Clause | 179 |
| port-to-rust | Migração com contrato de paridade | rewrite-rs/skills (3401e96) | BSD-3-Clause | 156 |

### Interface (React + TypeScript)

| Skill | Para quê | Origem (commit) | Licença | Instalações |
|---|---|---|---|---:|
| vercel-react-best-practices | Desempenho e padrões de React (ignorar as partes de Next.js) | vercel-labs/agent-skills (5a37a63) | MIT | 976.819 |
| web-design-guidelines | Revisão de interface: acessibilidade, foco, formulários, toque | vercel-labs/agent-skills (5a37a63) | MIT | 964.393 |
| vercel-composition-patterns | Componentes compostos, sem excesso de props booleanas, APIs do React 19 | vercel-labs/agent-skills (5a37a63) | MIT | 499.680 |
| vercel-react-view-transitions | Animações com View Transitions sem biblioteca | vercel-labs/agent-skills (5a37a63) | MIT | 220.772 |
| typescript-advanced-types | Genéricos, tipos condicionais e mapeados, uniões discriminadas | wshobson/agents (31c8c6b) | MIT | 106.491 |
| accessibility | WCAG 2.2: contraste, teclado, leitores de tela | addyosmani/web-quality-skills (afa8da9) | MIT | 79.815 |

Não existe skill popular de migração TypeScript → Rust; `port-to-rust` e `rust-refactor` cobrem o método. Quando as regras de uma skill conflitarem com o `CLAUDE.md`, vale o `CLAUDE.md`.

Plugins (em `.claude/settings.json`): **ponytail** (DietrichGebert/ponytail, MIT, modo "lazy senior": menor mudança completa) e **rust-analyzer-lsp** (diretório oficial da Anthropic). O ponytail roda hooks em Node, então precisa de `node` no PATH.
