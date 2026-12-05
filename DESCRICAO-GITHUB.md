# Recomp Save Sync

Sincroniza os saves dos seus jogos recompilados entre o **PC (Windows)** e o **celular (Android)** — só na rede local, sem nuvem, sem conta, sem root.

> **Versão 1.0.2** — Android 1.0.2 (versionCode 10) + Windows 1.0.2.
>
> **1.0.2 corrige o sync automático do Wind Waker:** o executável real do jogo no PC é `wwhd.exe`, que não estava na lista de processos do perfil — por isso o app nunca detectava o jogo a abrir/fechar. Também traz Wi-Fi permitida (escolhe em que rede o sync pode acontecer), sync diário perdido que dispara ao reconectar, e otimizações de desempenho e bateria.
> Testado de verdade: o primeiro sync do Wind Waker HD Recomp (celular → PC) foi feito em 2026-12-05 num Galaxy S25+.

## Para quem é

Para quem joga **recompilações** (recomps) que têm versão de PC **e** de Android com o **mesmo formato de save** — por exemplo, The Legend of Zelda: The Wind Waker HD Recomp (projeto ZeldaWWHDRecomp no PC, fork GreenNaugahyde no Android). Você joga no PC, fecha o jogo, e o save já está no celular quando você abrir o jogo lá — e vice-versa.

## O que ele faz

