# Monitor do sistema

## Objetivo
Mostrar, na interface do Lar, como o servidor está agora: quanto de processador e memória está em uso, quanto espaço resta em cada disco, quanto tráfego passa por cada placa de rede, a temperatura da placa e quais processos estão rodando. O alvo é o Raspberry Pi 5, então a coleta precisa ser barata.

## Rotas
Todas ficam em `/api/v1/system` e, como o resto de `/api/v1`, exigem sessão quando o login existir.

| Rota | O que devolve |
|---|---|
| `GET /summary` | Resumo já existente (nome, tempo ligado, carga, memória). Não muda. |
| `GET /metrics` | Uma amostra das métricas (formato abaixo). |
| `GET /processes?sort=cpu\|memory&limit=N` | Lista de processos ordenada. |
| `GET /stream` | Server-Sent Events com uma amostra de métricas a cada 2 s. |

### Métricas
```json
{
  "cpu": { "totalPercent": 12.5, "perCorePercent": [10.0, 15.0, 12.0, 13.0] },
  "memory": { "totalBytes": 0, "usedBytes": 0, "swapTotalBytes": 0, "swapUsedBytes": 0 },
  "disks": [{ "mountPoint": "/", "device": "/dev/nvme0n1p2", "fsType": "ext4", "totalBytes": 0, "usedBytes": 0 }],
  "network": [{ "interface": "eth0", "rxBytesPerSec": 0, "txBytesPerSec": 0 }],
  "temperatureCelsius": 48.3
}
```

### Processos
```json
[{ "pid": 1, "name": "systemd", "user": "root", "cpuPercent": 0.1, "memoryBytes": 12000000, "command": "/sbin/init" }]
```

## Comportamento

### Processador
- O uso vem da diferença entre duas leituras dos contadores do kernel (`/proc/stat`): tempo ocupado dividido pelo tempo total passado entre as leituras. Tempo de espera por disco (iowait) conta como ocioso.
- Há um valor para a máquina inteira e um para cada núcleo.
- O servidor guarda só a leitura anterior. A primeira chamada depois de ligar não tem com o que comparar e responde 0.
- Valores em porcentagem com uma casa decimal.

### Memória
- Total e usada vêm de `/proc/meminfo`; usada é o total menos a memória disponível (o que o kernel pode liberar sem trocar para o disco).
- Swap: total e usado (total menos livre).

### Discos
- Lista os sistemas de arquivos montados (`/proc/mounts`) que guardam dados de verdade: ext2/3/4, xfs, btrfs, vfat, exfat, ntfs (incluindo ntfs3 e o ntfs-3g, que aparece como `fuseblk`), f2fs e zfs.
- Ignora sistemas virtuais (tmpfs, overlay, proc, sysfs, cgroup e afins).
- O mesmo dispositivo montado em vários lugares (bind mounts, subvolumes, volumes do Docker) aparece uma vez só, no primeiro ponto de montagem.
- Tamanho e uso vêm de `statvfs` no ponto de montagem. Usado é o espaço total menos o livre, igual ao `df`. Um ponto que não responde é omitido, sem derrubar a resposta.
- Caminhos com espaço (codificados como `\040` pelo kernel) são decodificados.

### Rede
- Taxa de recepção e envio em bytes por segundo, pela diferença entre duas leituras de `/proc/net/dev` dividida pelo tempo real passado.
- A interface de loopback (`lo`) fica de fora.
- Se um contador voltar para trás (interface reiniciada), a taxa daquela amostra é 0.
- A primeira leitura responde 0, como no processador.

### Temperatura
- A maior leitura entre as zonas térmicas (`/sys/class/thermal/thermal_zone*/temp`, em milésimos de grau). Sem zona legível, o valor é `null`.

### Processos
- Lê cada `/proc/<pid>`: nome e tempos de CPU de `stat`, dono e memória residente de `status`, linha de comando de `cmdline`.
- Usuário pelo nome em `/etc/passwd`; se o uid não estiver lá, aparece o número.
- `cpuPercent` é a fatia da máquina inteira usada pelo processo desde a chamada anterior (um núcleo cheio num Pi de 4 núcleos dá 25%). Na primeira chamada é 0.
- A linha de comando é cortada em 1 KiB para manter a resposta leve.
- Processos do kernel não têm linha de comando nem memória própria: o comando aparece como `[nome]` e a memória como 0.
- Um processo que termina durante a leitura é simplesmente pulado.
- `sort` aceita `cpu` (padrão) ou `memory`, sempre do maior para o menor. `limit` vai de 1 a 500, padrão 50. Valor fora disso ou não numérico responde 400 com `code: "invalid"`.

### Fluxo em tempo real
- `GET /stream` responde `text/event-stream`. Cada evento tem o nome `metrics` e os dados são o mesmo JSON de `/metrics`.
- A primeira amostra sai logo na conexão; depois, uma a cada 2 s. Um comentário de keep-alive mantém a conexão viva atrás de proxies.
- Não existe tarefa permanente: a coleta só acontece enquanto há alguém conectado e para quando a conexão fecha.
- Se uma amostra falhar, o erro vai para o log e o cliente recebe só um comentário; o fluxo continua.

## Casos de borda
- Vários clientes ao mesmo tempo dividem a mesma leitura anterior. Como as taxas usam o tempo real entre leituras, os valores continuam corretos, só com janelas menores.
- Máquinas sem swap respondem 0 nos campos de swap.
- Máquinas sem sensor (contêineres, algumas VMs) respondem `temperatureCelsius: null`.
