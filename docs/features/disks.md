# Discos

## Objetivo
Mostrar os discos físicos ligados ao servidor (NVMe, SATA, cartão SD, pendrive ou HD externo por USB), o estado de saúde de cada um e avisar quando um disco começa a dar sinais de defeito. Também permite montar e desmontar discos removíveis para que o conteúdo apareça no app de Arquivos.

O uso de espaço dos sistemas de arquivos montados continua sendo do Monitor do sistema (`/api/v1/system/metrics`). Aqui o assunto é o aparelho: modelo, número de série, partições e saúde.

## Rotas
Todas ficam em `/api/v1/disks` e exigem sessão.

| Rota | O que faz |
|---|---|
| `GET /` | Lista os discos com suas partições e a última saúde conhecida (lida pela tarefa de fundo). |
| `GET /{nome}/health` | Lê a saúde de um disco agora (roda o `smartctl` uma vez). |
| `POST /{partição}/mount` | Monta uma partição de disco removível em `Volumes/`. Responde com o ponto de montagem. |
| `POST /{partição}/unmount` | Desmonta uma partição montada pelo Lar e apaga a pasta vazia. |
| `GET /alerts` | Alertas recentes (os 100 mais novos), com a marca de dispensado. |
| `POST /alerts/{id}/dismiss` | Marca um alerta como visto. |

### Lista
```json
{
  "checkedAt": "2026-12-10T18:00:00Z",
  "disks": [{
    "name": "sda", "model": "WD Elements", "serial": "WX1234", "sizeBytes": 2000398934016,
    "transport": "usb", "rotational": true, "removable": false, "system": false,
    "partitions": [{
      "name": "sda1", "fsType": "exfat", "label": "Fotos", "uuid": "1234-ABCD", "sizeBytes": 2000396836864,
      "mountPoint": "/DATA/Volumes/Fotos", "totalBytes": 2000000000000, "usedBytes": 500000000000
    }],
    "health": { "status": "warning", "temperatureCelsius": 41, "powerOnHours": 12000,
                "attributes": [{ "name": "reallocatedSectors", "value": 8 }],
                "issues": [{ "code": "reallocated_sectors", "severity": "warning", "value": 8 }] }
  }]
}
```
`health` é `null` enquanto a primeira leitura não terminou. `checkedAt` é `null` no mesmo caso. `system` indica o disco que guarda a raiz do sistema, os dados do Lar ou a raiz de arquivos.

## Comportamento

### Quais discos aparecem
- Vêm do `lsblk` em JSON, com tamanhos em bytes. Só entram aparelhos do tipo disco; partições aparecem dentro do seu disco.
- Ficam de fora: dispositivos de memória e compressão (`zram`, `ram`), arquivos montados como disco (`loop`), as áreas internas de eMMC (`mmcblkNbootN`, `mmcblkNrpmb`) e leitores vazios (tamanho 0).
- Nomes que não sejam só letras minúsculas e números (por exemplo volumes LVM ou criptografados) são ignorados; partições desse tipo não podem ser montadas pelo Lar.
- Um pendrive formatado sem tabela de partições (o sistema de arquivos ocupa o disco inteiro) aparece com uma partição de mesmo nome do disco, para que possa ser montado do mesmo jeito.
- Tipo de ligação: `nvme`, `sata` (inclui `ata`), `usb`, `sd` (nomes `mmcblk*`) ou `other`.
- Versões antigas do `lsblk` escrevem números e booleanos como texto; as duas formas são aceitas.

### Saúde
O estado vem do SMART (`smartctl --json=c --all /dev/<disco>`) e é traduzido por regras puras do domínio:

| Situação | Estado |
|---|---|
| Teste geral do SMART reprovado | falhando |
| Atributo ATA abaixo do limite do fabricante agora | falhando |
| Setores realocados > 0 | atenção |
| Setores pendentes > 0 ou incorrigíveis offline > 0 | atenção |
| NVMe: aviso crítico de confiabilidade degradada ou só leitura | falhando |
| NVMe: outros bits de aviso crítico (reserva, temperatura, memória volátil) | atenção |
| NVMe: reserva disponível abaixo do limite (ou de 10% se o limite for 0) | atenção |
| NVMe: desgaste ≥ 90% | atenção; ≥ 100% falhando |
| NVMe: erros de mídia > 0 | atenção |
| Temperatura ≥ 55 °C em HD ou ≥ 70 °C em SSD/NVMe | atenção |
| Sem nada disso | saudável |

