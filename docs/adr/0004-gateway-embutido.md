# 0004. HTTPS e proxy reverso dentro do próprio binário

**Status:** proposta, 10/12/2026.

**Contexto.** O Lar precisa de HTTPS com domínio próprio, certificado na rede local, um endereço por app e acesso de fora (Tailscale e túnel Cloudflare). O caminho comum nesses sistemas é instalar um nginx ou um Caddy na frente e escrever arquivos de configuração para ele. Isso traz mais um processo para atualizar, mais memória no Pi, um formato de configuração gerado por texto (fonte clássica de injeção) e falhas que só aparecem às três da manhã, quando o recarregamento do nginx recusa um arquivo.

**Decisão.** O próprio `lar-server` escuta nas portas 80 e 443, termina o TLS com `rustls` (provedor criptográfico `ring`, para compilar com `cargo zigbuild` sem C extra e sem licença fora da lista) e encaminha os pedidos para os apps com `hyper`. Certificados vêm de três fontes: uma autoridade local criada pelo Lar (`rcgen`), o Let's Encrypt por ACME (`instant-acme`, desafios HTTP-01 e DNS-01) e o Tailscale (`tailscale cert`). A troca de certificado acontece em memória, sem reiniciar nada. O Tailscale e o `cloudflared` continuam sendo programas externos, chamados por processo ou contêiner.

**Consequências.**
- Um binário a menos para manter e nenhuma configuração gerada por texto.
- A rota de cada app, o portão de login e os cabeçalhos de segurança ficam em Rust, testados como o resto.
- O Lar passa a precisar das portas 80 e 443 livres. Quem já roda nginx ou Caddy desliga o gateway (`LAR_GATEWAY=off`) e continua usando o proxy próprio.
- O processo inteiro cai se o gateway cair; por isso ele não pode entrar em pânico com entrada da rede, e o tamanho de cabeçalhos e corpos é limitado.
