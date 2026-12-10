# Login (auth)

## Objetivo
Só quem tem a senha do servidor usa o Lar. No primeiro acesso o dono cria a conta de administrador; depois disso, toda a API (menos o próprio login) exige uma sessão válida.

## Conta
- Por enquanto existe uma única conta, a de administrador. A tabela de usuários já aceita várias linhas para quando vierem mais contas.
- Nome de usuário: de 3 a 32 caracteres, só letras minúsculas, dígitos, `_`, `.` e `-`. O que chega em maiúsculas é convertido para minúsculas antes de validar e é guardado assim.
- Senha: pelo menos 8 caracteres. Guardamos só o hash `argon2` (parâmetros padrão da biblioteca), nunca a senha.

## Sessão
- Ao entrar, o servidor sorteia um token de 32 bytes e o entrega ao navegador no cookie `lar_session`, codificado em base64url sem preenchimento.
- O cookie é `HttpOnly`, `SameSite=Strict`, `Path=/`, vale 30 dias (`Max-Age`) e ganha `Secure` quando o pedido veio por HTTPS (cabeçalho `X-Forwarded-Proto: https` de um proxy).
- No banco fica só o SHA-256 do token, com o usuário, a criação e a expiração. Quem lê o banco não consegue se passar por ninguém.
- Sessão vencida não vale. Cada nova sessão criada apaga as vencidas.

## Endpoints
| Método e caminho | Corpo | Resposta |
|---|---|---|
| `GET /api/v1/auth/status` | — | 200 `{ "setupRequired": bool, "user": { "username" } \| null }`; `user` vem do cookie, se válido |
| `POST /api/v1/auth/setup` | `{ "username", "password" }` | 201 `{ "username" }` e cookie; 409 `conflict` se já existe conta; 400 `invalid` se as regras forem quebradas |
| `POST /api/v1/auth/login` | `{ "username", "password" }` | 200 `{ "username" }` e cookie; 401 `unauthorized` se errar; 429 `rate_limited` se exceder o limite |
| `POST /api/v1/auth/logout` | — | 204, apaga a sessão e limpa o cookie |

Erros seguem o formato comum `{ "error": "...", "code": "..." }`.

## Proteção
- Toda rota em `/api/v1` exige sessão, exceto `/api/v1/auth/*`. Sem cookie válido a resposta é 401 com `code: "unauthorized"`.
- `GET /api/health` continua aberto.
- Quem passa pela proteção recebe o usuário atual nas extensões do pedido, para os recursos que precisarem saber quem está agindo.

## Regras e casos de borda
- O primeiro acesso só funciona uma vez: se já existe qualquer conta, `setup` responde 409, mesmo com dois pedidos chegando ao mesmo tempo.
- Login errado dá a mesma resposta para usuário inexistente e senha errada, e gasta o mesmo tempo de hash nos dois casos, para não revelar quais nomes existem.
- Limite de tentativas: 5 falhas do mesmo IP em 15 minutos bloqueiam novos logins desse IP (429) até a falha mais antiga sair da janela. Um login certo zera o contador. O contador fica na memória e some quando o servidor reinicia.
- O IP é o da conexão TCP. Atrás de um proxy reverso todos os clientes aparecem com o IP do proxy; isso será revisto junto com o HTTPS (etapa 5a).
- Logout sem cookie, ou com cookie já inválido, também responde 204 e limpa o cookie.
- Cookie malformado conta como ausência de sessão.
