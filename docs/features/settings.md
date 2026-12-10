# Ajustes

## Objetivo
Guardar no servidor as preferências que valem para todos os aparelhos.

## Itens
- Nome do servidor (1 a 63 caracteres, aparece na barra de menus e no título da página).
- Idioma (`pt-BR` ou `en`).
- Aparência: tema `light`, `dark` ou `auto`; cor de destaque (`blue`, `purple`, `pink`, `red`, `orange`, `yellow`, `green`, `graphite`); reduzir transparência; ampliação do Dock.
- Papel de parede: um dos embutidos (por id) ou um enviado pelo usuário (JPEG, PNG ou WebP, até 20 MB), servido por `GET /api/v1/settings/wallpaper`.
- Fuso horário (nome IANA validado).

## API
- `GET /api/v1/settings` devolve tudo; `PATCH /api/v1/settings` muda só os campos enviados e devolve o resultado.
- `PUT /api/v1/settings/wallpaper` envia uma imagem (streaming, limite de tamanho, tipo conferido pelos bytes iniciais).

## Regras
- Valores inválidos respondem `Invalid` sem gravar nada.
- Tudo numa tabela `settings_values` chave/valor (JSON), com padrões quando a chave não existe.
