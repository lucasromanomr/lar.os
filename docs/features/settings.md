# Ajustes

## Objetivo
Guardar no servidor as preferências que valem para todos os aparelhos.

## Itens
- Nome do servidor (1 a 63 caracteres depois de tirar espaços das pontas, sem caracteres de controle; aparece na barra de menus e no título da página). Padrão: `Lar`.
- Idioma (`pt-BR` ou `en`). Padrão: `pt-BR`.
- Aparência: tema `light`, `dark` ou `auto` (padrão `auto`); cor de destaque (`blue`, `purple`, `pink`, `red`, `orange`, `yellow`, `green`, `graphite`; padrão `blue`); reduzir transparência (padrão desligado); ampliação do Dock (padrão ligado).
- Papel de parede: um dos embutidos, pelo id (padrão `default`), ou o enviado pelo usuário (JPEG, PNG ou WebP, até 20 MB), servido por `GET /api/v1/settings/wallpaper`.
- Fuso horário (nome IANA). Padrão: `UTC`.
- Canal de atualização (`updateChannel`): `stable` ou `beta`, padrão `stable`. Por enquanto só fica guardado; quem vai ler é o atualizador da etapa 7.

## API
- `GET /api/v1/settings` devolve tudo; `PATCH /api/v1/settings` muda só os campos enviados e devolve o resultado completo.
- O papel de parede trafega como `{ "kind": "builtin", "id": "dunes" }` ou `{ "kind": "custom" }`.
- `PUT /api/v1/settings/wallpaper` recebe a imagem crua no corpo, em streaming, e já a deixa selecionada. Responde com todos os ajustes.
- `GET /api/v1/settings/wallpaper` devolve a imagem enviada com o `Content-Type` certo e `Cache-Control: no-cache` (a URL é sempre a mesma). Responde 404 enquanto um papel de parede embutido estiver selecionado ou se nenhum foi enviado.
- Todas as rotas exigem sessão.

## Regras
- O `PATCH` confere todos os campos antes de gravar. Se qualquer um estiver errado, responde `Invalid` (400) e nada é gravado.
- Os ids de papel de parede embutido são só letras minúsculas, números e hífens internos, até 32 caracteres. O servidor confere só o formato; a lista de imagens fica com a interface.
- `{ "kind": "custom" }` só pode ser escolhido depois de algum envio; antes disso é `Invalid`.
- Tudo numa tabela `settings_values` chave/valor (JSON), com o padrão quando a chave não existe. Uma linha que não dá para ler (editada à mão ou de versão mais nova) vale como o padrão, com um aviso no log, em vez de quebrar a leitura.
- Cada `PATCH` grava numa única transação e só as chaves que vieram. Dois `PATCH` ao mesmo tempo em campos diferentes não apagam um ao outro.

## Fuso horário
- O nome precisa ter cara de nome IANA: partes com letras, números, `_`, `+` ou `-`, separadas por `/`, sem `..`, sem começar com `.`, até 64 caracteres. Isso garante que ele nunca sai da pasta de fusos.
- Além do formato, o fuso precisa existir na máquina: um arquivo TZif em `/usr/share/zoneinfo/<nome>`. `UTC` vale sempre, mesmo sem essa pasta. Sem a pasta, outros fusos respondem `Unavailable` (503).
- Depois de gravar, o servidor tenta aplicar o fuso ao sistema com `timedatectl set-timezone <nome>` (limite de 10 s). Se não der (programa ausente, sem systemd, sem permissão), o ajuste continua gravado e a falha só vai para o log; o `PATCH` não falha por isso.
- Trocas de fuso são feitas uma de cada vez (gravar e aplicar juntos), para que a máquina nunca fique num fuso diferente do gravado quando dois pedidos chegam juntos.
- O `PATCH` termina mesmo se o cliente desconectar no meio, para não gravar sem aplicar.

## Envio do papel de parede
- O tipo é decidido pelos primeiros bytes (JPEG `FF D8 FF`, PNG `89 50 4E 47 0D 0A 1A 0A`, WebP `RIFF....WEBP`), nunca pelo nome ou pelo `Content-Type` do cliente. Qualquer outra coisa (SVG, GIF, vazio) é `Invalid`.
- O corpo vai direto para o disco; só o primeiro pedaço fica na memória para conferir o tipo.
- Acima de 20 MB: com `Content-Length` declarado maior que o limite, a resposta é 413 antes de ler qualquer byte; sem tamanho declarado, o envio é cortado no limite e responde `Invalid` (400).
- O arquivo fica em `<LAR_DATA_DIR>/wallpaper/custom`. Cada envio escreve num arquivo temporário de nome único na mesma pasta e depois renomeia por cima, de uma vez. Assim um envio que falha não deixa arquivo pela metade, quem lê vê a imagem antiga ou a nova inteira, e dois envios ao mesmo tempo não misturam bytes (vale o último).
