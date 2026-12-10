# 0001. Workspace Cargo em camadas

**Status:** aceita, 10/12/2026.

**Contexto.** O sistema vai crescer para dezenas de recursos (apps, arquivos, rede, backup, fotos). O Lucas pediu clean architecture com responsabilidade única.

**Decisão.** Cinco crates (`domain`, `application`, `infrastructure`, `api`, `server`), dependências apontando para dentro, um módulo por recurso repetido em cada camada, um caso de uso por arquivo e um adaptador por arquivo. Portas são traits com `async-trait`, usadas como `Arc<dyn Porta>`, para manter o estado do axum simples.

**Consequências.** O compilador impede ciclos e inversões entre camadas. O custo é um pouco de código de ligação por recurso; o ponytail limita o resto (nenhuma camada ou abstração além dessas). Se a compilação ficar lenta, `infrastructure` pode ser dividido por recurso.
