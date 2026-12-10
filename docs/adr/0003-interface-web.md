# 0003. Interface web, não GPUI

**Status:** aceita, 10/12/2026.

**Contexto.** A interface é usada no navegador do desktop e no Safari do iPhone e do iPad. O GPUI roda na web só por WebAssembly num canvas, com entrada de teclado incompleta, sem vídeo HTML, sem preenchimento de senhas e sem leitor de tela; iOS nativo é experimental.

**Decisão.** Interface em React + Vite + TypeScript, servida pelo binário Rust, com tipos gerados a partir dos DTOs da API. Leptos fica como opção futura, tela por tela. Um app nativo de iOS, se vier, usa Tauri v2 em volta da mesma interface.

**Consequências.** Mantemos o alcance da web e bibliotecas maduras (xterm.js, hls.js, Radix). A interface é a única parte em TypeScript.
