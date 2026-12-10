# Loja e apps

## Objetivo
Instalar e gerenciar apps em Docker com um clique, a partir de um catálogo grande e mantido, sem depender de outro sistema.

## Fonte do catálogo
- A loja oficial do CasaOS/ZimaOS (`IceWhaleTech/CasaOS-AppStore`, Apache-2.0, ~180 apps, atualizada em 2026) é a fonte padrão. O Lar baixa o arquivo `.tar.gz` da branch `main` (endereço configurável por `LAR_STORE_URL`), lê cada `Apps/<Nome>/docker-compose.yml` e o `category-list.json` e converte para o formato próprio, guardado em cache no disco (`<LAR_DATA_DIR>/store/catalog.json`).
- O download usa o `curl` do sistema (segue proxy e certificados do sistema), só por `https://`, com limite de 1 GB e de tempo. Um endereço `file://` lê um arquivo local (testes, instalação sem rede).
- Ao iniciar sem cache, o Lar baixa o catálogo em segundo plano; depois, só quando pedido (`POST /api/v1/store/refresh`).
- Outras lojas no mesmo formato podem ser adicionadas depois (lista de URLs).
- Créditos em `CREDITS.md`; ícones e capturas vêm dos links do próprio catálogo, não são empacotados.

## Formato próprio de um app (`StoreApp`)
`id` (o `name` do compose em minúsculas ou, sem ele, o nome do diretório; só `[a-z0-9_-]`, porque vira nome de projeto do Compose e de pasta), `name` (título), `tagline` e `description` (preferindo `pt_BR`, depois `en_US`, depois qualquer idioma), `category` (`Others` se faltar), `developer` (ou `author`), `icon`, `screenshots`, `architectures`, `mainService` (`main`, ou o primeiro serviço), `webPort` (`port_map`, senão a primeira porta publicada do serviço principal, senão a primeira porta), `webPath` (`index`, sempre começando com `/`), `ports` (portas publicadas por serviço e protocolo), `compose` (texto original), `version` (tag da imagem principal, `latest` sem tag).

## Instalação
1. Rejeitar apps sem a arquitetura do servidor (`arm64` no Pi). App sem lista de arquiteturas é aceito.
2. Verificar conflito das portas publicadas com as de todos os contêineres existentes (parados também, porque voltam ao iniciar) e com a porta do próprio Lar. Em conflito, responder `409` com uma porta livre sugerida (`port 3004 is already in use, try 3005`); o pedido pode trocar portas com `ports: { "3004": 3005 }`.
3. Recusar se o app já estiver instalado, a menos que a última instalação tenha falhado.
4. Gerar o compose do Lar a partir do original:
   - substituir `$AppID`, `$PUID`, `$PGID` (padrão 1000) e `$TZ` (fuso do servidor), nas formas `$Nome` e `${Nome}`; `$$` e outras variáveis ficam como estão;
   - trocar caminhos de volume no host que começam com `/DATA` pela raiz de arquivos (`<LAR_FILES_ROOT>`), o que leva `/DATA/AppData/` para `<LAR_FILES_ROOT>/AppData/`; o lado do contêiner não muda;
   - aplicar as portas trocadas no item 2.
5. Gravar em `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` e rodar `docker compose --project-name lar-<id> --file <arquivo> pull`, depois `up --detach` (argumentos separados, nunca shell, ambiente limpo para o compose não ler variáveis do Lar).
6. Os passos 5 rodam em segundo plano; o pedido responde `202` na hora. O estado (`pulling`, `starting`, `ready`, `failed` com o motivo) fica na tabela `apps_installed` e é exposto por `GET` e por SSE. Um reinício do servidor no meio marca a tarefa como `failed`.

## Gerenciar
- Lista de apps instalados (registros do Lar mais projetos `lar-*` sem registro) com estado (`running`, `partial`, `stopped`, `missing`), CPU (fatia da máquina toda, 0 a 100), memória sem cache e link de abrir (`http://<host>:<webPort><webPath>`).
- Iniciar, parar e reiniciar todos os contêineres de um app; ver logs de cada contêiner (últimas N linhas, até 5000, ou acompanhando por SSE); atualizar (`pull` + `up --detach` do compose salvo, em segundo plano como a instalação); remover (`down`, com `deleteData=1` também `--volumes` e a pasta `AppData/<id>`, nunca seguindo link).
- Contêineres soltos (fora dos projetos `lar-*`) aparecem numa seção separada, com iniciar, parar, reiniciar e logs.
- O Docker é usado pela linha de comando (`docker ps`, `docker stats`, `docker logs`, `docker compose`), sem cliente HTTP dentro do servidor.

## API
Tudo exige sessão.

| Método e caminho | Resposta |
|---|---|
| `GET /api/v1/store/apps?q=&category=` | `CatalogDto`: apps (resumo, com `supported`), categorias, `refreshedAt`, `arch` |
| `GET /api/v1/store/apps/{id}` | `StoreAppDetailDto`: resumo, descrição, capturas, portas, compose |
| `POST /api/v1/store/refresh` | `RefreshDto`: `appCount`, `refreshedAt` |
| `GET /api/v1/apps` | `InstalledAppDto[]` |
| `POST /api/v1/apps/install` | corpo `InstallRequest` (`appId`, `ports?`); `202` com `AppStatusDto` |
| `GET /api/v1/apps/{id}/status` | `AppStatusDto` |
| `GET /api/v1/apps/{id}/status/stream` | SSE: evento `status` a cada mudança, termina em `ready` ou `failed` |
| `POST /api/v1/apps/{id}/{start\|stop\|restart}` | `204` |
| `POST /api/v1/apps/{id}/update` | `202` com `AppStatusDto` |
| `DELETE /api/v1/apps/{id}?deleteData=1` | `204` |
| `GET /api/v1/apps/containers` | `ContainerDto[]` dos contêineres soltos, com uso |
| `POST /api/v1/apps/containers/{id}/{start\|stop\|restart}` | `204` |
| `GET /api/v1/apps/containers/{id}/logs?tail=200` | `LogsDto` (`lines`) |
| `GET /api/v1/apps/containers/{id}/logs/stream?tail=200` | SSE: evento `line` por linha |

## Casos de borda
- Docker ausente ou parado: a Loja mostra o catálogo; os endpoints de `apps` respondem `503` (`Docker is not available on this machine`).
- Catálogo sem rede: usa o último cache; sem cache, lista vazia com `refreshedAt: null`. Falha ao atualizar mantém o catálogo atual.
- Compose inválido, sem serviços ou com id inválido/repetido: o app é ignorado no catálogo e registrado no log.
- Arquivo de cache danificado: registrado no log e tratado como catálogo vazio.
- Intervalos de portas (`8000-8010:8000-8010`) não entram na checagem de conflito (nenhum app da loja usa hoje).
- Atualizar quando o registro de imagens recusa (por exemplo, limite do Docker Hub): o estado fica `failed` com a mensagem do Compose e os contêineres continuam como estavam.
