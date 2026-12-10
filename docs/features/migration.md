# Migração de outros sistemas

## Objetivo
Quem já usa outro servidor doméstico troca para o Lar sem reinstalar apps nem perder dados. Primeiro o Home io 2.0, que é o que roda hoje no Pi do Lucas; depois CasaOS, ZimaOS, umbrelOS e Runtipi.

A migração acontece **na mesma máquina**: o Lar é instalado ao lado do sistema antigo, lê os dados dele, assume os apps e o sistema antigo é desligado. Nada é apagado do sistema antigo, então dá para voltar.

## Princípios
1. **Ler, nunca escrever na origem.** O Lar só lê o banco e os arquivos do sistema antigo. A única ação sobre a origem é parar os contêineres de um app na hora de assumi-lo (`docker compose -p <projeto> down`, sem `-v`).
2. **Dados ficam onde estão.** Arquivos do usuário e dados de apps não são copiados. Com `LAR_FILES_ROOT=/DATA`, os caminhos `/DATA/...` continuam valendo.
3. **Prévia antes de aplicar.** Toda migração mostra primeiro a lista do que vai acontecer com cada item, e só aplica quando o usuário confirma.
4. **Cada item tem um destino claro**, com um código de motivo que a interface traduz:
   - `import`: o Lar traz o item agora.
   - `done`: já foi trazido (resultado da aplicação).
   - `keep`: fica como está e continua funcionando (arquivos, contêineres soltos).
   - `later`: o Lar ainda não tem o recurso; será trazido quando ele chegar.
   - `manual`: precisa de uma ação do usuário (por exemplo, digitar de novo uma senha que não dá para ler).
   - `skip`: não é trazido (com o motivo).
5. **Idempotente.** Rodar de novo não duplica nada: conta só é criada se o Lar não tem conta; app já presente no Lar é pulado.
6. **Formatos, não código.** O Lar lê os formatos de dados das origens. Nenhum código delas é copiado (Home io é AGPL, umbrelOS é PolyForm Noncommercial).

## Passo 0: backup completo (obrigatório)
Nada é aplicado sem um backup verificado do sistema antigo. Para o Home io:

```sh
sudo scripts/backup-homeio.sh /media/usb [--all-data] [--live]
```

O script lê o `.env` do Home io sem executá-lo e grava `homeio-backup-<data UTC>/` com:
- `database.dump`: `pg_dump` do Postgres, conferido com `pg_restore --list`;
- `config.tar.gz`: `.env`, pastas dos stacks (compose e `.env` de cada app), `/etc/homeio`, Samba, cloudflared, unidades systemd do Home io, `fstab`, `hostname`, `timezone`;
- `appdata.tar`: pastas de dados dos apps (`STORE_APP_DATA_ROOT` e `<FILES_ROOT>/AppData`);
- `volumes/<nome>.tar`: cada volume nomeado do Docker;
- `files.tar`: o resto de `FILES_ROOT`, só com `--all-data` (pode ser enorme; exige destino fora de `/DATA`);
- `system/`: `docker inspect`, listas de contêineres e volumes, `crontab`, dados do sistema;
- `RESTORE.md`: como restaurar, passo a passo;
- `MANIFEST`: escrito por último, com o `sha256` de cada arquivo. Sem `MANIFEST`, o backup não terminou.

Regras do script: exige root; recusa destino dentro do que está sendo copiado; confere o espaço livre (com 10% de folga); avisa quando o destino está no mesmo disco dos dados (protege contra erro de migração, não contra disco com defeito). Por padrão para os contêineres em execução durante a cópia dos dados, para que bancos de apps fiquem consistentes, e os reinicia no fim, mesmo se algo falhar; `--live` copia sem parar.

`lar migrate homeio --apply --backup <pasta>` só aplica se a pasta tem um `MANIFEST` desse script e se o banco e a configuração batem com os checksums.

