# Amostras do catálogo do CasaOS

Os arquivos em `Apps/*/docker-compose.yml` são cópias sem alteração de quatro apps do
[IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore)
(commit `07178f6d2c2797bd93e4260ba72f3ee972b1041e`, de 2026-11-11),
© IceWhale Technology, distribuídos sob a licença Apache-2.0 (texto em `LICENSE`).

Servem só de fixture para os testes do adaptador da Loja (`crates/infrastructure/src/store/`)
e foram escolhidos por cobrirem casos diferentes:

| App | O que cobre |
|---|---|
| `RDTClient` | sem `main`, `release_notes` como texto simples, sem descrição nem tagline |
| `dispatcharr` | portas no formato curto (`"9191:9191"`) |
| `Qui` | dois serviços (app + PostgreSQL), redes e `healthcheck` |
| `DuckDNS` | `network_mode: host`, sem `port_map`, campos vazios, tagline em `pt_BR` |
