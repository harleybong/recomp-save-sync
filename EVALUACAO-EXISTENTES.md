# Avaliação de apps existentes — Wind Waker HD Recomp (PC + Android)

Data: 2026-12-05. Decisão do Harley: **continuar o app próprio**.
Conclusão: **nenhum dos 5 resolve o caso completo**. O Syncthing-Fork é o único que vale um teste rápido só com configuração; o balatro-save-sync é o melhor modelo de arquitetura para copiar.

## Requisitos do Harley (referência para a tabela)

| # | Requisito |
|---|---|
| R1 | Jogo: Zelda Wind Waker HD Recomp — PC (`<pasta-do-jogo>/data/save/user/`) e Android GreenNaugahyde (`Android/data/org.wwhdrecomp.app/files/save/user/`), pasta `user/` inteira (`cking.sav`, `cking_miiverse.sav`, `cking_pic_order*.sav`…) |
| R2 | Windows + Android **nativo** (o app Android é o `org.wwhdrecomp.app`, não um jogo Windows rodando por emulador no celular) |
| R3 | Só rede local (mesmo Wi-Fi), sem nuvem |
| R4 | Automático ao abrir/fechar o jogo |
| R5 | Acesso a `Android/data/org.wwhdrecomp.app/` no Android 13+ **sem root**, via Shizuku |
| R6 | Backup antes de sobrescrever qualquer save |

## Resumo

| App | R1 Wind Waker | R2 Win+Android nativo | R3 LAN | R4 auto abrir/fechar | R5 Shizuku / sem root | R6 backup antes | Veredito |
|---|---|---|---|---|---|---|---|
| 1. Syncthing / Syncthing-Fork | ✅ pasta genérica, o próprio fork cita Syncthing | ✅ | ✅ (com ajustes) | ❌ sync contínuo, sem gatilho de jogo | ⚠️ parcial — ver abaixo | ⚠️ versionamento, não snapshot por sync | **Único testável hoje só com configuração** |
| 2. OmniSave | ⚠️ genérico, configurável | ❌ Android só via GameHub/Winlator/Box64 | ❌ usa pendrive/pasta em nuvem | ✅ wrapper lança/salva ao sair | ❌ sem Shizuku | ✅ escrita atômica | Não serve |
| 3. SaveState | ⚠️ genérico, emuladores | ⚠️ Android é alfa v0.8 | ⚠️ SMB/WebDAV/Drive/Git | ❌ agendamento é roadmap | ❌ exige ROOT p/ `Android/data` | ✅ ZIP + rotação | Não serve |
| 4. Ludusavi | ⚠️ genérico, 19 mil jogos no PC | ❌ sem Android | ❌ não sincroniza entre SOs | ❌ backup manual/CLI | ❌ sem Android | ✅ backup | Não serve |
| 5. balatro-save-sync | ❌ só Balatro | ✅ PC+Android, mas só Balatro | ✅ HTTP na rede local | ✅ o mais próximo do ideal | ❌ não precisa — o código roda *dentro* do jogo | ✅ backups locais + 50 versões no servidor | **Melhor modelo, não reutilizável como está** |

## 1. Syncthing / Syncthing-Fork — o único que vale testar antes de programar

**O que é:** sync P2P genérico de pastas, Windows + Android, gratuito e open-source.

**A favor:**
- O próprio fork do Wind Waker para Android foi preparado para ele: “Save folders and save files can be shared with a sync tool such as Syncthing: folders are made group-writable”. Na 0.9.9a: as pastas de save passaram a ser `drwxrws---` e os arquivos `rw-rw-r--`, “so a tool like Syncthing can sync them”.
- Sync contínuo entre pastas arbitrárias, sem nuvem, com versionamento (“plus versioning that keeps old or deleted files”).

**Contra — e é aqui que ele pode falhar no S25+:**
- O seletor de pastas do Android bloqueia `Android/data`: “You cannot select the root of your internal storage or the `Android/data` folder through the standard UI anymore”. O Syncthing-Fork tenta contornar com “All Files Access” (`MANAGE_EXTERNAL_STORAGE`), mas não há garantia de que isso libere `Android/data/org.wwhdrecomp.app/` no Android 15/16 do S25+ — e o próprio wiki do projeto alerta contra sincronizar `Android/data`: “Syncing constantly changing files like logs or databases is not supported”.
- Não tem gatilho de abrir/fechar jogo: sincroniza sempre que o arquivo muda — inclusive enquanto o jogo está aberto, o que pode gerar conflito/arquivo a meio da escrita.
- Sem regra de conflito pensada para jogo (novo por mtime/hash, “não jogue nos dois ao mesmo tempo”) e sem snapshot com timestamp antes de cada sobrescrita — só versionamento genérico.
- Por padrão usa descoberta global e relays, não só LAN: “local discovery…; global discovery…; NAT traversal; and relays”. Para ficar só na rede local é preciso desligar descoberta global e relay nas configurações.

**Teste rápido (15 min, sem programar nada):** instalar Syncthing no PC + Syncthing-Fork no celular, dar “All files access”, tentar adicionar a pasta `Android/data/org.wwhdrecomp.app/files/save` e a pasta `data/save` do PC, desligar global discovery/relays, jogar 1 minuto no PC, fechar, ver se o save chega no celular — e o inverso. **Se esse teste falhar no acesso à pasta (o mais provável no Android 13+), o Syncthing está descartado e o app próprio é o caminho.**

