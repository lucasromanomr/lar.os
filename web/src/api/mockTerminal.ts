// A pretend shell for `VITE_MOCK=1`, so the Terminal app can be developed and screenshotted
// without a server. It knows a handful of commands and echoes everything else.

import type { TerminalConnection, TerminalHandlers } from "./client";

const encoder = new TextEncoder();

const MOTD = [
  "Linux lar 6.12.47+rpt-rpi-2712 #1 SMP PREEMPT Debian 1:6.12.47-1+rpt1 aarch64",
  "",
  "\x1b[2mLast login: Wed Dec  9 21:14:03 2026 from 192.168.1.20\x1b[0m",
];

const COMMANDS: Record<string, string[]> = {
  ls: ["\x1b[1;34mBackups\x1b[0m  \x1b[1;34mDocuments\x1b[0m  \x1b[1;34mDownloads\x1b[0m  \x1b[1;34mMedia\x1b[0m  docker-compose.yml  LEIA-ME.txt"],
  uname: ["Linux"],
  "uname -a": [MOTD[0]!],
  whoami: ["root"],
  uptime: [" 14:32:10 up 3 days,  4:12,  1 user,  load average: 0.42, 0.51, 0.47"],
  "docker ps": [
    "CONTAINER ID   IMAGE                      STATUS        NAMES",
    "4f2a91c0d1e2   jellyfin/jellyfin:10.10    Up 3 days     jellyfin",
    "a81c3e9f7b40   ghcr.io/immich-app/server  Up 3 days     immich_server",
    "c03d55e2a9f1   postgres:16-alpine         Up 3 days     immich_postgres",
  ],
  "df -h": [
    "Filesystem      Size  Used Avail Use% Mounted on",
    "/dev/nvme0n1p2  476G  131G  321G  29% /",
    "/dev/sda1       3.7T  3.1T  596G  84% /mnt/storage",
  ],
  help: ["Mock shell: try ls, uname -a, uptime, docker ps, df -h, clear, exit."],
};

export function mockTerminal(_cols: number, _rows: number, handlers: TerminalHandlers): TerminalConnection {
  let line = "";
  let closed = false;
  const prompt = "\x1b[1;32mroot@lar\x1b[0m:\x1b[1;34m~\x1b[0m# ";
  const write = (text: string) => !closed && handlers.onOutput(encoder.encode(text));

  setTimeout(() => {
    handlers.onOpen();
    write(`${MOTD.join("\r\n")}\r\n${prompt}`);
  }, 60);

  const run = (command: string) => {
    if (command === "exit") {
      write("logout\r\n");
      handlers.onExit(0);
      closed = true;
      handlers.onClose(true);
      return;
    }
    if (command === "clear") {
      write("\x1b[2J\x1b[H");
    } else if (command) {
      const out = COMMANDS[command] ?? [`${command.split(" ")[0]}: command not found`];
      write(`${out.join("\r\n")}\r\n`);
    }
    write(prompt);
  };

  return {
    input(data) {
      for (const ch of data) {
        if (ch === "\r") {
          write("\r\n");
          run(line.trim());
          line = "";
        } else if (ch === "\x7f") {
          if (line.length > 0) {
            line = line.slice(0, -1);
            write("\b \b");
          }
        } else if (ch === "\x03") {
          write("^C\r\n" + prompt);
          line = "";
        } else if (ch >= " ") {
          line += ch;
          write(ch);
        }
      }
    },
    resize: () => {},
    close() {
      closed = true;
    },
  };
}
