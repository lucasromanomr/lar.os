# Arquivos

## Objetivo
Dar ao Lucas um gerenciador de arquivos no navegador para a pasta de dados do servidor: ver o que há em cada pasta, baixar e assistir arquivos, enviar arquivos grandes do celular ou do computador, organizar (criar pasta, renomear, mover) e apagar com segurança, podendo voltar atrás pela lixeira.

## Raiz
- Tudo acontece dentro de uma única pasta raiz, `LAR_FILES_ROOT` (padrão `./data/files`; no Pi, `/DATA`). Ela é criada na partida se não existir.
- O cliente só fala em **caminhos relativos** à raiz, separados por `/`. O caminho vazio é a própria raiz.

## Regras de caminho (o coração do recurso)
O servidor roda como root, então um caminho mal resolvido seria uma porta aberta para o sistema inteiro. Por isso há duas barreiras:

1. **Forma do caminho** (domínio, sem tocar no disco). Um caminho é recusado com `400 invalid` quando:
   - começa com `/` (absoluto);
   - tem um trecho `..` ou `.`;
   - tem trecho vazio (`a//b`);
   - contém o caractere NUL.
   Uma barra final é tolerada e ignorada (`fotos/` vale `fotos`).
   Um **nome** (o novo nome ao renomear, o nome de um envio) é um único trecho: não vazio, sem `/`, sem NUL, diferente de `.` e `..`, com no máximo 255 bytes.
2. **Caminho real** (adaptador). Antes de qualquer operação o caminho é resolvido no disco seguindo os links simbólicos, e o resultado tem de continuar dentro da raiz. Um link que aponte para fora (por exemplo `atalho -> /etc`) é recusado com `403 forbidden`, tanto para ler quanto para escrever através dele.
   - Operações sobre o próprio item (renomear, mover, mandar para a lixeira) resolvem só a pasta-mãe e agem sobre o item sem segui-lo; assim um link é tratado como link, e o alvo dele nunca é tocado.

## Listar
`GET /api/v1/files/list?path=<pasta>` devolve `{ path, entries }`. Cada item tem `name`, `path` (relativo à raiz), `kind` (`file`, `dir` ou `symlink`, sem seguir o link), `sizeBytes` e `modified` (RFC 3339 em UTC). Pastas vêm primeiro; depois a ordem é pelo nome sem diferenciar maiúsculas. Nomes que não são UTF-8 ficam de fora. Listagens muito grandes são cortadas num limite fixo.

## Baixar e assistir
`GET /api/v1/files/download?path=<arquivo>`:
- O corpo é enviado em pedaços, sem carregar o arquivo na memória.
- `Content-Type` vem da extensão; desconhecida vira `application/octet-stream`.
- `Content-Disposition: attachment` com o nome em `filename*` (RFC 5987, UTF-8) e uma versão ASCII em `filename`. Com `&inline=1` a disposição é `inline`, para pré-visualizar imagens e tocar vídeo.
- Suporte a `Range: bytes=a-b`, `bytes=a-` e `bytes=-n` (um único intervalo). Responde `206` com `Content-Range`; um intervalo impossível (começo além do fim) responde `416` com `Content-Range: bytes */<tamanho>`. Vários intervalos ou cabeçalho malformado são ignorados e o arquivo vai inteiro. Toda resposta anuncia `Accept-Ranges: bytes`.
- Como os arquivos vêm de qualquer lugar, a resposta leva `X-Content-Type-Options: nosniff` e `Content-Security-Policy: sandbox`, para que um HTML enviado não rode scripts com a sessão do usuário.
- Pastas não podem ser baixadas (`400`).

## Enviar
`POST /api/v1/files/upload?dir=<pasta>&name=<nome>[&overwrite=1]`, com o arquivo cru como corpo:
- O corpo é gravado aos poucos num arquivo temporário escondido na mesma pasta e só no fim é renomeado para o nome final. O nome final nunca aponta para um arquivo pela metade (só o temporário oculto `.lar-upload-*` aparece enquanto o envio corre); se a conexão cair, o temporário é apagado.
- Se o nome já existe e não há `overwrite=1`, responde `409 conflict` antes de ler o corpo. Uma pasta nunca é sobrescrita.
- Não há limite de tamanho nessa rota (as outras mantêm o limite padrão).
- Responde `201` com o item criado.

## Organizar
- `POST /mkdir { path }`: cria uma pasta (a mãe precisa existir). `201` com o item; `409` se já existe.
- `POST /rename { path, newName }`: troca o nome dentro da mesma pasta. `200` com o item; `409` se o nome está ocupado.
- `POST /move { from, toDir }`: move para outra pasta mantendo o nome. `200` com o item; `409` se o nome está ocupado no destino; `400` ao tentar mover uma pasta para dentro dela mesma.
- A raiz não pode ser renomeada, movida nem mandada para a lixeira (`400`).

## Lixeira
- `POST /trash { path }`: tira o item da raiz e guarda em `<LAR_DATA_DIR>/trash/<id>`, registrando no banco (tabela `files_trash`: id, caminho original, nome, tipo, tamanho e quando foi para a lixeira). Responde `{ id }`. O tamanho de uma pasta é a soma dos arquivos dentro dela.
- `GET /trash`: lista os itens, do mais recente para o mais antigo.
- `POST /trash/{id}/restore`: devolve o item ao caminho original, recriando as pastas-mãe que sumiram. `409` se já existe algo lá.
- `DELETE /trash/{id}`: apaga de vez (`204`, sem corpo).
- A raiz dos arquivos e a pasta de dados podem estar em discos diferentes. Nesse caso mover não é uma simples troca de nome: o item é copiado (links continuam links) e o original é apagado depois.

## Erros
Os de sempre do Lar: `400 invalid`, `403 forbidden`, `404 not_found`, `409 conflict`, `500 internal` sem detalhes para o cliente.

## Limites conhecidos
- Entre a checagem do caminho e a operação existe uma janela curta em que um link poderia ser trocado no disco. Só quem já escreve dentro da raiz conseguiria isso; aceitável para um servidor de uma pessoa.
- Renomear e mover checam se o destino está livre e depois renomeiam; dois pedidos simultâneos para o mesmo nome podem fazer um sobrescrever o outro.
