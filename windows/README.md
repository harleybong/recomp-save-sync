# Recomp Save Sync — Windows (Python)

**Versão 1.0.2** (Windows; Android 1.0.2, versionCode 10). Novidades
da 1.0.2: `wwhd.exe` no perfil do Wind Waker (o sync automático não
disparava porque o executável real não estava na lista), Wi-Fi
permitida, sync diário perdido que dispara ao reconectar, campo do
executável mais visível com aviso, e correções de desempenho/bateria
e do AppData — ver "Novidades da 1.0.2" abaixo e o README da raiz.

## Novidades da 1.0.2 (2026-12-05)

- **Executável do jogo:** o Wind Waker HD Recomp no PC corre como
  `wwhd.exe` — agora é o primeiro nome em `pc_process_names` do
  perfil. No diálogo "Adicionar/Editar jogo", o campo dos nomes de
  processo explica que o nome tem de ser o **exato do Gerenciador
  de Tarefas**; ao salvar, o app avisa no Registro se nenhum dos
  nomes informados estiver a correr, e o cartão do jogo mostra
  "⚠ Processo do jogo ainda não detetado" até o jogo ser visto a
  correr uma vez (aí fica confirmado e guardado em
  `process_verified` na config).
- **Wi-Fi permitida:** `allowed_wifis` na config (vazia = qualquer
  rede). Fora da rede permitida, o app nem responde à descoberta na
  rede, o sync manual é recusado com aviso e o sync diário fica
  pendente. A linha de Ligação mostra sempre o estado da Wi-Fi, com
  botões "Só nesta Wi-Fi" / "Qualquer rede" / "Editar Wi-Fi…". O
  sync local jogo↔store (dentro do PC) não é bloqueado — o celular
  só recebe o save quando voltar à rede permitida. Se o SSID não
  puder ser lido (ex.: PC por cabo), o app **não bloqueia**.
- **Sync diário perdido:** se as 06:00 passarem com o jogo aberto,
  fora da Wi-Fi permitida ou sem o celular ao alcance, o sync fica
  marcado como pendente (`daily_sync_pending`) e corre sozinho na
  próxima descoberta do celular, com a regra normal (mais recente
  vence, backup antes de sobrescrever). A linha do diário mostra
  "⏳ pendente" enquanto estiver por fazer; um sync manual completo
  também resolve o pendente.
- **Desempenho:** o reconciler usa intervalo adaptativo (30→60→120→
  240 s, teto 300 s) e só regista no log quando o estado muda — o
  aviso de "sync adiado" com o jogo aberto já não escreve uma linha
  a cada ciclo. O watcher já era orientado a transições (só reage a
  abrir/fechar).
- **AppData:** `remap_legacy_paths()` agora também reescreve
  `store_root`/`backup_root` **relativos** para o AppData — antes,
  um valor relativo (como o do `config.example.json`) escapava e
  resolvia-se na pasta de instalação. A cada arranque, o app regista
  "[app] dados em …" no Registro, para confirmar onde estão
  `config.json`, `store/` e `save-backups/`.

Servidor LAN + watcher dos jogos + reconciler (multi-jogo). Só usa a biblioteca padrão
do Python (3.10+); `psutil` é opcional.

**Multi-jogo:** o Wind Waker HD Recomp vem pré-configurado; outros jogos
recompilados (PC + Android, save compatível) são adicionados na janela
(“Adicionar jogo”) ou no `config.json` (`custom_games` + entrada em
`games`). Cada jogo tem seu watcher e reconciler próprios, e o sync pode
ser ativado/desativado por jogo. Ver `recomp_sync/profiles.py`.

## Rodar

```bat
cd windows
python app.py            :: janela (Tkinter)
python app.py --tray     :: arranca escondido na bandeja (sem abrir a janela)
python app.py --cli      :: só consola
python app.py --cli --sync-now
python app.py --discover :: procura servidores na rede (teste)
```

Na primeira execução é criado um `config.json` em
`%APPDATA%\Recomp Save Sync` (1.0.1 — antes era ao lado do `.exe`;
ver "Atualizar sem perder nada"). Se preferir editar à mão, copie
`config.example.json` para lá e ajuste. O token é gerado
automaticamente se ficar vazio — **use o mesmo
token no app Android**.