- O estado final é o pior entre os problemas encontrados. Cada problema vira um item em `issues` com um código (o texto para o usuário fica na interface, traduzido).
- Cartões SD e eMMC não têm SMART: o estado é `unknown` com o motivo `no_smart`. Não é erro.
- Pendrives e adaptadores USB que não repassam o SMART: o Lar tenta de novo com `-d sat`; se ainda falhar, o estado é `unknown` com `smart_unsupported`.
- Disco sem resposta de teste geral e sem detalhes conhecidos: `unknown`.
- O código de saída do `smartctl` é um conjunto de bits. Só os bits 0 e 1 (comando inválido, aparelho não abriu) contam como falha da leitura; os demais (disco falhando, erros no registro) são informação e a saída JSON é lida normalmente.
- Sem o `smartctl` instalado: `GET /{nome}/health` responde 503 (`unavailable`) e a lista mostra `unknown` com `smart_tool_missing`. O servidor continua funcionando.

### Monitor de fundo e alertas
- Uma tarefa de fundo lê o SMART de todos os discos ao ligar e depois a cada 6 horas, um disco de cada vez, e guarda o resultado na memória. A lista nunca roda o `smartctl`: só lê esse último resultado.
- Quando o estado de um disco piora em relação ao último estado conhecido (saudável → atenção, atenção → falhando, saudável → falhando), o Lar grava um alerta na tabela `disks_alerts` e escreve um aviso no log. A futura central de notificações lê dessa tabela.
- `unknown` nunca gera alerta e não apaga o último estado conhecido: um disco em atenção que falha uma leitura e volta em atenção não gera alerta repetido.
- Depois de reiniciar o servidor, o último estado conhecido vem do alerta mais recente daquele disco; assim um disco que já estava em atenção não gera alerta a cada reinício.
- Discos são identificados pelo nome (`sda`, `nvme0n1`). Se um USB trocar de nome entre leituras, conta como disco novo.
- `GET /{nome}/health` lê de novo na hora, mas não altera o resultado da tarefa de fundo nem gera alerta.
- A tarefa termina junto com o servidor (sinal de desligar); um `smartctl` em andamento é encerrado.

### Montar
- O cliente manda só o nome da partição, nunca um caminho. O nome precisa ser letras minúsculas e números (`^[a-z0-9]+$`, até 32 caracteres) e precisa existir na lista atual do `lsblk`.
- Só partições de discos removíveis ou ligados por USB. Outro disco responde 403.
- Nunca partições do disco que guarda `/`, `LAR_DATA_DIR` ou `LAR_FILES_ROOT` (403), mesmo que seja USB.
- A partição precisa ter um sistema de arquivos conhecido: ext2/3/4, btrfs, xfs, f2fs, vfat, exfat, ntfs, ntfs3 ou hfsplus. Outros (swap, LUKS, LVM) respondem 400.
- Partição já montada responde 409.
- Destino: `<LAR_FILES_ROOT>/Volumes/<rótulo ou nome>`. O rótulo é limpo: `/`, `\` e caracteres de controle viram `_`, espaços nas pontas e pontos no começo saem, no máximo 64 caracteres; se sobrar vazio, `.` ou `..`, usa o nome da partição. Se a pasta já existir, tenta `Fotos 2`, `Fotos 3`... até 99.
- Opções sempre `nosuid,nodev,noexec`: nada no disco externo pode virar programa com privilégios no servidor.
- Se o `mount` falhar, a pasta criada é apagada.
- Duas montagens ao mesmo tempo nunca correm juntas: montar e desmontar passam por uma trava única, e o estado é relido depois de pegar a trava. Dois pedidos para a mesma partição resultam em uma montagem e um 409.

### Desmontar
- Mesmas regras de nome. A partição precisa estar montada, e o ponto de montagem precisa estar diretamente dentro de `<LAR_FILES_ROOT>/Volumes`; o resto (raiz, discos internos, montagens feitas fora do Lar) responde 403.
- Disco ocupado responde 409.
- Depois de desmontar, a pasta é apagada se estiver vazia.

### Processos externos
- `lsblk`, `smartctl`, `mount` e `umount` rodam com argumentos separados, sem shell, com tempo limite (10 s para `lsblk`, 60 s para `smartctl`, 30 s para montar e desmontar). Passado o limite, o processo é encerrado e a resposta é erro.
- Programa ausente responde 503 (`unavailable`).
- Só um `smartctl` roda por vez no servidor inteiro: pedidos repetidos de saúde entram na fila em vez de abrir um processo cada.
- Montar e desmontar continuam até o fim mesmo se o navegador desistir do pedido no meio, para não deixar pasta vazia nem trava presa.

## Casos de borda
- Disco removido entre a lista e o pedido: 404.
- Rótulo com `../` ou `/`: `../etc` vira `_etc`, `a/b` vira `a_b`; o nome nunca sai de `Volumes/`.
- Pasta com o mesmo nome que seja um link simbólico nunca é reaproveitada: o Lar cria sempre uma pasta nova.
- `smartctl` antigo sem `--json`: a leitura falha como erro externo (500) e a lista mostra `unknown` com `smart_read_failed`.
- Disco em repouso (HD parado): a leitura acorda o disco. Evitar isso fica para depois.
