# Design system

Descrição própria do Lar. A referência visual é o macOS e o Home io 2.0 com as mudanças dos nossos PRs (janelas claras com barra lateral sobre vidro, painel de conteúdo arredondado, ícones coloridos em squircle, Dock de vidro). Nada de código, CSS, ícones ou textos de outros projetos.

## Onde fica
Tudo em `web/src/design/`, importado pelos apps só por `@/design` (o `@` aponta para `web/src`).

```
design/
  tokens/      cores, tons de ícone, tipografia, espaçamento, sombras e materiais, movimento
  base/        reset, squircle, utilitários globais (index.css importa tudo)
  theme/       tema e cor de destaque (appearance.ts) e o hook useAppearance
  components/  peças pequenas: Button, IconButton, AppIcon, Card, ListGroup/ListRow, Toggle,
               Segmented, TextField/SearchField, Badge, ProgressBar/Ring, Spinner, Menu,
               Dialog, EmptyState, Sidebar/SidebarItem
  layouts/     peças de tela inteira: SplitView, PageHeader, Section
  hooks/       useMediaQuery
  lib/         cx (junta classes)
  index.ts     a única porta de entrada
```

## Regras
- **Um componente por pasta**, com o `.tsx` e o seu `.module.css` (CSS Modules). Nada de CSS global novo fora de `base/`.
- **Só tokens**: cor, espaço, raio, sombra e duração vêm de variáveis (`var(--space-4)`, `var(--label-2)`). Número solto só quando é geometria do próprio componente.
- **Nomes por papel**, não por cor: `--label`, `--label-2`, `--fill`, `--surface`, `--panel`, `--accent`.
- **Claro e escuro** com `light-dark()`: cada token tem os dois valores e o tema muda só o `color-scheme` do `<html>` (`data-theme="light|dark"`; sem atributo segue o sistema).
- **Cor de destaque** em `data-accent` no `<html>`: azul (padrão), roxo, rosa, vermelho, laranja, amarelo, verde, grafite.
- **Squircle**: classe `sq` com `--sq-r` no raio que o elemento deve parecer ter. No Chromium usa `corner-shape: squircle` com o raio ×1,6. No Safari, quem também tem `sq-clip` (ícones, miniaturas: coisas sem sombra externa) recebe uma máscara SVG de 9 fatias com a mesma curva (`public/images/squircle-mask.svg`, gerada como superelipse de expoente 4).
- **Materiais**: `.material` e `.material-thick` para vidro (Dock, widgets, menus, diálogos). Com "reduzir transparência" no sistema, viram sólidos.
- **Toque**: em `pointer: coarse` os controles crescem (`--control-*`) e o texto passa para os tamanhos do iOS.
- **Acessibilidade**: todo botão só com ícone usa `IconButton` com `label`; menus e diálogos vêm do Radix, que cuida de teclado e foco.
- **Arquivos pequenos**: o lint (oxlint) avisa acima de 200 linhas por arquivo e 90 por função, e o `--deny-warnings` transforma aviso em erro.

## Componentes macro
- `SplitView`: barra lateral sobre o vidro da janela e painel de conteúdo arredondado. Abaixo de 640 px de largura da **janela** (container query), a barra lateral passa a flutuar sobre o painel e o app decide quando mostrar.
- `PageHeader`: sobretítulo, título grande, subtítulo e ações à direita.
- `Section`: bloco com título opcional e filhos em pilha ou em grade responsiva de cartões.
- `ListGroup` + `ListRow`: cartão de linhas separadas por fios, como nos Ajustes.

## Ferramentas
- TypeScript 7 (`tsc` nativo) para checagem de tipos.
- oxlint (Rust) no lugar do ESLint: o typescript-eslint ainda exige TypeScript abaixo de 6.1, e o oxlint não depende do pacote `typescript`. Regras em `web/.oxlintrc.json` (React, hooks, TypeScript, acessibilidade, imports sem ciclo, sem `export default`).
- `npm run check` = tipos + lint + testes.