| Config | O que é |
|---|---|
| `game_folder` | Pasta do jogo no PC, ex.: `C:/Jogos/WindWakerHD` (a pasta que contém o executável; o save fica em `data/save/user/` dentro dela) |
| `port` | Porta do servidor HTTP (padrão `8765`) |
| `token` | Segredo compartilhado com o celular (header `X-Sync-Token`) |
| `store_root` | Cofre central dos saves (`store/<jogo>/`) |
| `backup_root` | Backups com timestamp (`save-backups/<jogo>/<data-hora>/`) |
| `daily_sync_enabled` | Sync diário às 06:00 ligado/desligado (padrão: ligado) |
| `last_daily_sync` | Data/hora local do último sync diário (gerido pelo app) |
| `compat_confirmed` | Jogos cuja compatibilidade de save não verificada já foi confirmada uma vez (o aviso não volta a aparecer) |

## Interface (limpa, igual ao Android)

Janela Tkinter 560×720, minimalista: cabeçalho “Recomp Save Sync”,
botões “Registro”, “Base de recomps”, “Exportar backup” e “◐ Tema escuro/claro” (tema persistido no
`config.json`), checkboxes **“Iniciar com o Windows”** e **“Sync diário às
06:00”** e botão **“Sair”**,
linha de ligação (servidor IP:porta com ponto verde;
celular encontrado ou não, com orientação; **“Último sync diário:
dd/mm/aaaa hh:mm”**), um cartão branco por jogo
com só o essencial — estado numa pílula colorida (verde Sincronizado,
âmbar A sincronizar / Pendente / Jogo aberto / Escolha a origem, cinza Nunca
sincronizado, vermelho só erro), nome em destaque, “Último sync: hoje,
14:20 · Mais recente:
PC”, **indicador de compatibilidade do save** (“✓ Save compatível PC ↔
Android” a verde, ou “⚠ Compatibilidade não verificada” a âmbar — ver
abaixo), pasta do jogo, botão azul “Sincronizar agora” (desativado
enquanto sincroniza ou com o jogo aberto; antes do sync inicial ele
diz **“Escolher origem do primeiro sync”** e abre o seletor) e ações
discretas em duas linhas: Backups · Editar · Refazer sync inicial /
Ativar-Desativar sync · Remover. Botão “+ Adicionar jogo”
em baixo. Estados vazios explicados (“Nenhum celular encontrado ainda
— abra o app no celular, na mesma Wi-Fi.”; “Nenhum jogo ainda” com
“Adicionar o primeiro jogo”).

![UI Windows — tema claro](../screenshots/windows-claro.png)
![UI Windows — tema escuro](../screenshots/windows-escuro.png)
![Seletor do sync inicial](../screenshots/windows-dialogo-inicial.png)

Paleta: fundo `#F6F6F4`, superfície `#FFFFFF`, texto `#1A1A1C`,
secundário `#71717A`, acento `#2563EB` (tema escuro: fundo `#101012`,
superfície `#1C1C1F`, texto `#F4F4F5`, acento `#60A5FA`).

Telas secundárias: **Registro** (últimas ações, sem logs na tela
principal), **Backups** (lista com data, arquivos e tamanho +
Restaurar com confirmação — o save atual é copiado antes) e
**Adicionar/Editar jogo** (secções Jogo / No PC / No Android, com
scroll; o rodapé com **Cancelar** e **Salvar** está sempre visível, e
ao salvar o jogo passa logo a ser vigiado — sem precisar reiniciar o
app; aparece uma confirmação curta “✓ … salvo”).

A UI foi verificada com screenshots reais (Xvfb) em
`../screenshots/windows-claro.png`, `../screenshots/windows-escuro.png`
e `../screenshots/windows-dialogo.png` (diálogo com o Salvar visível).

## Sync inicial — escolher a origem do primeiro sync (2026-12-05)

Na primeira vez de cada jogo, o app pergunta de qual aparelho vem o
save — não decide sozinho pelo mtime. O cartão mostra a pílula
“Escolha a origem” e o botão **“Escolher origem do primeiro sync”**:

- **Começar pelo PC (Windows)** — o save do PC vai para o celular.
- **Começar pelo celular (Android)** — o save do celular vai para o PC.

