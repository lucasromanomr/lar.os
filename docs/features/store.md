# Loja e apps

## Objetivo
Instalar e gerenciar apps em Docker com um clique, a partir de um catálogo grande e mantido, sem depender de outro sistema.

## Fonte do catálogo
- A loja oficial do CasaOS/ZimaOS (`IceWhaleTech/CasaOS-AppStore`, Apache-2.0, ~180 apps, atualizada em 2026) é a fonte padrão. O Lar baixa o arquivo da branch `main` (endereço configurável por `LAR_STORE_URL`), lê cada `Apps/<Nome>/docker-compose.yml` e converte para o formato próprio, guardado em cache no disco (`<LAR_DATA_DIR>/store/`).
- Outras lojas no mesmo formato podem ser adicionadas depois (lista de URLs).
- Créditos em `CREDITS.md`; ícones e capturas vêm dos links do próprio catálogo, não são empacotados.

## Formato próprio de um app (`StoreApp`)
`id` (o `x-casaos.id` ou o nome do diretório), `name`, `tagline` e `description` (preferindo `pt_BR`, depois `en_US`), `category`, `developer`, `icon`, `screenshots`, `architectures`, `mainService`, `webPort` (porta publicada do serviço principal, `port_map` ou primeira porta), `webPath` (`index`), `compose` (texto original), `version` (tag da imagem principal).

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
- Catálogo sem rede: usa o último cache; sem cache, lista vazia com aviso.
- Compose inválido: o app é ignorado no catálogo e registrado no log.