## Onde roda
- Pela linha de comando, como root no servidor: `lar migrate homeio` mostra a prévia; `lar migrate homeio --apply --backup <pasta>` aplica. É o caminho do instalador e o único que pode criar a conta, porque antes da migração o Lar ainda não tem ninguém logado.
- Pela API, com sessão: `GET /api/v1/migration/homeio` devolve a mesma prévia, para a tela de Ajustes.

## Home io 2.0

### Como achar
- Instalação nativa (a do Lucas): `/opt/home-server/.env` (variável `LAR_HOMEIO_ENV` muda o caminho). Dele saem `DATABASE_URL` (Postgres local), `STORE_STACKS_ROOT` (padrão `/var/lib/home-server/stacks`), `STORE_APP_DATA_ROOT` (padrão `/DATA/Apps`) e `FILES_ROOT` (padrão `/DATA`).
- Instalação em Docker (contêineres `homeio` e `homeio-db`): o banco fica dentro do contêiner, sem porta publicada. Não é suportada na primeira versão; o caminho será publicar a porta do `homeio-db` ou rodar `pg_dump` dentro dele.
- Arquivo ausente: a origem responde "indisponível" e nada acontece.

O banco é aberto com uma conexão só, por poucos segundos, apenas para leitura.

### Mapeamento
| Home io (tabela/arquivo) | Lar | Destino |
|---|---|---|
| `users` (`username`, `password_hash`) | `auth_users` | `import` se o Lar ainda não tem conta; a senha continua a mesma (ver abaixo). Contas extras: `skip` (o Lar tem um usuário só por enquanto). |
| `users.totp_enabled` | — | `manual`: o Lar ainda não tem 2FA; ativar de novo quando chegar (etapa 5d). |
| `app_stacks` (status diferente de `not_installed`) + compose em disco | app instalado (`apps_installed`, `<LAR_DATA_DIR>/apps/<id>/`) | `later` até o módulo de apps estar no `main`; depois `import`. |
| `custom_store_apps.compose_content` | idem | Usado quando o compose em disco sumiu. |
| `container_customizations` (contêineres que o Home io não criou) | contêineres soltos | `keep`: continuam rodando e aparecem como soltos no Lar. |
| `desktop_links` | atalhos de link | `later` (o Lar ainda não tem atalhos). |
| `files_local_shares` (pastas compartilhadas por SMB) | compartilhamentos | `later` (etapa 4b). |
| `files_network_shares` (pastas de rede montadas) | montagens | `manual`: a senha é cifrada com o segredo do Home io e não é lida; o usuário digita de novo. |
| `settings.timezone` | Ajustes › fuso | `later` (etapa 3c). |
| `app_stacks.tunnel_subdomain`, `public_access` + `settings.cloudflare_tunnel_*` | acesso remoto | `later` (etapa 5b). Domínio e subdomínios são trazidos; o token do túnel é cifrado e precisa ser colado de novo (`manual`). |
| `custom_store_apps` com `source_url` (apps importados de uma URL) e `STORE_TEMPLATE_URL` | lojas extras | `later` (fase B da etapa 3): as URLs viram lojas do Lar. |
| `settings.smtp_json`, `webhooks_secret`, `quiet_hours_json`, `do_not_disturb` | notificações | `later` (etapa 3e). Servidor, porta e remetente vêm; a senha SMTP e os webhooks são cifrados e ficam `manual`. |
| `settings.offsite_json` + agenda de backup | backup | `later` (etapa 5c). Destino e agenda vêm; a senha do destino é cifrada e fica `manual`. Backups antigos não são convertidos: continuam no destino para restaurar pelo Home io, se preciso. |
| `settings.domains_json` | HTTPS com domínio próprio | `later` (etapa 5a). |
| `settings.wake_devices_json` | Wake-on-LAN | `later` (etapa 4d). |
| `file_share_links`, `photos`, `mcp_keys`, `scheduled_tasks` | — | `skip`, com a contagem, para o usuário saber o que fica para trás. |

