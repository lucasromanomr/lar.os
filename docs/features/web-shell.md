# Interface web (casca)

A interface do Lar é uma aplicação de página única em `web/` (Vite + React + TypeScript estrito), servida pelo próprio servidor a partir de `web/dist`. Ela tem dois formatos, escolhidos pelo aparelho, e os apps Arquivos, Terminal, Monitor, Ajustes, Loja e Sobre.

## Entrada
- Ao abrir, a interface pergunta ao servidor (`GET /api/v1/auth/status`) se já existe conta.
- Sem conta (`setupRequired`), aparece **Crie sua conta**: usuário, senha e confirmação. Se as senhas não conferem, o erro aparece ali mesmo, sem ir ao servidor.
- Com conta e sem sessão, aparece **Entrar**. Erros aparecem abaixo dos campos: usuário ou senha errados (`unauthorized`), muitas tentativas (`rate_limited`), servidor fora do ar ou erro genérico.
- Campos com 16 px (o Safari do iPhone não dá zoom) e `autocomplete` certo (`username`, `current-password`, `new-password`), para gerenciadores de senha.
- Qualquer resposta 401 fora de `/api/v1/auth/*` (sessão expirou) volta para a tela de entrada. "Sair" chama `POST /api/v1/auth/logout` e volta para a mesma tela.

## Formato desktop
Vale quando a janela tem pelo menos 900 px de largura **e** o ponteiro principal é preciso (mouse ou trackpad). O comportamento detalhado (barra de menus, Dock, janelas, encaixe, Mission Control) está em [`desktop.md`](desktop.md); aqui fica o resumo do que a interface faz hoje.

- Papel de parede próprio em SVG (Lagoa, Dunas, Aurora), cada um com versão clara e escura.
- Barra de menus de 28 px: menu do Lar (Sobre, Ajustes, Loja, Reiniciar e Desligar ainda desativados, Encerrar sessão), nome do app em foco e os menus que ele declara, menu Janela (minimizar, zoom, metades, preencher, voltar ao tamanho anterior, Mission Control) e Ajuda. À direita: conexão, Central de Controle (aparência, cor de destaque, papel de parede, ampliação do Dock, menos transparência, CPU e memória ao vivo) e relógio.
- Dock com ampliação, ponto nos apps abertos, salto ao abrir, menu de contexto (Abrir/Mostrar, Manter no Dock, Encerrar), janelas minimizadas e Lixeira (abre o Arquivos na Lixeira).
- Janelas com semáforos, barra de título integrada à barra de ferramentas, redimensionamento pelas 8 bordas com tamanho mínimo por app, duplo clique para zoom, minimizar animado até o Dock, encaixe ao arrastar (metades, quartos, preencher; Alt desliga) e atalhos Ctrl+Alt+setas. Ctrl+↑ abre o Mission Control.
- Posição, tamanho e zona de encaixe de cada app ficam no `localStorage` (`lar.windows.v2`; o formato antigo `lar.windows.v1` não é lido). Ao redimensionar o navegador as janelas voltam para a tela.

## Formato de mão (iPhone, iPad, iPad em tela dividida)
Vale para tudo que não é desktop: tela estreita ou toque como ponteiro principal.

- Tela inicial sobre o papel de parede: widget do servidor (nome, CPU, RAM e disco em anéis), grade de ícones (4 colunas no iPhone, 6 a partir de 700 px) e Dock de vidro com até 4 apps fixados.
- Tocar num ícone abre o app em tela cheia saindo do ícone, com título grande no estilo iOS que encolhe na barra ao rolar. O botão voltar (e o gesto de deslizar da borda esquerda) volta um nível dentro do app, como a pasta-mãe no Arquivos, e na raiz volta para o Início.
- Respeita as áreas seguras, usa `100dvh`, alvos de toque de pelo menos 44 px e campos de 16 px.

## Apps
- **Arquivos**: Favoritos (Início, Documentos, Downloads, Mídia), Locais (Servidor, Lixeira), voltar/avançar, título da pasta, ícones ou lista com colunas ordenáveis, busca sem acento nem maiúsculas, barra de caminho, criar pasta, renomear no lugar, mover para a Lixeira, devolver e apagar de vez, enviar arquivos (botão ou arrastando do computador, com progresso) e arrastar itens para pastas, Favoritos ou Lixeira. Duplo clique abre pasta; imagens, vídeos, áudio e PDF abrem numa aba, o resto é baixado. Usa a API de `files`. No iPhone/iPad vira uma lista no estilo do app Arquivos do iOS.
- **Terminal**: xterm.js no WebSocket do `terminal`, abas, cores clara e escura, botão para abrir nova sessão quando o shell termina ou não há vaga. Carregado só quando abre (é a parte mais pesada da interface).
- **Monitor**: CPU (total, histórico e por núcleo), memória, rede com gráfico, discos e processos, no visual novo.
- **Ajustes**: aparência (claro, escuro, automático), cor de destaque, menos transparência, Dock (ampliação, apps fixados), papel de parede e conta (encerrar sessão). Por enquanto guardados no navegador; a trilha 3c leva para `GET/PATCH /api/v1/settings` trocando só o `SettingsBackend` em `web/src/settings/store.ts`.
- **Loja**: só um aviso de que está a caminho (trilha 3d).
- **Sobre**: ícone, versão, nome do servidor, tempo ligado, memória e carga.

## Regras gerais
- Todo texto vem de `t(chave)`, com catálogos `pt-BR` e `en`; o idioma segue o navegador (`pt*` → português, o resto → inglês). Chave sem tradução cai no inglês e, por fim, na própria chave.
- Bytes em múltiplos de 1024 e números no formato do idioma (vírgula decimal em português).
- Visual próprio em variáveis CSS (`web/src/styles/tokens.css`): tema claro e escuro, cor de destaque, materiais de vidro, sombras, molas e fonte do sistema, guiados pelos atributos `data-theme`, `data-accent`, `data-wallpaper` e `data-transparency` do `<html>`. Cantos contínuos pela classe `.sq`: `corner-shape: squircle` no Chromium e máscara SVG de 9 fatias no Safari. Ícones de apps, pastas e papéis de parede desenhados para o Lar.
- Chamadas à API só por `web/src/api/client.ts`. Tipos gerados pelo Rust em `api/generated/`; os que ainda não existem ficam em `api/contracts.ts` até a trilha do backend gerar os seus.
- `VITE_MOCK=1` troca a rede por dados de exemplo (`api/mock.ts`, `api/mockFiles.ts` com uma árvore de arquivos em memória e `api/mockTerminal.ts` com um shell de mentira): qualquer senha entra, `wrong` dá 401, `toomany` dá 429, e `?setup` na URL mostra o primeiro acesso.