O save do outro lado fica guardado num **backup com timestamp antes
de ser substituído — nada é apagado sem backup**. Enquanto não houver
escolha, os gatilhos automáticos (fechar o jogo, arquivo alterado,
descoberta) **não sincronizam esse jogo**, e o “Sincronizar agora”
abre o seletor em vez de sincronizar às cegas. A escolha fica
guardada na config do jogo (`initial_source` / `initial_done`, em
`config.json`) e num marcador no store
(`store/.initial/<jogo>.json`, exposto em `GET`/`POST /api/initial`),
que é a fonte de verdade entre os dois aparelhos — escolher num lado
dispensa escolher no outro. Depois do primeiro sync feito, os syncs
voltam à regra normal (mtime vence). Para refazer: menu do jogo →
**“Refazer sync inicial”** (apaga só a escolha, nenhum save). Jogos
que já sincronizaram alguma vez nunca pedem o sync inicial.

### Primeiro sync travado em "Aguardando"? (0.1.5)

Depois de escolher a origem, o botão **muda de nome**: origem
**celular** → no celular **“ENVIAR SAVE DO CELULAR”** (o envio também
arranca sozinho ao abrir o app, com o jogo fechado); no PC o botão
fica desativado a dizer **“Aguardando o celular enviar o save…”**.
Origem **PC** → no PC **“Sincronizar agora (origem: PC)”**. Se tocar
no botão e não acontecer nada, abra o **Registro** — o toque fica
registado lá ("Botão tocado…") com o motivo de qualquer recusa.

### Sync inicial não sai do "a enviar o save" (0.1.6)

O caminho do save no celular estava errado (`…/files/data/save/user`
em vez de **`…/files/save/user`**) e espaços colados no caminho
(`…/Android/ data/…`) também quebravam a pasta — a 0.1.6 corrige os
dois sozinha ao atualizar no celular. Quando o upload do celular
chega, o log do PC mostra “upload inicial do celular recebido” e o
reconciler copia o save para a pasta do jogo.

## Sync diário das 06:00 (1.0)

Todos os dias às **06:00**, o app corre um sync normal de todos os
jogos ativados — sem abrir janela nem mostrar popup às 6 da manhã
(só fica no Registro: `Último sync diário: dd/mm/aaaa hh:mm`, também
visível na linha de ligação da janela principal). É um thread dentro
do app (`recomp_sync/daily.py`), de propósito em vez do Agendador de
Tarefas do Windows: funciona com o modo bandeja (o app já está a
correr em segundo plano) e não precisa de nenhuma configuração no
sistema.

- **Fuso horário: hora local do PC.** O PC do Harley está em
  America/Sao_Paulo, por isso as 06:00 são as 06:00 dele. Não há
  conversão de fuso: se o relógio do PC mudar de fuso, a hora do sync
  muda com ele.
- **PC desligado ou suspenso às 06:00:** o sync corre uma vez no
  próximo arranque (ou ao acordar), desde que o sync diário de hoje
  ainda não tenha sido feito. Antes das 06:00, nunca corre.
- **O que é sincronizado:** um sync normal por jogo — mais recente
  por mtime, backup antes de sobrescrever. Salta jogos sem pasta, com
  o sync inicial por fazer, com o jogo aberto e com a compatibilidade
  do save não verificada (salvo se já confirmada uma vez — ver
  abaixo). Se o celular estiver fora de alcance, não há nada a fazer
  do lado do PC (o sync é local, jogo ↔ store) — fica só no Registro.
- **Ligar/desligar:** checkbox **“Sync diário às 06:00”** no
  cabeçalho (`daily_sync_enabled` no `config.json`, ligado por
  defeito). Desligar tem efeito imediato, sem reiniciar.

## Base de recomps e compatibilidade do save (1.0)

