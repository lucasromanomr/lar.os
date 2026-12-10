# Apps (Docker)

## Objetivo
Rodar, acompanhar e manter os apps do servidor (Jellyfin, Immich, Home Assistant...) em contêineres Docker, com a mesma facilidade de um celular: instalar com um toque, ver se está de pé, abrir, atualizar sem medo e remover sem deixar lixo. Este documento cobre o motor de apps; o catálogo está em [`store.md`](store.md).

## Como os outros fazem
Estudamos três sistemas antes de escrever o nosso.

- **CasaOS e ZimaOS** (IceWhale): o catálogo é um repositório Git com uma pasta por app, cada uma com um `docker-compose.yml` e metadados numa extensão `x-casaos` (id, arquitetura, serviço principal, porta da interface, textos traduzidos). O serviço de apps, em Go, embute a biblioteca do Compose e fala com o Docker pela API. Instalar é baixar as imagens e subir o projeto; atualizar é trocar a tag das imagens pela do catálogo e recriar; tags móveis como `latest` são conferidas pelo digest no registro. Não há volta automática se a versão nova falhar. Dados ficam em `/DATA/AppData/<app>`.
- **umbrelOS**: também um repositório Git, com um `docker-compose.yml` e um manifesto próprio por app. As imagens vêm fixadas por digest `sha256`, o que torna a atualização previsível. Cada app fica atrás de um proxy que exige o login do sistema, e pode ter scripts de gancho (antes de iniciar, depois de instalar) para migrações. Segredos por app são derivados de uma semente do servidor. A licença do catálogo não permite reaproveitar, então ele serve só de referência de comportamento.
- **O que aprendemos**: Compose é o formato que todo mundo entende e que o catálogo do CasaOS já usa; fixar a versão das imagens e guardar a anterior é o que separa uma atualização segura de uma arriscada; ninguém mostra ao usuário, antes de instalar, o que o app vai poder fazer na máquina.

## Decisões do Lar
1. **Docker pela API, direto do Rust.** Listar, iniciar, parar, reiniciar, logs, uso de CPU e memória, baixar imagens e marcar tags usam a Engine API pelo socket local (crate `bollard`). Nada de abrir um processo por clique.
2. **`docker compose` só para subir e derrubar.** Redes, volumes e `depends_on` são o trabalho do Compose; o Lar chama `docker compose -p lar-<id> -f <arquivo> up -d --pull never --wait` e `down` como processo, com argumentos separados (nunca `sh -c`).
3. **O Lar baixa as imagens.** Antes do `up`, cada imagem é baixada pela API, com progresso real por camada (bytes baixados e extraídos). No máximo **2 downloads ao mesmo tempo** no servidor inteiro, para não saturar o cartão ou o SSD do Pi.
4. **Uma tarefa por operação.** Instalar, atualizar e remover viram tarefas de fundo. Cada app tem uma trava: uma segunda operação no mesmo app responde `Conflict` enquanto a primeira não termina. O progresso sai por um canal de broadcast e chega à interface por SSE em `/api/v1/apps/events`.
5. **Atualização com volta.** Antes de atualizar, cada imagem em uso recebe a tag `lar-rollback/<id>-<serviço>:prev` e o compose atual é copiado para `docker-compose.prev.yml`. Se o app não ficar de pé (o `--wait` falha ou estoura o tempo), o Lar volta sozinho para o compose e as imagens anteriores. A última versão anterior fica guardada para um botão **Voltar versão**. Limite conhecido: se o app migrou o próprio banco na versão nova, voltar a imagem não desfaz essa migração.
6. **Permissões antes de instalar.** O compose é lido e o usuário vê o que o app pede: rede do host, modo privilegiado, dispositivos (`/dev/...`), acesso ao socket do Docker, pastas fora de `AppData` e portas publicadas.
7. **Saber quando há atualização.** Para apps da Loja, compara a versão instalada com a do catálogo. Para tags móveis (`latest`, `stable`, `main`...), compara o digest local com o do registro, uma vez por dia em segundo plano.
8. **Estado por eventos, não por consulta.** A lista de apps lê o Docker na hora em que é pedida; para tempo real, o Lar escuta os eventos do Docker (iniciou, parou, morreu, saúde) e repassa pela mesma fila de eventos, sem consultar a cada poucos segundos.

## Onde ficam as coisas
- Compose final: `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` (mais `docker-compose.prev.yml` depois de uma atualização).
- Projeto Compose: `lar-<id>`. Só projetos com esse prefixo **e** registrados no banco são apps do Lar; o resto aparece como "outros contêineres".
- Dados do app: `<LAR_FILES_ROOT>/AppData/<id>/` (com `LAR_FILES_ROOT=/DATA`, o mesmo caminho do CasaOS e do Home io).
- Registro: tabela `apps_installed` (id, nome, ícone, porta e caminho da interface, origem, versão, data de instalação).

## Regras
- `AppId`: letras minúsculas, dígitos e hífens internos, 1 a 48 caracteres. Ele vira nome de pasta e de projeto, então nunca carrega `/`, `..` ou espaço.
- Origem de um app: `store` (com o id no catálogo), `custom` (compose do usuário) ou `imported` (adotado de outro sistema, com o nome dele, como `homeio`).
- Estado do app, a partir dos contêineres do projeto: `running` (todos rodando), `stopped` (nenhum), `partial` (alguns), `restarting` (algum reiniciando, geralmente em laço de falha), `missing` (registrado sem contêiner), `unknown` (Docker fora do ar).
- Iniciar segue a ordem de criação dos contêineres (o Compose cria as dependências primeiro); parar segue a ordem inversa.
- Logs juntam a saída de todos os contêineres do app, cada linha com o serviço e se veio da saída padrão ou de erro; `tail` de 1 a 5000 linhas (padrão 200).
- Uso de CPU é em "% de um núcleo" (4 núcleos ocupados = 400%), calculado como o `docker stats`; memória desconta o cache de arquivos que o kernel pode liberar.

## API
| Rota | O que faz |
|---|---|
| `GET /api/v1/apps` | Apps instalados com estado e contêineres, mais `otherContainers` e `dockerAvailable` |
| `POST /api/v1/apps/{id}/start` · `stop` · `restart` | Ação em todos os contêineres do app; 204 |
| `GET /api/v1/apps/{id}/logs?tail=200` | Últimas linhas em JSON; com `follow=true`, SSE com um evento `log` por linha |
| `GET /api/v1/apps/{id}/stats` | CPU e memória somadas e por contêiner (leva cerca de 1 s) |

## Casos de borda
- Docker ausente ou parado: o servidor sobe normalmente; a lista mostra os apps com estado `unknown` e `dockerAvailable: false`; ações respondem 503 `unavailable`.
- App registrado sem contêineres (removido à mão): estado `missing`; iniciar responde 404.
- Projeto `lar-*` sem registro (sobra de uma remoção interrompida): aparece em "outros contêineres", para nada ficar escondido.

## Fatias
- **Fatia 1 (esta)**: domínio, registro em SQLite, adaptador Docker, lista, iniciar/parar/reiniciar, logs e uso. Tipos `CustomApp` e `AppSource` já definidos para a migração.
- **Fatia 2**: catálogo da Loja (ver `store.md`).
- **Fatia 3**: instalar (da Loja, de compose próprio e importado), atualizar com volta, remover, permissões, conflito de portas, fila de eventos por SSE, checagem diária de atualizações, eventos do Docker.
- **Fatia 4**: telas da Loja e de Apps na interface.