## 2. OmniSave — bom no PC, não existe para o Wind Waker nativo no Android

“OmniSave is a free, open-source game-save synchronization tool for Windows, macOS, and Android. It runs as a launch wrapper, placing saves in a game’s local directory before launch and backing them up after the game exits. Save data can remain on a portable drive or in a cloud-synced folder”. O gatilho abrir/fechar é exatamente o pedido (R4) e a versão 0.2.0 tem escrita atômica.

**Por que não serve:** o Android dele foi testado só “on Windows 10, macOS through CrossOver and Wine, and Android through GameHub with Winlator and Box64” — ou seja, jogo de PC rodando dentro de emulador no celular, não o app nativo `org.wwhdrecomp.app`. E o transporte é pendrive/pasta em nuvem, não LAN + Shizuku. Não há como apontá-lo para `Android/data/org.wwhdrecomp.app/` de fora do jogo.

## 3. SaveState — Android alfa, exige root

“Optional synchronization can use Google Drive, WebDAV, FTP/FTPS, SMB or network folders, and Git”, e “A separate Android app is in pre-release alpha and supports emulator detection, save scanning, ZIP backup and restore”.

**Por que não serve:** o app Android “is in pre-release alpha” e “Some Android emulator saves in protected Android/data paths require a rooted device and superuser access through Root mode” — o oposto do requisito R5 (Shizuku, sem root). O próprio README do app Android confirma: “Root mode (Settings): toggle to use root (via libsu)… Requires a rooted device and granting superuser access”. Além disso, é focado em emuladores, não no Wind Waker Recomp, e o agendamento automático no Android é item de roadmap, não recurso pronto.

## 4. Ludusavi — só PC, não sincroniza

“Ludusavi is a tool for backing up your PC video game save data, written in Rust”, “Available for Windows, Linux, and Mac”, com “more than 19,000 games”. É excelente para backup no PC, mas **não tem Android, não tem sync entre dispositivos e não tem gatilho de abrir/fechar jogo**. No máximo serviria como backup extra no PC. Descartado para o objetivo.

## 5. balatro-save-sync (tobfd) — a arquitetura certa, para o jogo errado

É o projeto mais próximo do que o Harley quer — e a prova de que o padrão funciona:

- “Automatic, Steam-Cloud-style save sync between **Balatro on PC (Steam)** and the **Android build made with balatro-mobile-maker**, through a tiny self-hosted server in your home network. No cable, no ADB, no manual save transfers”.
- “You start the game | Newer saves are pulled from the server *before* Balatro reads them… You play | Every change is uploaded within ~10 seconds, and once more when you quit”.
- Backup: “every local file that gets replaced is copied to `balatro_sync/backups/` in the save folder first (last 20 snapshots), the server keeps the last 50 versions of every file, with **Restore** buttons”.
- Servidor: “a single Python file without dependencies”, porta 8765; “plain HTTP with a shared token, intended for your **home network only**… Don't expose port 8765 to the internet”.

**Por que não dá para usar como está:** o sync roda *dentro* do jogo — mod Lovely no PC e APK remendado no Android (`make_patched_exe.py` injeta o código de sync no `Balatro.exe` e o balatro-mobile-maker gera o APK). O Wind Waker HD Recomp não tem esse ponto de injeção (não há Lovely/mod equivalente), e o save dele no Android está numa pasta bloqueada (`Android/data`), enquanto no Balatro o código de sync já está dentro do próprio app e lê os próprios arquivos — por isso ele pode dizer “No cable, no ADB”. Adaptar o balatro-save-sync para o Wind Waker exigiria reescrever o cliente Android (Shizuku) e o cliente PC (vigiar o processo em vez de mod) — ou seja, programar o app próprio de qualquer forma, usando este projeto só como referência de arquitetura (servidor Python sem dependências na porta 8765, token, backup antes de sobrescrever, pull ao abrir / push ao fechar).

## Veredito final

**Nenhum dos 5 cumpre todos os requisitos hoje, só com configuração.**

- **Testar primeiro (rápido e barato): Syncthing-Fork** — é o único com chance real, por causa da preparação do fork do Wind Waker para sync. Se ele conseguir ler/escrever `Android/data/org.wwhdrecomp.app/files/save/user/` no S25+, ele resolve R1–R3 e R6 (via versionamento) e o app próprio não seria necessário — faltariam só o gatilho abrir/fechar e a regra de conflito de jogo, que dá para contornar com disciplina (só jogar num aparelho por vez, com o jogo fechado no outro).
- **Se o Syncthing falhar no acesso (cenário esperado no Android 13+): programar o app próprio**, copiando a arquitetura do balatro-save-sync (servidor HTTP Python na LAN, porta 8765, token, backup antes de sobrescrever, pull ao abrir / push ao fechar) e acrescentando a camada que nenhum dos 5 tem: **cliente Android com Shizuku** para ler/escrever a pasta bloqueada.

*Decisão do Harley em 2026-12-05: continuar o app próprio — ver `README.md`.*
