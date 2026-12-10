# Interface web (casca)

A interface do Lar é uma aplicação de página única em `web/` (Vite + React + TypeScript estrito), servida pelo próprio servidor a partir de `web/dist`. Ela tem dois formatos, escolhidos pelo aparelho, e por enquanto dois apps: Monitor e Sobre.

## Entrada
- Ao abrir, a interface pergunta ao servidor (`GET /api/v1/auth/status`) se já existe conta.
- Sem conta (`setupRequired`), aparece **Crie sua conta**: usuário, senha e confirmação. Se as senhas não conferem, o erro aparece ali mesmo, sem ir ao servidor.
- Com conta e sem sessão, aparece **Entrar**. Erros aparecem abaixo dos campos: usuário ou senha errados (`unauthorized`), muitas tentativas (`rate_limited`), servidor fora do ar ou erro genérico.
- Campos com 16 px (o Safari do iPhone não dá zoom) e `autocomplete` certo (`username`, `current-password`, `new-password`), para gerenciadores de senha.
- Qualquer resposta 401 fora de `/api/v1/auth/*` (sessão expirou) volta para a tela de entrada. "Sair" chama `POST /api/v1/auth/logout` e volta para a mesma tela.

## Formato desktop
Vale quando a janela tem pelo menos 900 px de largura **e** o ponteiro principal é preciso (mouse ou trackpad).

- Papel de parede próprio, feito só com gradientes CSS: nascer do sol quente no tema claro, anoitecer com brilho âmbar no tema escuro (segue `prefers-color-scheme`).
- Barra superior translúcida: nome do servidor (do resumo do sistema), relógio e menu da conta (Sobre, Sair). `Esc` fecha o menu.
- Dock embaixo com um ícone por app e um ponto nos apps abertos. Clicar abre o app; se a janela já está na frente, minimiza; se está atrás ou minimizada, traz para a frente.
- Cada app abre numa janela: arrastar pela barra de título, redimensionar pelas bordas e cantos, clicar ou focar traz para a frente, minimizar para o dock, maximizar e restaurar (também com duplo clique na barra), fechar.
- As janelas nunca somem da tela: a barra de título fica sempre dentro da área útil e pelo menos 96 px da largura continuam visíveis; tamanho mínimo de 320 × 220. Ao redimensionar o navegador, todas são reposicionadas.
- Posição, tamanho e estado maximizado de cada app ficam no `localStorage` (`lar.windows.v1`) e são usados na próxima vez que o app abre.
- Teclado: o foco vai para a janela aberta pelo dock; ao fechar ou minimizar, vai para a janela que ficou na frente. Botões da barra de título têm rótulos.

## Formato de mão (iPhone, iPad, iPad em tela dividida)
Vale para tudo que não é desktop: tela estreita ou toque como ponteiro principal.

- Tela inicial sobre o papel de parede: data, nome do servidor, menu da conta, grade de ícones com nome e um dock translúcido com os apps fixados (hoje, o Monitor).
- Tocar num ícone abre o app em tela cheia, deslizando da direita, com cabeçalho (voltar para o Início + título). Com `prefers-reduced-motion`, sem animação.
- Respeita as áreas seguras (`env(safe-area-inset-*)`, `viewport-fit=cover`), usa `100dvh`, não tem rolagem horizontal e todo alvo de toque tem pelo menos 44 px.
- Pode ser adicionado à tela de início (manifesto web, ícones, `apple-mobile-web-app-capable`).

## Apps
- **Monitor**: CPU total e por núcleo, temperatura (quando existe), memória e swap, discos com barra de uso, taxa de rede por interface e tabela de processos (50 maiores, ordenável por CPU ou memória, atualizada a cada 5 s). Os números vivos chegam por SSE (`/api/v1/system/stream`, evento `metrics`); se o fluxo cair, a interface passa a consultar `/api/v1/system/metrics` a cada 3 s. Barras ficam âmbar acima de 80 % e vermelhas acima de 90 %. Em janelas ou telas estreitas a tabela esconde comando, usuário e PID.
- **Sobre**: nome do servidor, versão da interface e tempo ligado.

## Regras gerais
- Todo texto vem de `t(chave)`, com catálogos `pt-BR` e `en`; o idioma segue o navegador (`pt*` → português, o resto → inglês). Chave sem tradução cai no inglês e, por fim, na própria chave.
- Bytes em múltiplos de 1024 e números no formato do idioma (vírgula decimal em português).
- Visual próprio em variáveis CSS (`web/src/styles/tokens.css`): cores, raios, espaços, sombras, fonte do sistema. Cantos `squircle` onde o navegador suporta `corner-shape`, raio comum nos demais. Superfícies de vidro com `backdrop-filter` quando há suporte, cor sólida quando não.
- Chamadas à API só por `web/src/api/client.ts`. Tipos gerados pelo Rust em `api/generated/`; os que ainda não existem ficam em `api/contracts.ts` até a trilha do backend gerar os seus.
- `VITE_MOCK=1` troca a rede por dados de exemplo (`api/mock.ts`): qualquer senha entra, `wrong` dá 401, `toomany` dá 429, e `?setup` na URL mostra o primeiro acesso.
