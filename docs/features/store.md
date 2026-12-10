# Loja e apps

## Objetivo
Instalar e gerenciar apps em Docker com um clique, a partir de um catálogo grande e mantido, sem depender de outro sistema.

## Fonte do catálogo
- A loja oficial do CasaOS/ZimaOS (`IceWhaleTech/CasaOS-AppStore`, Apache-2.0, ~180 apps) é a fonte padrão. O Lar baixa o **zip de release** da loja (`https://github.com/IceWhaleTech/CasaOS-AppStore/releases/latest/download/main.zip`, ~1,5 MB, só com os `docker-compose.yml` e as listas), configurável por `LAR_STORE_URL`.
- Por que não o `.tar.gz` da branch `main`: ele traz todas as imagens do repositório e passa de 250 MB. Ele continua aceito: qualquer `.zip` ou `.tar.gz` no formato do CasaOS funciona (o formato é reconhecido pelos primeiros bytes), inclusive o zip de uma branch de outra loja no mesmo formato.
- Do arquivo o Lar lê só `.../Apps/<Pasta>/docker-compose.yml` (ou `.yaml`) e, fora de `Apps/`, `category-list.json`, `featured-apps.json` e `recommend-list.json` (o mais próximo da raiz, se houver mais de um). O resto é ignorado.
- Créditos em `CREDITS.md`; ícones e capturas vêm dos links do próprio catálogo, não são empacotados.

## Formato próprio de um app (`StoreApp`)
| Campo | De onde vem |
|---|---|
| `id` | Nome da pasta em `Apps/`, normalizado para `[a-z0-9-]` (até 63 caracteres; `Node-RED` vira `node-red`, `llama.cpp` vira `llama-cpp`). É o mesmo nome que as listas de destaques usam, e serve como nome de projeto do Compose e segmento de URL. |
| `sourceAppId` | `x-casaos.id` original (`org.icewhale.jellyfin`), guardado para reconhecer apps instalados pelo CasaOS numa migração. |
| `storeId` | Fonte do app (`casaos`). |
| `name` | `title` em inglês; sem título, o nome da pasta. |
| `tagline`, `description`, `releaseNotes` | Texto por idioma. Inglês: `en_US`, depois `en_GB`, depois qualquer idioma presente. Português: `pt_BR`, depois `pt_PT`. Texto simples (sem idiomas) vale como inglês. A API escolhe pelo `lang` e cai para o inglês. |
| `category`, `developer`, `author`, `icon`, `thumbnail` | Campos de mesmo nome em `x-casaos` (vazio quando faltam). |
| `screenshots` | `screenshot_link` (ou `screenshot`). |
| `architectures` | `architectures`, em minúsculas. Lista vazia é tratada como "roda em qualquer uma". |
| `mainService` | `x-casaos.main`; se faltar: o único serviço, o que publica a porta web, ou o primeiro em ordem alfabética. Um `main` que não existe em `services` invalida o app. |
| `webPort` | `port_map` quando é um número; senão a primeira porta publicada do serviço principal, no formato longo (`published: "8097"`) ou curto (`"8080:80"`, `"127.0.0.1:8080:80/tcp"`). Faixas (`"9000-9010:..."`) e portas só de contêiner não contam. Sem nenhuma (por exemplo `network_mode: host` sem `port_map`), fica vazio. |
| `webPath` | `index`, sempre começando com `/`; padrão `/`. |
| `version` | `x-casaos.version`; senão a tag da imagem do serviço principal; senão `latest`. |
| `updatedAt` | `update_at`, como o catálogo escreveu (geralmente `AAAA-MM-DD`). |
| `compose` | O texto original do arquivo, sem mudança. A instalação parte dele. |

Regras do catálogo como um todo:
- Apps com o mesmo `id` (duas pastas que normalizam igual): fica o primeiro.
- Apps ordenados por nome, sem diferenciar maiúsculas nem acentos.
- Destaques e recomendados que apontam para app inexistente são descartados.
- Categorias seguem a ordem de `category-list.json` (o campo `font` vira o ícone); categorias usadas por apps mas ausentes da lista vão ao fim, sem ícone; categorias sem nenhum app não aparecem.
- YAML lido com `serde-saphyr` (âncoras e `<<` aceitos; chaves duplicadas rejeitadas, como o próprio Docker Compose faz).