O botão **“Base de recomps”** no cabeçalho abre a lista de jogos
recompilados conhecidos (PC + Android), lida de
`recomp_sync/recomps.json` — 22 jogos recolhidos em 2026-12-05 em
[quiverlauncher.com](https://quiverlauncher.com) e
[recomphaven.com](https://recomphaven.com). É uma base de **consulta**,
só de leitura: os jogos entram na janela principal pelo “Adicionar
jogo” como antes.

**Só o Wind Waker HD Recomp está verificado** — pacote Android, caminho
do save e compatibilidade do save confirmados pelo Harley no primeiro
sync (2026-12-05). Todos os outros têm pacote, caminhos e processos a
confirmar (`verified: false`, `note: "a confirmar"`): **nenhum dado
foi inventado** — os dois sites não dizem qual é o pacote Android, o
caminho do save nem se o formato do save é compatível entre PC e
Android para esses jogos. Quando alguém confirmar os dados reais de
um jogo, preenche-se a entrada em `recomps.json`.

Cada cartão de jogo mostra o indicador de compatibilidade do save:

| Indicador | Significado |
|---|---|
| ✓ Save compatível PC ↔ Android (verde) | Formato do save verificado como igual nos dois lados — sync normal. |
| Compatibilidade parcial: \<nota\> (âmbar) | Só parte do save é compatível — ver a nota antes de sincronizar. |
| ⚠ Compatibilidade não verificada (âmbar) | Ninguém confirmou que o save do PC e do Android têm o mesmo formato — **não sincronizar sem confirmar**. |

**Jogo não verificado — o que acontece:**

- O cartão mostra o aviso (“⚠ Compatibilidade não verificada” +
  “Compatibilidade do save não verificada — não sincronizar sem
  confirmar o formato do save”).
- Ao ativar o jogo ou tocar em “Sincronizar agora” (ou no sync
  inicial), aparece um diálogo de confirmação: “O save de \<jogo\>
  pode não ser compatível entre PC e Android. Sincronizar na mesma?”
  — o save atual fica sempre guardado num backup antes de ser
  substituído. Confirmar uma vez guarda o jogo em
  `compat_confirmed` no `config.json` e o aviso não volta a aparecer.
- O **sync diário das 06:00 salta** jogos não verificados e sem
  confirmação (só no Registro, sem popup).

### Tabela de compatibilidade (1.0)

| Jogo | Fonte | Save compatível PC ↔ Android |
|---|---|---|
| The Legend of Zelda: The Wind Waker HD Recomp (Android, GreenNaugahyde) | quiverlauncher.com | ✓ compatível — verificado no primeiro sync (2026-12-05): mesmos arquivos `cking`/`cking_pic_*` em `files/save/user` (Android) e `data/save/user` (PC) |
| Wind Waker HD Recompiled — Android Enhanced | quiverlauncher.com | ⚠ não verificada |
| Wind Waker HD Recompiled [Android] - Plus | quiverlauncher.com | ⚠ não verificada |
| Zelda64 Recompiled [Android] | quiverlauncher.com | ⚠ não verificada |
| Banjo: Recompiled [Android Port] | quiverlauncher.com | ⚠ não verificada |
| Goemon64Recomp-Android | quiverlauncher.com | ⚠ não verificada |
| 2 Ship 2 Harkinian [Android] | quiverlauncher.com | ⚠ não verificada |
| SpaghettiKart [Android Port] | quiverlauncher.com | ⚠ não verificada |
| Starship [Android Port] | quiverlauncher.com | ⚠ não verificada |
| Perfect Dark Port [Android] | quiverlauncher.com | ⚠ não verificada |
| CTR Native Android | quiverlauncher.com | ⚠ não verificada |
| Lighthouse [Android Port] | quiverlauncher.com | ⚠ não verificada |
| SMA3 Recomp Android | quiverlauncher.com | ⚠ não verificada |
| Sonic R Android | quiverlauncher.com | ⚠ não verificada |
| JillAndroid | quiverlauncher.com | ⚠ não verificada |
| Silksong Android | quiverlauncher.com | ⚠ não verificada |
| Super Mario Bros. Wonder Recomp | recomphaven.com | ⚠ não verificada |
| Daytona USA — daytona-arcade-recomp | recomphaven.com | ⚠ não verificada |
| The Legend of Zelda: Phantom Hourglass Recomp | recomphaven.com | ⚠ não verificada |
| Pepsiman Recompiled | recomphaven.com | ⚠ não verificada |
| F-Zero GX — fzero-gx-recomp | recomphaven.com | ⚠ não verificada |
| Dusklight — Twilight Princess (Android+iOS) | recomphaven.com (heldgames) | ⚠ não verificada |

## Rodando em segundo plano — bandeja, não serviço (2026-12-05)

O app vive na **bandeja do sistema**: fechar a janela (X) ou minimizar
**não sai do app** — esconde a janela e o servidor, o watcher e o
reconciler continuam a correr. Clicar no ícone da bandeja (menu:
**Abrir**, **Sincronizar agora**, **Sair**) ou no atalho do Menu
Iniciar volta a abrir a janela. Só “Sair” (bandeja ou botão no
cabeçalho) termina o app. A checkbox **“Iniciar com o Windows”** no
cabeçalho cria a entrada de arranque automático (chave `Run` do
registo, `HKCU\...\Run`, comando com `--tray`) — o app arranca
escondido na bandeja ao iniciar sessão. Lançar o app com ele já a
correr não abre uma segunda cópia: traz a janela existente para a
frente (mutex nomeado no Windows + socket local 127.0.0.1:18765).

> **Não é um serviço do Windows — de propósito:** um serviço corre
> na sessão 0, isolada, e **não pode mostrar janela nem ser aberto
> com um clique**. A bandeja é o padrão correto para um app com janela
> que vive em segundo plano.

O ícone da bandeja usa o `pystray` (+ `pillow`), dependência
**opcional** (o `build-installer` instala-a; ver `requirements.txt`).
Sem ela, o app funciona na mesma, só sem ícone na bandeja — fechar
esconde a janela e o atalho volta a abri-la (instância única).

## Correções 2026-12-05 (bugs reportados pelo Harley)

- **Salvar invisível no diálogo Adicionar/Editar:** o conteúdo pedia
  686 px de altura numa janela de 640 px, sem scroll, e o rodapé com
  Salvar caía para fora da janela. Agora o rodapé é fixo em baixo e só
  os campos rolam — o Salvar está sempre visível.
- **Alt-Tab não voltava ao app:** o diálogo era `transient` + `grab` —
  uma janela transient não aparece no Alt-Tab nem na barra de tarefas
  do Windows, por isso ao dar Alt-Tab só se voltava para a janela
  principal (bloqueada pelo grab) com o diálogo escondido atrás das
  outras janelas. Agora o diálogo é uma janela normal (tem a sua
  entrada no Alt-Tab), o grab é libertado ao fechar, e a janela
  principal levanta o diálogo ao recuperar o foco.
- **Salvar pedia reiniciar:** antes, guardar um jogo só gravava a
  config e pedia “reinicie o app”. Agora os serviços do jogo
  (watcher/reconciler) são parados e ligados de novo com a pasta nova
  logo ao salvar — sem sync ao (re)ligar (o watcher só age quando o
  jogo fecha).

**NUNCA sincronizar com o jogo aberto, e NUNCA ao abrir o app ou o jogo.**

1. **Jogo fechou** (`recomp_sync/watcher.py`): detecta o fim do processo
   (`Wind Waker HD.exe` etc.), espera 2 s e copia pasta do jogo → store.
2. **Arquivo novo/alterado no save** (`recomp_sync/reconciler.py`): verifica
   a pasta a cada 5 s; ao detectar mudança, espera 5 s sem nenhuma
   alteração (debounce) e sincroniza — só com o jogo fechado.
3. **Aparelho descoberto na rede** (`recomp_sync/discovery.py` +
   `reconciler.py`): ao responder ao broadcast do celular, reconcilia
   store ↔ pasta do jogo; também reconcilia a cada 30 s. É assim que o
   save vindo do celular chega à pasta do jogo **antes** de abrir o jogo.

O botão “Sincronizar agora” faz a reconciliação manual — recusado se o
jogo estiver aberto.

## Regras de sync

- Pasta do save **inteira** (`data/save/user/`), não só o `cking.sav`.
- SHA-256: hash igual = nada a fazer. Se diferir, vence o mtime mais recente.
- **Backup com timestamp antes de sobrescrever** (pasta inteira, 20 mais
  recentes mantidos). O servidor também guarda a versão antiga em
  `store/<jogo>/.versions/<data-hora>/` a cada upload.
- Libere a porta 8765 (TCP) e 8766 (UDP) no firewall do Windows para a
  rede privada, se o celular não encontrar o PC.

## Arquivos

| Arquivo | Papel |
|---|---|
| `app.py` | UI Tkinter + CLI; liga servidor, watcher, reconciler e descoberta; “Exportar backup” (`build_backup_zip`) |
| `recomp_sync/sync_core.py` | Manifesto, hash, plano de sync, backup, escrita atômica, cópia forçada do sync inicial |
| `recomp_sync/initial.py` | Estado do sync inicial (pending/awaiting/done) + marcador `store/.initial/` |
| `recomp_sync/tray.py` | Ícone da bandeja (pystray, opcional) |
| `recomp_sync/single_instance.py` | Instância única (mutex Win32 + socket local) |
| `recomp_sync/autostart.py` | Arranque automático (chave Run do registo) |
| `recomp_sync/daily.py` | Sync diário das 06:00 (hora local do PC) — decisão pura `should_run_daily()` + thread |
| `recomp_sync/recomps.json` | Base de recomps (22 jogos) + compatibilidade do save por jogo |
| `recomp_sync/profiles.py` | Perfil do jogo (adicione outros jogos aqui) + `load_recomps()` / `compatibility_for()` |
| `recomp_sync/server.py` | Servidor HTTP `:8765` (`/api/ping`, `/api/manifest`, `/api/download`, `/api/upload`, `/api/versions`, `/api/restore`, `/api/initial`) |
| `recomp_sync/discovery.py` | Descoberta UDP `:8766` (responde broadcast; callback na descoberta) |
| `recomp_sync/watcher.py` | Vigia o processo do jogo; sync só ao fechar |
| `recomp_sync/reconciler.py` | Vigia a pasta do save (debounce) + reconcilia store ↔ jogo |
| `tests/` | Testes pytest dos gatilhos e do núcleo |

## Testes

```bash
python -m pytest tests/ -v
```

**87 testes passam, 4 saltam** (só os de GUI, sem ecrã — correm com
`xvfb-run`): núcleo de sync (hash, mais-recente-vence, backup antes de
sobrescrever), gatilhos (abrir-não-sincroniza, fechar-sincroniza,
arquivo-alterado com debounce, adiado-com-jogo-aberto, descoberta),
multi-jogo (perfis, filtro `include`, migração de config), estado da
UI (direção PC/Celular, listar e restaurar backups com guarda do save
atual), **sync inicial** (sem escolha não sincroniza; origem PC e
celular forçadas com backup do lado substituído; depois volta a mtime
vence; refazer volta a pedir a origem), **segundo plano**
(instância única: a 2ª instância avisa a 1ª e sai; arranque
automático guardado em config), **sync diário das 06:00** (decisão
`should_run_daily`: antes das 06:00 nunca, às 06:00 ou no arranque
depois das 06:00 uma vez por dia, sem repetir no mesmo dia; salta
sync inicial por fazer, jogo aberto e compatibilidade não verificada)
e **base de recomps / compatibilidade** (22 entradas, só o Wind Waker
verificado e compatível, resto por confirmar sem dados inventados;
rótulos compatível/parcial/não verificada) e **atualização sem perder
nada** (o `.iss` declarado: `[Files]` nunca toca no `config.json`
real, `[InstallDelete]` só o `.exe` antigo, sem `[UninstallDelete]`,
backup `config.json.bak.<data-hora>`; simulação de atualização e de
desinstalação por cima de `config.json` + `store/` + `save-backups/`
existentes — tudo intacto; “Exportar backup” gera o zip com config +
índice do store + marcadores).

## Instalador (recomendado, no PC)

O jeito mais simples: um instalador de verdade, com atalho no Menu
Iniciar, atalho na área de trabalho (opcional) e desinstalador. O
instalador é gerado **no seu PC** (5 a 10 min na primeira vez), porque
um `.exe` Windows não pode ser compilado nesta VM Linux.

1. Copie a pasta `windows/` inteira para o PC.
2. Clique duas vezes em `build-installer.bat` e espere. Ele chama o
   `build-installer.ps1` (PowerShell), que confere o
   Python 3.12+, instala o PyInstaller, gera o `.exe` e compila o
   instalador com o Inno Setup. Se faltar Python ou Inno Setup, ele
   mostra o link para baixar e para — instale e rode o `.bat` de novo
   (ele reaproveita o `.exe` já gerado). Se o `.bat` der erro, clique com
   o botão direito em `build-installer.ps1` > Executar com o PowerShell.
3. Rode `installer-output\Recomp-Save-Sync-Setup-1.0.1.exe` e instale.
4. Abra o **Recomp Save Sync** no Menu Iniciar.

Na desinstalação, o programa e os atalhos são removidos, mas
`config.json`, `store/` (cofre dos saves) e `save-backups/` são
**mantidos** — são os seus saves e backups, e vivem em
`%APPDATA%\Recomp Save Sync`, não na pasta de instalação. Apague
essa pasta manualmente se quiser remover tudo.

## Atualizar sem perder nada (1.0 / 1.0.1)

**Atualizar sem perder nada: rode o novo Setup.exe por cima da
instalação antiga — token, jogos, saves e backups são preservados; o
desinstalador também não os apaga.**

Onde vivem os dados (1.0.1): **em `%APPDATA%\Recomp Save Sync`**
(ex.: `C:\Users\Harley\AppData\Roaming\Recomp Save Sync`) —
**não** na pasta de instalação. A 1.0.0 guardava tudo ao lado do
`.exe` em `C:\Program Files\`, que um utilizador normal não pode
escrever — o app rebentava ao arrancar com `PermissionError:
config.json` ("Failed to execute script 'app'"). A 1.0.1 corrige
isto: a pasta de instalação é só de leitura (`.exe` + README +
`config.example.json`) e os dados vivem no AppData (ver
`recomp_sync/paths.py`). Na primeira execução, o app **migra
sozinho** os dados antigos (config, store, backups, marcadores do
sync inicial) da pasta de instalação para o AppData — os originais
ficam lá, intactos, e nada se perde nem se reconfigura.

O que o instalador garante (`installer/Recomp-Save-Sync.iss`):

- `[Files]` só instala o `.exe`, o README e o
  `config.example.json` — o **exemplo**, nunca o `config.json` real
  (token, jogos, pastas, sync diário, arranque automático).
- `[InstallDelete]` só remove o `.exe` **antigo** antes de instalar o
  novo — nunca `config.json`, `store/` ou `save-backups/`.
- Antes de instalar, o instalador faz um **backup automático** do
  `config.json` existente (no AppData) para
  `config.json.bak.<data-hora>` (ex.:
  `config.json.bak.2026-12-05_183000`) na mesma pasta, por precaução.
- **Não há `[UninstallDelete]`**: o desinstalador remove só o que o
  instalador instalou (`.exe`, README, `config.example.json`,
  atalhos). O que o app criou a correr — `config.json`, `store/`
  (incluindo os marcadores do sync inicial em `store/.initial/`),
  `save-backups/` e os `config.json.bak.*` — fica.

Reconstruir o instalador (`build-installer.bat` /
`build-installer.ps1`) também é seguro repetir: o script só mexe na
pasta do **código-fonte** (gera `dist\` e `build\` com o PyInstaller
e `installer-output\` com o Setup.exe) e nunca toca na pasta de
instalação — não tem nenhum comando de apagar fora dessas pastas de
artefactos.

### Fazer backup das configurações / Exportar (1.0)

O botão **“Exportar backup”** no cabeçalho da janela guarda, num só
clique, um zip em Downloads
(`Recomp-Save-Sync-backup-<data-hora>.zip`) com:

- `config.json` — token, jogos, pastas, sync diário, arranque automático;
- `store-index.json` — índice do store: por jogo, os ficheiros com
  tamanho, mtime e SHA-256, mais o estado do sync inicial;
- `store/.initial/<jogo>.json` — os marcadores do sync inicial.

Os ficheiros de save em si **não** vão no zip — ficam em `store/`,
que o instalador e o desinstalador preservam (ver acima). O zip é a
rede de segurança extra: se alguma coisa correr mal numa
reinstalação, a config e o estado do sync inicial repõem-se a partir
dele. A exportação nunca altera a config nem o store, e fica
registada no Registro.

**Firewall:** o instalador não abre portas sozinho. Na primeira
execução, o Windows pode perguntar — libere na rede **privada**
(portas 8765 TCP e 8766 UDP), senão o celular não encontra o PC.

## Gerar só o .exe (alternativa manual, no PC)

```bat
pip install pyinstaller
pyinstaller Recomp-Save-Sync.spec
```

O `.exe` fica em `dist/`. O `config.json`, o `store/` e o
`save-backups/` ficam ao lado do `.exe` (o app usa a pasta do executável
como base quando empacotado — ver `_app_dir()` em `app.py` — e não a
pasta temporária do PyInstaller).