- **Sync automático ao fechar o jogo** — o gatilho principal. Fechou o jogo num lado, o save vai para o outro sozinho. Nunca sincroniza com o jogo aberto, nunca sincroniza ao abrir o app (o save não carregaria a tempo).
- **Sync diário às 06:00** — todo dia, às 6 da manhã, ele sincroniza todos os jogos ativados (só se o jogo estiver fechado e o PC estiver ao alcance na rede; se o PC estiver desligado, ele faz o sync perdido na próxima vez que ligar). Se as 06:00 passarem com o celular fora da rede ou o PC desligado, o sync fica pendente e dispara sozinho assim que os aparelhos se reencontrarem. Dá para desligar com o interruptor/caixa "Sync diário às 06:00" nos dois lados.
- **Wi-Fi permitida** — dá para escolher em que rede(s) Wi-Fi o sync pode acontecer. Fora da rede permitida, nada de descoberta, sync automático ou sync diário em segundo plano; o sync manual mostra um aviso e não roda. Sem nada marcado, funciona em qualquer rede (como antes). No Android, ler o nome da rede exige a permissão de localização, pedida na hora de escolher a rede.
- **Sync ao detectar mudança no save** — arquivo novo ou alterado na pasta do save dispara um sync, com debounce, só com o jogo fechado.
- **Sync na descoberta na rede** — quando os aparelhos se encontram no mesmo Wi-Fi, comparam os saves e sincronizam o mais novo.
- **Botão "Sincronizar agora"** — manual, nos dois lados; recusado se o jogo estiver aberto.
- **Backup antes de sobrescrever** — todo save substituído fica guardado com timestamp antes da troca. Nada é apagado sem backup.
- **SHA-256 + mais recente vence** — hash igual = nada a fazer; se diferir, vence o save mais recente por data de modificação.
- **Sync inicial com escolha da origem** — na primeira vez de cada jogo, o app pergunta de qual aparelho vem o save (PC ou celular). O outro lado fica em backup. Depois disso, os syncs decidem sozinhos pelo mais recente.
- **Shizuku, sem root** — no Android 13+, o acesso a `Android/data` é bloqueado para apps comuns. O app usa o Shizuku (fork thedjchi, v13.7.0, com início automático e watchdog) para ler/escrever a pasta do save sem root.
- **Modo bandeja no Windows** — fechar ou minimizar esconde o app na bandeja do sistema (Abrir / Sincronizar agora / Sair); o servidor e os vigias continuam rodando. "Iniciar com o Windows" liga o app escondido no login.
- **Base de recomps com detecção automática** — o app traz uma base com 22 jogos recompilados com versão Android (de [quiverlauncher.com](https://quiverlauncher.com/) e [recomphaven.com](https://recomphaven.com/)). No celular, ele verifica os pacotes instalados e adiciona sozinho os jogos que encontrar. O botão "Ver jogos de recomp" lista todos, com "Instalado" / "Não instalado".
- **Indicador de compatibilidade do save** — cada jogo mostra se o save é compatível entre PC e Android: "Save compatível PC ↔ Android", "Compatibilidade parcial" ou "Compatibilidade não verificada". Só o Wind Waker está verificado até agora (ver tabela abaixo); os outros não sincronizam sem você confirmar o formato do save primeiro.
- **Atualizar sem perder nada** — o instalador do Windows nunca apaga `config.json` (token, jogos, pastas), a pasta `store/` (saves sincronizados), `save-backups/` nem os marcadores do sync inicial. Reinstalar por cima mantém tudo; o desinstalador também não os apaga. Há ainda o botão "Exportar backup", que gera um zip com as configurações em Downloads.

## Como funciona (arquitetura)

```
Celular (Android)                    PC (Windows)
┌──────────────────────┐            ┌──────────────────────┐
│ Recomp Save Sync     │  HTTP      │ Recomp Save Sync     │
│  · Shizuku UserService│ ◄────────► │  · Servidor HTTP:8765│
│    (lê/escreve o save │  LAN       │  · Descoberta UDP:8766│
│    em Android/data)  │  token     │  · Vigia de processo │
│  · Acesso de uso     │  X-Token   │  · Vigia de pasta    │
│    (detecta jogo      │            │  · Reconciler (30 s) │
│     aberto/fechado)  │            │  · store/ (cofre)    │
└──────────────────────┘            └──────────────────────┘
```

- **Só rede local:** HTTP na porta 8765 + descoberta por broadcast UDP na porta 8766. Nada sai para a internet.
- **Autenticação por token:** o PC gera um token (`config.json`, em `%APPDATA%\Recomp Save Sync` no Windows); o celular usa o **mesmo** token em Ligação. Token diferente = HTTP 401 e o sync não acontece.
- **Android:** o save é lido/escrito por um UserService do Shizuku, que roda como shell (uid 2000) e executa comandos (`stat`, `base64`) na pasta do jogo.
- **Windows:** o servidor guarda os saves em `store/<jogo>/` e o reconciler copia o save mais novo para a pasta do jogo (com backup da versão antiga em `.versions/`).

## Requisitos

- **PC:** Windows 10/11, Python 3.12+ (só para gerar o instalador; o app instalado não precisa de Python) e Inno Setup 6 (só para gerar o Setup.exe).
- **Celular:** Android 11+ (testado no Android 17 / Galaxy S25+), app Shizuku fork thedjchi v13.7.0 instalado e pareado (depuração sem fios, uma vez só) com "Iniciar ao ligar" e "Watchdog" ligados.
- **Rede:** PC e celular no mesmo Wi-Fi.
- **Jogo:** a sua própria cópia do jogo (o app não inclui nenhum arquivo de jogo, dump, `.wud`/`.wua` nem chaves).

## Instalação

### 1. No PC (2 passos)

1. Baixe o código-fonte, abra a pasta `windows/` e rode `build-installer.bat` (ele instala o Python/PyInstaller/Inno Setup se precisar e gera o instalador).
2. Rode o `Recomp-Save-Sync-Setup-1.0.1.exe` gerado em `windows/installer-output/`.

> **Atualizar sem perder nada:** rode o novo Setup.exe por cima da instalação antiga — token, jogos, saves e backups são preservados; o desinstalador também não os apaga.

### 2. No celular

1. Instale o Shizuku fork thedjchi (`downloads/shizuku-v13.7.0-thedjchi.apk`), pareie uma vez (depuração sem fios) e ligue "Iniciar ao ligar" + "Watchdog" nas configurações dele.
2. Instale o `app-debug.apk` (APK 1.0, na raiz do zip de entrega / na Release v1.0.0).
3. No app: **Ligação** → coloque o IP do PC e **o mesmo token do PC** (ele aparece no Registro do app do PC) → "Pedir permissão ao Shizuku" → "Permitir acesso de uso".
4. No cartão do jogo, escolha a origem do primeiro sync ("Começar pelo PC" ou "Começar pelo celular").

## Capturas de tela

### Windows

![Windows — tema claro](screenshots/windows-claro.png)
![Windows — tema escuro](screenshots/windows-escuro.png)
![Windows — diálogo do sync inicial](screenshots/windows-dialogo-inicial.png)

### Android

> As capturas do Android são feitas no Galaxy S25+ e adicionadas aqui na próxima atualização. Para contribuir: tire um print da tela principal e do Registro e coloque em `screenshots/` com o nome `android-principal.png` / `android-registro.png`.

## Compatibilidade do save (tabela)

Só o Wind Waker HD Recomp tem a compatibilidade do save **verificada** (primeiro sync real, celular → PC, em 2026-12-05). Os outros jogos da base estão listados como **não verificados**: o app mostra o aviso e não sincroniza sem você confirmar o formato do save.

| Jogo | Compatibilidade do save | Fonte |
|---|---|---|
| The Legend of Zelda: The Wind Waker HD Recomp | ✅ Compatível — mesmos arquivos (cking, cking_pic_*) em `files/save/user` (Android) e `data/save/user` (PC) | quiverlauncher.com |
| Wind Waker HD Recompiled — Android Enhanced | ❓ Não verificada | quiverlauncher.com |
| Wind Waker HD Recompiled [Android] - Plus | ❓ Não verificada | quiverlauncher.com |
| Zelda64 Recompiled [Android] | ❓ Não verificada | quiverlauncher.com |
| Banjo: Recompiled [Android Port] | ❓ Não verificada | quiverlauncher.com |
| Goemon64Recomp-Android | ❓ Não verificada | quiverlauncher.com |
| 2 Ship 2 Harkinian [Android] | ❓ Não verificada | quiverlauncher.com |
| SpaghettiKart [Android Port] | ❓ Não verificada | quiverlauncher.com |
| Starship [Android Port] | ❓ Não verificada | quiverlauncher.com |
| Perfect Dark Port [Android] | ❓ Não verificada | quiverlauncher.com |
| CTR Native Android | ❓ Não verificada | quiverlauncher.com |
| Lighthouse [Android Port] | ❓ Não verificada | quiverlauncher.com |
| SMA3 Recomp Android | ❓ Não verificada | quiverlauncher.com |
| Sonic R Android | ❓ Não verificada | quiverlauncher.com |
| JillAndroid | ❓ Não verificada | quiverlauncher.com |
| Silksong Android | ❓ Não verificada | quiverlauncher.com |
| Super Mario Bros. Wonder Recomp | ❓ Não verificada | recomphaven.com |
| Daytona USA — daytona-arcade-recomp | ❓ Não verificada | recomphaven.com |
| The Legend of Zelda: Phantom Hourglass Recomp | ❓ Não verificada | recomphaven.com |
| Pepsiman Recompiled | ❓ Não verificada | recomphaven.com |
| F-Zero GX — fzero-gx-recomp | ❓ Não verificada | recomphaven.com |
| Dusklight — Twilight Princess | ❓ Não verificada | recomphaven.com |

Para verificar um jogo novo: confirme o pacote Android e o caminho do save no celular, compare os arquivos com a pasta do PC e, se forem os mesmos, atualize a entrada em `android/app/src/main/assets/recomps.json` e `windows/recomp_sync/recomps.json` (mesma lista nos dois lados).

## Perguntas frequentes / problemas

- **"Token diferente" / HTTP 401** — o token do celular tem que ser **exatamente igual** ao do PC, sem espaços. Copie o token do Registro do app do PC e cole em Ligação no celular.
- **"Pasta OK: 0 arquivo(s)" / save não encontrado** — confira o caminho do save no celular em Editar jogo → "Testar pasta (Shizuku)". No Wind Waker Android o caminho certo é `…/files/save/user` (**sem** o `data/`). Espaços no caminho (`…/Android/ data/…`) também quebram a pasta — a 1.0 remove os espaços sozinha.
- **Sync não sai do "a enviar o save"** — a 1.0 registra cada passo no Registro (ping, arquivos encontrados, cada envio) e desiste com o motivo após 60 s, em vez de ficar em silêncio.
- **Shizuku diz que já está rodando, mas não inicia** — no app Shizuku, toque em Parar, espere e toque em Começar até aparecer "Shizuku is running".
- **"Sincronizar agora" não aparece** — enquanto o sync inicial não for escolhido, o botão abre o seletor de origem em vez de sincronizar.
- **Jogo aberto** — o sync espera o jogo fechar nos dois lados; é de propósito, para nunca sobrescrever um save no meio do jogo.

## Licença

Sugestão: **MIT** (veja `LICENSE`). O projeto é um trabalho de fã, sem afiliação com a Nintendo, com os projetos Recomp ou com o Shizuku.