## Atualização do catálogo
- Ao iniciar, uma tarefa de fundo carrega o cache do disco (`<LAR_DATA_DIR>/store/catalog.json`) e logo pede o catálogo à fonte; depois repete a cada 24 h. Ela para no desligamento do servidor.
- O pedido leva `If-None-Match` com o ETag do catálogo guardado; resposta `304` significa "nada mudou" e nada é baixado nem convertido.
- O download vai em streaming para um arquivo temporário sem nome em `<LAR_DATA_DIR>/store/` (some sozinho), nunca inteiro na memória, com limite de 512 MB; a conversão roda numa thread de bloqueio.
- Limites contra arquivos hostis: no máximo 1 MiB por `docker-compose.yml` ou lista (maiores são ignorados com aviso no log), 2 GiB descompactados no `.tar.gz`, tempo de conexão de 20 s, 60 s sem dados e 15 min no total.
- Compose inválido: o app é ignorado e registrado no log; o resto do catálogo segue. Um arquivo sem nenhum app válido (página de erro, URL errada) é tratado como falha.
- Falha de rede ou de conversão nunca apaga nem troca o cache: a Loja continua com o último catálogo bom, e `POST /api/v1/store/refresh` responde erro.
- O cache é gravado de forma atômica (arquivo temporário e `rename`), uma escrita por vez, e mantido em memória. Ao ler, cada app passa de novo pelas regras do domínio; um cache ilegível ou de formato antigo é ignorado e baixado de novo.
- Só aparecem na Loja os apps da arquitetura do servidor (`arm64` no Pi); o detalhe de um app por `id` funciona para qualquer um.

## API
Todas exigem sessão. `lang` aceita `pt-BR` (padrão) ou `en`; outro valor dá `400`.

| Rota | O que devolve |
|---|---|
| `GET /api/v1/store?lang=` | Início da Loja: destaques, recomendados, categorias com contagem, total de apps e `fetchedAt` (`null` se nunca houve catálogo). |
| `GET /api/v1/store/apps?category=&q=&lang=` | Lista leve (sem descrição nem compose), por nome. `category` sem diferenciar maiúsculas; `q` procura em nome, tagline (inglês e português) e desenvolvedor, sem diferenciar maiúsculas nem acentos. |
| `GET /api/v1/store/apps/{id}?lang=` | Tudo sobre um app, com descrição, notas da versão, capturas e o compose original. `404` se não existe; `400` se o `id` é inválido. |
| `GET /api/v1/store/categories` | Categorias com a quantidade de apps para este servidor. |
| `POST /api/v1/store/refresh` | Atualiza agora. Responde `changed`, `appCount` e `fetchedAt`. |

## Instalação
1. Rejeitar apps sem a arquitetura do servidor (`arm64` no Pi).
2. Substituir variáveis do compose: `$AppID`, `$PUID`, `$PGID` (padrão 1000), `$TZ` (fuso do servidor), mais `$WEBUI_PORT` e similares quando declaradas.
3. Trocar `/DATA/AppData/` pela raiz de dados dos apps (`<LAR_FILES_ROOT>/AppData/`).
4. Verificar conflito de portas publicadas com contêineres existentes; sugerir outra porta livre.
5. Gravar em `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` e rodar `docker compose -p lar-<id> -f <arquivo> up -d` (argumentos separados, nunca shell).
6. Estado acompanhado por tarefa: baixando imagens, iniciando, pronto ou erro, exposto por SSE.

## Gerenciar
- Lista de apps instalados (projetos `lar-*`) com estado, CPU, memória e link de abrir (`http://<host>:<webPort>/<webPath>`).
- Iniciar, parar, reiniciar, ver logs, atualizar (`pull` + `up -d`), remover (com opção de apagar dados).
- Contêineres soltos (fora do Lar) aparecem numa seção separada, só com iniciar/parar/logs.

## Casos de borda
- Docker ausente ou parado: a Loja mostra o catálogo e explica que o Docker precisa estar instalado; endpoints de ação respondem `Unavailable`.
- Catálogo sem rede: usa o último cache; sem cache, lista vazia e `fetchedAt: null`, que a interface mostra como aviso.
- Compose inválido: o app é ignorado no catálogo e registrado no log.
