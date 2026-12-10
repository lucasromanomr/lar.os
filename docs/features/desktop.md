# Área de trabalho estilo macOS

Descrição própria do Lar. A referência de experiência é o macOS (Sonoma/Sequoia em diante); nada de código, CSS, ícones ou textos de outros projetos.

## Objetivo
Quem abre o Lar num computador deve sentir que está num Mac: barra de menus no topo, Dock embaixo, janelas com os três botões coloridos, materiais translúcidos e cantos contínuos. No iPhone e no iPad, a mesma identidade vira uma tela inicial com grade de ícones e apps em tela cheia.

## Linguagem visual
- **Cantos contínuos (squircle)**: todo elemento arredondado usa curva contínua, não arco de círculo. No Chromium, `corner-shape: squircle` com raio cerca de 1,6× o raio comum. No Safari/WebKit, máscara SVG de 9 fatias com a mesma curva; elementos com sombra grande levam a sombra num invólucro (`filter: drop-shadow`) para a máscara não cortá-la. Uma única utilidade CSS (`.sq`, com variável `--sq-r`) aplica isso.
- **Materiais**: barra de menus, Dock, menus, barras laterais e painéis usam vidro (`backdrop-filter: blur() saturate()`) com tonalidade clara ou escura e uma borda interna fina de 1 px. Sem vidro quando o usuário pede menos transparência.
- **Tipografia**: pilha do sistema (`-apple-system`, `BlinkMacSystemFont`, `"SF Pro"`, Inter, sans-serif), 13 px como tamanho base de controles, títulos de janela em 13 px seminegrito.
- **Cores**: tema claro e escuro por variáveis, com cor de destaque escolhida pelo usuário (azul padrão; também roxo, rosa, vermelho, laranja, amarelo, verde, grafite). Seleções, foco e botões primários usam o destaque.
- **Movimento**: molas curtas (`linear()` de mola) para abrir, minimizar e encaixar; respeita `prefers-reduced-motion`.
- **Ícones**: ícones de app em squircle com gradiente próprio de cada app; ícones de interface do `lucide-react`.

## Barra de menus
- Faixa de 28 px no topo, vidro.
- À esquerda: logo do Lar (abre menu com "Sobre este servidor", "Ajustes…", "Reiniciar…", "Desligar…", "Sair"), nome do app em foco em negrito e os menus desse app (cada app declara os seus: Arquivo, Editar, Visualizar, Janela, Ajuda).
- À direita: ícones de estado (rede, uso de CPU opcional), Central de Controle, data e hora no formato local.

## Dock
- Centralizado embaixo, vidro, cantos contínuos. Ícones de 48 px com ampliação suave ao passar o mouse (desligável nos Ajustes).
- Ponto embaixo do ícone de apps abertos. Clique abre ou traz para frente; em app já em foco, minimiza.
- Separador antes da Lixeira e das janelas minimizadas.
- Menu de contexto no ícone: Abrir, Manter no Dock, Sair.

## Janelas
- Barra de título integrada ao conteúdo (estilo "unified toolbar"): semáforos à esquerda (fechar vermelho, minimizar amarelo, zoom verde), símbolos só aparecem ao passar o mouse sobre o grupo; janelas fora de foco têm semáforos cinza.
- Cantos de 12 px contínuos, sombra maior na janela em foco.
- Redimensionar pelas quatro bordas e quatro cantos, com tamanho mínimo por app.
- Duplo clique na barra de título maximiza ou restaura.
- Minimizar anima para o Dock; fechar remove; foco traz para frente.
- Posição e tamanho de cada app ficam salvos no navegador.

## Encaixe ao arrastar
Ao arrastar a janela pela barra de título:
- Ponteiro encostado na borda **superior**: preenche a área útil (entre barra de menus e Dock).
- Borda **esquerda** ou **direita**: metade da tela daquele lado.
- **Cantos** da tela: um quarto naquele canto.
- Uma prévia translúcida com cantos contínuos mostra a área antes de soltar; soltar aplica com animação de mola.
- Arrastar uma janela encaixada a desencaixa, voltando ao tamanho anterior, mantendo o ponteiro na mesma proporção da barra de título.
- Segurar Option (Alt) ao arrastar desliga o encaixe.
- Atalhos: Ctrl+Option+← / → / ↑ / ↓ encaixam à esquerda, à direita, maximizam e restauram.
- Margem de 8 px entre janelas encaixadas e as bordas.

## Mission Control
Ctrl+↑ ou gesto de três dedos no trackpad (quando disponível) mostra todas as janelas lado a lado; clique escolhe uma.

## iPhone e iPad
- Largura menor que 900 px ou ponteiro de toque: tela inicial com papel de parede, grade de ícones (4 colunas no iPhone, 6 no iPad), Dock de vidro com 4 apps.
- Apps abrem em tela cheia com barra de navegação grande no estilo iOS e botão de voltar; gesto de deslizar da borda esquerda volta.
- Respeita safe areas, teclado virtual e rotação; nada de zoom por toque.

## Apps
- **Finder (Arquivos)**: barra lateral com Favoritos (Início, Documentos, Downloads, Mídia, Lixeira) e locais; barra de ferramentas com voltar/avançar, caminho, modos ícones e lista (colunas fica para depois), busca. Lista com colunas ordenáveis (nome, data, tamanho, tipo). Duplo clique abre pasta; arrastar para mover; enviar arrastando do computador; menu de contexto (abrir, baixar, renomear, mover para a lixeira, nova pasta). Usa a API de `files`.
- **Terminal**: xterm.js ligado ao WebSocket do `terminal`, fonte monoespaçada do sistema, abas.
- **Monitor**: o Monitor de Atividade atual, no novo visual.
- **Ajustes**: versão inicial com aparência, Dock, papel de parede e conta, guardados no navegador; a versão completa no estilo Ajustes do Sistema chega na fase B.
- **Loja** (por enquanto só um aviso) e **Apps** chegam na fase B (ver `docs/plan.md`).

## Casos de borda
- Janela nunca fica totalmente fora da tela: ao redimensionar o navegador, é trazida de volta.
- Encaixe usa a área útil real (descontando barra de menus e Dock).
- Tema automático segue `prefers-color-scheme`.