Os segredos que o Home io guarda cifrados (senha de pasta de rede, tokens do Cloudflare, SMTP, backup) usam uma chave derivada do `AUTH_SESSION_SECRET` dele. A primeira versão não os decifra: pede de novo. Decifrar com o segredo do `.env` é possível depois, se pedir tudo de novo for incômodo.
| Arquivos em `FILES_ROOT` | `LAR_FILES_ROOT` | `keep`: mesma pasta. |

### Senha
O Home io guarda `salt:hash`, com scrypt (N=16384, r=8, p=1, 64 bytes) e o sal usado como texto. O importador reescreve no formato PHC (`$scrypt$ln=14,r=8,p=1$<sal>$<hash>`), e o verificador de senha do Lar aceita esse formato além do Argon2id. Assim o usuário entra com a mesma senha. Próximo passo: trocar por Argon2id no primeiro login bem-sucedido.

### Apps
Para cada app:
1. O compose vem de `compose_path`; se não existir, de `<STORE_STACKS_ROOT>/<app_id>/docker-compose.yml`; por fim de `custom_store_apps`. Sem nenhum: `manual` (o app continua rodando no projeto antigo).
2. Variáveis `${NOME}` e `${NOME:-padrão}` são resolvidas com o `.env` da pasta do app e o `env_json` do banco, porque o compose vai para outra pasta e o `.env` não vai junto. Variáveis desconhecidas ficam como estão.
3. **Volumes nomeados** viram `external: true` com o nome antigo (`<projeto>_<volume>`), senão o Docker criaria volumes novos e vazios no projeto `lar-<id>`. Volumes com `name:` próprio mantêm o nome.
4. Caminhos `/DATA/...` ficam iguais.
5. O id do Lar vem do `app_id`, normalizado para `[a-z0-9-]`, até 48 caracteres.
6. Ao aplicar (segundo PR): `docker compose -p <stack_name> down` (sem apagar volumes) e `apps::InstallCustomApp` com `source = Imported { from: "homeio" }`. Se subir no Lar falhar, o app volta a subir no projeto antigo.

## CasaOS e ZimaOS (desenho)
O ZimaOS é feito sobre o CasaOS e guarda as mesmas coisas nos mesmos lugares (a confirmar numa instalação real antes de implementar).

| Origem | Lar | Destino |
|---|---|---|
| `/var/lib/casaos/apps/<app>/docker-compose.yml` (projeto = nome do app, metadados em `x-casaos`) | app instalado | `import`. O formato é o mesmo da Loja do Lar, então o app ganha também o vínculo com o catálogo (`store_id`). |
| `/DATA/AppData/<app>` | mesma pasta | `keep`. |
| `/var/lib/casaos/db/user.db` (SQLite, senha em MD5) | conta | `manual`: MD5 não é aceito no Lar; o usuário cria a senha de novo. Só o nome é trazido. |
| `/etc/casaos/*.conf` (porta, caminhos) | — | Só para achar o resto. |
| Compartilhamentos Samba (`/etc/samba/` do CasaOS) | compartilhamentos | `later` (etapa 4b). |
| Montagens de rede e discos (serviço de armazenamento local) | montagens | `manual`. |

Detecção: existência de `/var/lib/casaos` e do serviço `casaos`.

## umbrelOS (desenho)
| Origem | Lar | Destino |
|---|---|---|
| `<raiz umbrel>/umbrel.yaml`: `user.name`, `user.hashedPassword` (bcrypt) | conta | `import`: bcrypt é aceito no verificador como formato antigo, igual ao scrypt. |
| `user.totpUri` | — | `manual` (sem 2FA ainda). |
| `umbrel.yaml` › `apps` + `app-data/<id>/docker-compose.yml` | app instalado | `import` com conversão: o compose do umbrel depende do `app_proxy` e de variáveis próprias (`APP_DATA_DIR`, `APP_<NOME>_IP`...). O conversor remove o serviço `app_proxy`, publica a porta do app (`APP_PORT`), troca `${APP_DATA_DIR}` pelo caminho real e descarta IPs fixos da rede interna. Apps que dependem de outros apps (Bitcoin, Lightning) ficam `manual`. |
| `app-data/<id>/data` | mesma pasta, referenciada pelo novo compose | `keep` (não move dados). |
| Lojas da comunidade (`appRepositories`) | lojas extras | `later`. |

Detecção: `umbrel.yaml` em `/home/umbrel/umbrel` ou na raiz de dados do umbrelOS 1.x.

## Runtipi (desenho)
Formato a confirmar numa instalação real antes de implementar.

| Origem | Lar | Destino |
|---|---|---|
| `runtipi/apps/<loja>/<app>/docker-compose.yml` (ou `docker-compose.json` nas versões novas) + `app.env` | app instalado | `import`: o compose usa variáveis próprias (`APP_DATA_DIR`, `APP_PORT`, `ROOT_FOLDER_HOST`) que são resolvidas pelo `app.env`; a rede `tipi_main_network` e os rótulos do Traefik são removidos e a porta é publicada direto. |
| `runtipi/app-data/<loja>/<app>/` | mesma pasta | `keep`. |
| `runtipi/user-config/<loja>/<app>/` (sobreposições do usuário) | aplicadas ao compose | `import`. |
| Conta no Postgres do contêiner `runtipi-db` | conta | `manual` na primeira versão (o banco fica dentro do contêiner). |
| Lojas configuradas (`appstores`) | lojas extras | `later`. |

Detecção: pasta `runtipi` com `state/` e `.env` (caminho informado pelo usuário quando não estiver em `/opt/runtipi` ou na home).

## Arquitetura
- `domain/migration`: entidades da origem (`Snapshot` com contas, apps, atalhos, compartilhamentos, montagens, ajustes, sobras), a porta `MigrationSource` e as regras que montam o `MigrationPlan`.
- `application/migration`: `PreviewMigration` (lê e monta a prévia) e `RunMigration` (aplica o que já é possível e devolve a lista com `done`).
- `infrastructure/migration`: `HomeioSource` (lê `.env`, Postgres e compose; converte senha e compose). Uma origem nova é outro adaptador da mesma porta.
- `api/migration`: `GET /api/v1/migration/homeio`.
- `server`: subcomando `lar migrate homeio [--apply --backup <pasta>]`, a checagem do backup e `LAR_HOMEIO_ENV`.
- `scripts/backup-homeio.sh`: o backup do passo 0, em shell porque roda antes de o Lar estar instalado.

## Troca no Pi do Lucas (roteiro)
1. Backup: `sudo scripts/backup-homeio.sh <disco externo>`; copiar a pasta também para o Mac.
2. Instalar o binário do Lar (compilado fora do Pi) com `LAR_FILES_ROOT=/DATA`, numa porta livre, ainda sem desligar o Home io.
3. `lar migrate homeio` e conferir a prévia.
4. `lar migrate homeio --apply --backup <pasta>`: conta criada; apps adotados quando o módulo de apps existir.
5. Entrar no Lar, conferir apps e arquivos; só então parar o `home-server`.
6. Volta: `systemctl start home-server` (e, se preciso, o `RESTORE.md` do backup).

## Casos de borda
- Home io parado: o banco ainda responde (Postgres é outro serviço). Postgres parado: erro "indisponível" com a dica de iniciá-lo.
- Usuário do Home io com nome que o Lar não aceita (ex.: espaço): `manual`.
- App com porta já usada por outro app do Lar: o módulo de apps recusa e o item fica `manual`.
- Rodar a migração duas vezes: a conta já existe (`skip`), apps já presentes são pulados.
- Volta para o sistema antigo: parar o app no Lar e `docker compose -p <projeto antigo> up -d` na pasta antiga; como os volumes e pastas são os mesmos, nada se perde.
