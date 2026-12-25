# Recomp Save Sync 2.0 — reescrita em Rust

Objetivo: reescrever o app Windows (Python) em Rust — mesmo comportamento e
mesmo protocolo HTTP/UDP — e depois o núcleo de sync do Android em Rust via NDK
(UI e Shizuku continuam Kotlin). Branch `rust-rewrite`; nunca tocar `main` nem a
linha 1.1.x. Versão alvo: 2.0.

## Regras permanentes

- **Só edição de código; nada de compilar localmente** (nada de `cargo
  build/check/test` local — o GitHub Actions valida: ver
  `.github/workflows/rust.yml`, que corre `cargo fmt`, `cargo clippy` e
  `cargo test` no Windows e no Ubuntu a cada push nesta branch).
- Cada push precisa de aprovação do Harley.
- **Paridade com a 1.1.x (regra permanente, 2026-12-09):** tudo o que existe
  na 1.1.11 (e o que entrar depois nela) tem de existir na versão Rust
  também, em funcionalidade. O rebrand é visual, não pode cortar recurso.
- **Rebrand do Windows (direção confirmada pelo Harley, 2026-12-09):** a
  interface Windows da versão Rust tem de ficar **parecida com o app de
  Android** (mesma identidade visual, adaptada para desktop só onde for
  inevitável). A interface do Android NÃO muda. Ver a proposta em
  `rust/rebrand-windows-android-mirror.md` — prévia aprovada pelo
  Harley em 2026-12-09; UI completa implementada no Passo 4.

## Ordem do trabalho

1. Windows primeiro (2–3 semanas): binário `recomp-sync` com o mesmo protocolo.
2. Núcleo Android em Rust via NDK (3–4 semanas), UI Kotlin por cima.
3. Testes e correções (1–2 semanas).

## Protocolo (não mudar — compatibilidade com o app atual)

- HTTP na LAN, porta 8765; descoberta UDP na porta 8766.
- Token gerado no PC (config.json), copiado para o celular.
- Regras de sync: nunca sincronizar com o jogo aberto; só quando o jogo fecha,
  quando arquivos mudam (com debounce, jogo fechado) ou na descoberta na LAN
  (jogo fechado). Backup com timestamp antes de sobrescrever, SHA-256, o mais
  novo por mtime vence após o sync inicial.
- Perfis por jogo em `recomps.json` (só Wind Waker verificado; BOTW em 1.1.0).

## Progresso

### Passo 1 (07/12/2026): scaffold do workspace + este plano. ✅

### Passo 2 (09/12/2026): núcleo Windows completo (CLI/serviço). ✅

Fonte portada: a versão antiga em Python da main (1.1.11) + `App` de
o `app.py` da versão antiga em Python. Tudo em `rust/recomp-sync/`:

| Módulo Rust | Origem Python | O que faz |
|---|---|---|
| `src/sync_core.rs` | `sync_core.py` | scan, SHA-256 (com cache), `plan_sync` (newest-wins), backup com timestamp, `force_copy_folder`, `apply_plan_local`, `prune_backups`, `list_backups`, `restore_backup`, `write_atomic` |
| `src/server.rs` | `server.py` | HTTP 8765: ping, manifest, download, upload (com versões), versions, restore, initial GET/POST; token `X-Sync-Token` |
| `src/watcher.rs` | `watcher.py` | poll do processo (2 s), sync jogo -> store ao fechar (com espera de 2 s), sync inicial |
| `src/reconciler.rs` | `reconciler.py` | fingerprint (tamanho+mtime, 5 s), debounce 5 s, tick periódico adaptativo (30 s -> 300 s), gatilho de descoberta |
| `src/profiles.rs` | `profiles.py` + `recomps.json` | perfis (Wind Waker verificado, BOTW desativado), `recomps.json` embutido + ficheiro junto ao exe, `compatibility_for` |
| `src/initial.rs` | `initial.py` | marcador `store/.initial/<id>.json`, estados pending/awaiting/done |
| `src/discovery.rs` | `discovery.py` | UDP 8766, resposta JSON, `local_ip` com cache de 60 s, gate de Wi-Fi |
| `src/daily.rs` | `daily.py` | sync diário das 06:00 (hora local), `should_run_daily`, pendente |
| `src/updater.rs` | `updater.py` | `check_for_update` (API GitHub), download com `.part`, `launch_installer` |
| `src/i18n.rs` | `i18n.py` | 209 chaves PT+EN+ES (176 do Python + `games.title` da UI + 32 novas da UI completa); `Translator` com fallback PT |
| `src/export.rs` | `build_backup_zip` (`app.py`) | exportar backup (zip com `config.json` + índice, sem saves); escritor ZIP mínimo próprio (só "stored", sem dependência nova) |
| `src/recompa.rs` | `RecompaCatalog` (Android) | catálogo Recompa: 3 URLs, cache 24 h, fallback para `recomps.json` embutido (23 jogos); `to_game_profile` nasce desativado, sem caminhos |
| `src/ui_app.rs` | `app.py` (UI) | UI egui completa (4 telas + diálogos) — ver Passo 4 |
| `src/ui_tray.rs` | `tray.py` | bandeja do sistema (`tray-icon` 0.21): Abrir / Sincronizar agora / Sair; ícone desenhado em código (seta circular azul) |
| `src/wifi.rs` | `wifi.py` | `parse_netsh_ssid`, `current_ssid`, `wifi_allowed` |
| `src/paths.rs` | `paths.py` | dados em `%APPDATA%/Recomp Save Sync`, migração 1.0.1 |
| `src/config.rs` | `app.py` (config) | `config.json`, defaults, migração single-game, token `token_hex(16)` |
| `src/service.rs` | `App` (`app.py`) | orquestração sem GUI: start/stop, `sync_now`, `run_daily_sync`, `choose_initial_sync`, `on_game_event`, Wi-Fi, compatibilidade |
| `src/autostart.rs` | `autostart.py` | chave Run do Windows (HKCU) |
| `src/single_instance.rs` | `single_instance.py` | instância única via socket 127.0.0.1:18765 |
| `src/log.rs` | `log=print` | log partilhável entre threads |
| `src/main.rs` | `run_cli` (`app.py`) | binário `recomp-sync`: serviço, `--sync-now`, `--check-update`, `--config`, `--version` |
| `tests/sync_roundtrip.rs` | — | integração: ida e volta com backup + formato do manifesto |
| `recomps.json` | `recomps.json` | cópia verbatim da base de recomps |

Testes: unitários dentro dos módulos (`sync_core`, `config`, `profiles`,
`initial`, `server`, `discovery`, `watcher`, `reconciler`, `daily`, `wifi`,
`updater`) + integração em `tests/`. Correm no Actions (`cargo test`).

Dependências (só o essencial, crates estáveis): `serde`/`serde_json`, `sha2`,
`chrono`, `tiny_http`, `getrandom`, `ureq`, `filetime`, `winreg` (só Windows),
`tempfile` (só testes). UI (só Windows): `eframe`/`egui` 0.32,
`tray-icon` 0.21 (bandeja, partilha o winit 0.30 com o eframe 0.32),
`rfd` 0.18 (seletor de pasta nativo).

### Passo 3 (09/12/2026): decisões do Harley + esqueleto da UI em egui. ✅ (prévia)

Decisões dele (2026-12-09), aplicadas nesta rodada:
1. **Framework: egui/eframe** — a MAIS LEVE em uso (RAM/arranque), não o
   menor exe. Com base nas medições publicadas: egui arranca em 200–300 ms
   com RAM nativa baixa (~80–110 MiB no conjunto nativo); Tauri tem exe
   menor mas carrega WebView2/Chromium (~200 MiB RAM); Slint tem binário
   maior (~13 MiB). Escolha registada também no doc de rebrand.
2. **mtime SEM tolerância de 2 s** — mantém-se o código, como o Python
   realmente faz (a docstring fala nela, o código não aplica). Confirmado
   em `sync_core.rs` (`plan_sync` compara o mtime exato); sai da lista
   de pendentes.
3. **ES incluído** — a Rust já nasce com espanhol: 209 chaves PT+EN+ES
   em `i18n.rs` (ver "ES" abaixo). Idioma detetado/resolvido em PT/EN/ES.
4. **VERSION 2.0.2 no `/api/ping`** — confirmado, o Android só exibe,
   não compara. Mantém-se a versão do pacote.

UI Windows (`src/ui_app.rs`, `eframe` 0.32 / `egui` 0.32, só no Windows —
o binário continua a compilar no Ubuntu sem ela): navegação lateral fixa
(Início, Ligação, Configurações, Log), Principal com cartões reais do
`Service` + "Apoie o projeto" (Ko-fi abre o link), Ligação com servidor
IP:porta + token + Wi-Fi + sync diário, Configurações com idioma
(PT/EN/ES, ligado ao `Service`) e tema, Log com as linhas reais (teto
300). `recomp-sync` sem argumentos abre a UI; `--service` corre só o
serviço sem janela; `--demo` abre a UI com um cartão de exemplo.
**Prévia:** `rust/preview-rebrand-windows.html` (mockup estático da
Principal, com alternância escuro/claro) — **aprovada pelo Harley**;
a UI completa foi implementada a seguir (Passo 4).

### Passo 4 (09–10/12/2026): UI Windows completa + bandeja. ✅ (por validar no Actions)

Prévia aprovada; as 4 telas foram implementadas em `src/ui_app.rs`
(~2 800 linhas) sobre o `Service`, sem lógica de sync na UI:

- **Início:** banner de atualização (só com versão nova), cartão
  Ligação (servidor IP:porta + celular), cartão sync diário 06:00,
  cartões de jogo (só instalados; pílula de estado, capa com inicial,
  último sync + direção, compatibilidade, aviso de processo, pasta,
  nota do sync inicial, botão 48dp), "+ Adicionar jogo" e
  "Escolher jogo", "Apoie o projeto" no fim.
- **Menu ⋮ do cartão:** Backups, Editar, Refazer sync inicial,
  Ativar/Desativar, Remover (com confirmação).
- **Diálogos:** adicionar/editar jogo (secções Jogo/PC/Android,
  seletor de pasta nativo via `rfd`), sync inicial (PC/celular),
  backups (lista + restauro com confirmação prévia), Wi-Fi
  (SSIDs separados por vírgula, "usar a atual"), "Escolher jogo"
  (busca + paginação de 50 em 50 — Space task 24 —, fonte
  rede/cache/embutida, já configurado → abre edição, não
  verificado → pede confirmação), atualização (verificar, notas
  truncadas a 2000 chars, download + `launch_installer`),
  confirmação genérica. Diferença face ao Python: **os diálogos
  do egui não são modais** (o egui não tem janelas modais) — são
  janelas centradas com X; o fluxo é o mesmo.
- **Ligação:** servidor + token com "Copiar token", celular, Wi-Fi
  ("Só nesta Wi-Fi" / "Qualquer rede" / "Editar Wi-Fi…").
- **Configurações:** idioma, tema, arranque com o Windows
  (`--tray`), sync diário, secção de atualização.
- **Log:** "Exportar backup" (zip em Downloads) e "Copiar registro".
- **Bandeja** (`src/ui_tray.rs`, `tray-icon` 0.21): menu
  Abrir / Sincronizar agora / Sair; fechar (X) esconde a janela;
  `--tray` arranca escondido; 2ª instância mostra a janela
  (`SingleInstance` + canal). Sem bandeja (falha ao criar), a UI
  continua normal, como o Python sem pystray.
- **Novos métodos no `Service`** (para a UI): `phone_last_seen`,
  `set_daily_sync_enabled`, `save_game_profile`, `remove_game`,
  `set_game_enabled`, `list_backups`, `restore_backup`,
  `export_backup`.
- **`i18n.rs`: 177 → 209 chaves** (32 novas da UI completa, PT/EN/ES;
  ES novo a rever pelo Harley — ver "ES" abaixo). Validado por
  script: 209 únicas e ordenadas, sem vazias, mesmos
  `{placeholders}` nas 3 línguas, sem `%1$s`; todas as chaves
  usadas pela UI existem.
- **Correção feita na revisão desta rodada:** o diálogo de
  confirmação perdia título/corpo no 2.º frame (os textos eram
  retirados com `take` para desenhar e nunca repostos) — agora
  repõe o diálogo local no original quando continua aberto.

### Passo 5 (10/12/2026): núcleo Android via NDK — COMEÇADO. ✅ (ponte pronta; Kotlin intocado)

Desenho em `rust/android-ndk-core.md`. O Kotlin continua dono de
tudo o que é Android (Shizuku, `SyncClient`, workers, UI); o Rust
decide O QUÊ copiar:

- **Crate novo `rust/recomp-sync-android/`** (cdylib
  `librecompsavesync.so`): 5 funções JNI para a classe
  `com.recompsavesync.sync.RustCore` (a criar) — `planSync`,
  `planInitialSync`, `sha256Hex`, `globMatch`, `version`. Erros
  devolvem `null` ao Kotlin. Lógica pura em `src/plan.rs` (4 testes).
- **`sync_core.rs` (Windows): `plan_sync_lazy`** — como o `plan_sync`,
  mas sem exigir o hash dos dois lados: mesmo tamanho+mtime = igual
  sem ler o arquivo (a otimização 1.0.1 do `SyncEngine` Kotlin),
  senão pede o hash local em `need_hash` e o Kotlin volta a chamar
  com ele preenchido. 2 testes novos; o `plan_sync` do Windows não muda.
- **`rust/Cargo.toml`** — workspace com os dois crates (o workflow
  `rust.yml` corre em `rust/`; sem workspace o `cargo` nem
  encontrava o manifesto).
- Falta (próxima rodada): `RustCore.kt`, reescrever o
  `SyncEngine.sync()`/`syncForced()` por cima do plano, integração
  no Gradle (`cargo-ndk`, `arm64-v8a` primeiro), teste no aparelho.

### O que falta (próximas rodadas)

1. **Validar no Actions** — o push desta rodada ainda não foi feito
   (aguarda aprovação única do Harley); o CI corre `cargo fmt`,
   `cargo clippy` (`-D warnings`) e `cargo test` no Windows e no
   Ubuntu. Atenção: o `rustfmt` 1.11 local ordena imports ao
   contrário do resto do código (ex.: `{print_log, LogFn}` em vez
   de `{LogFn, print_log}`) — o código segue o estilo já existente
   no repo; ficheiros pré-existentes (`service.rs`, `config.rs`,
   `daily.rs`, `autostart.rs`) já divergem do `rustfmt` 1.11, por
   isso o `cargo fmt --check` do CI merece um olhar quando correr.
2. **Paridade fina a confirmar no Actions** — ver "Divergências e pendentes"
   abaixo; nada disto trava o núcleo, mas tem de ser resolvido antes do 2.0.
3. **Núcleo Android via NDK** (fase 2, em curso — Passo 5) — falta
   o `RustCore.kt`, a migração do `SyncEngine` e o teste no aparelho.
4. **OpenRad como fase 2** (Space task 26) — depois do núcleo Windows a
   sincronizar na LAN; modo opt-in "sync fora de casa (experimental)".

## Divergências e pendentes (não inventar — anotado, não chutado)

- **Deteção de processo:** o Python prefere `psutil` e cai para `tasklist`.
  Em Rust usa-se o `tasklist` diretamente (com `CREATE_NO_WINDOW`, a mesma
  flag do Python — sem piscar a janela de cmd) e `/proc` no Linux. A
  comparação é por nome exato; o fallback `tasklist` do Python procurava a
  substring na saída. Refinamento futuro: API Toolhelp32 no Windows.
- **`fnmatch`:** o Python usa `fnmatch.fnmatch`, que no Windows é
  case-insensitive; o port Rust casa sem normalizar a caixa. A normalizar
  por SO (pendente).
- **Decodificação do netsh:** o Python tenta utf-8, cp850 e cp1252. O Rust
  tenta UTF-8 e depois latin-1 (aproximação prática de cp1252). SSIDs com
  caracteres fora do latin-1 podem ler-se mal (pendente, baixo impacto).
- **Idioma do sistema:** o Python lê `locale.getlocale()` + variáveis de
  ambiente; o Rust lê só as variáveis (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`,
  `LANG`). Refinamento futuro: `GetUserDefaultUILanguage` no Windows.
- **ES (espanhol) — FEITO (decisão do Harley, 2026-12-09):** a Rust já
  nasce com ES. `i18n.rs` tem 209 chaves PT+EN+ES: 74 vindas do
  `values-es` do Android (main 1.1.11) + 4 corrigidas à mão (ver abaixo)
  + 130 traduções novas do PT + `games.title` ("Juegos", do Android).
  Terminologia seguida: a do `values-es` (teléfono, copia de seguridad,
  sincronización, save, PC). O `Translator` resolve PT/EN/ES com
  fallback para PT; `SUPPORTED_LANGUAGES` inclui Español.
  - Correções a chaves vindas do Android: `msg.first_sync_done_pc`
    (o fuzzy tinha casado com a versão "teléfono" — corrigido para
    "el origen fue el PC"), `compat.partial_short` (o Android traz
    `%1$s` a mais — cortado para "Compatibilidad parcial"),
    `update.up_to_date` (o Android omite `{version}` — reposto),
    `btn.add_game` (reposto o `+` do PT).
  - Traduções novas a rever pelo Harley (130 chaves — `ES_NEW_TRANSLATIONS`):
    backups.restore, backups.restore_title, backups.title,
    btn.export_backup, btn.quit, btn.recomps, btn.theme_dark,
    btn.theme_light, btn.update_available, btn.wifi_any, btn.wifi_edit,
    btn.wifi_only_here, card.choose_initial, card.initial_android,
    card.initial_pc, card.initial_pending, card.last_sync_date,
    card.last_sync_today, card.last_sync_yesterday, card.no_folder,
    card.no_games_body, card.sync_initial_pc, card.waiting_phone,
    card.wifi_paused, confirm.compat_body, confirm.export_body,
    confirm.export_failed_body, confirm.remove_body, confirm.restore_body,
    confirm.restored_body, conn.daily_off, conn.daily_on_never,
    conn.daily_pending, conn.no_phone, conn.phone_ago, conn.phone_now,
    conn.server, export.done_title, export.failed_title,
    game.android_save_path, game.choose_folder, game.folder,
    game.folder_required, game.id, game.include, game.name_required,
    game.pc_process_hint, game.pc_process_names, game.pc_save_rel,
    initial.body, initial.footer, initial.from_android, initial.from_pc,
    initial.title, log.title, msg.autostart_failed,
    msg.autostart_windows_only, msg.close_game_first,
    msg.first_sync_waiting, msg.game_saved, msg.no_folder_sync,
    msg.open_selector_failed, msg.settings_saved, msg.state_read_failed,
    msg.sync_enabled, msg.waiting_phone, msg.wifi_any,
    msg.wifi_blocked_sync, msg.wifi_only_here, msg.wifi_read_fail,
    proc.warn, recomps.android_package, recomps.android_save,
    recomps.header, recomps.pc_save, recomps.pending, recomps.source,
    recomps.title, recomps.unavailable, settings.autostart,
    settings.language_auto, status.wifi_blocked, update.current,
    update.downloaded, update.downloading, update.failed,
    update.installer_open, update.later, update.notes, wifi.any,
    wifi.blocked, wifi.body, wifi.current, wifi.current_unknown,
    wifi.heading, wifi.ok, wifi.unknown_allowed, wifi.unknown_any,
    mais 32 da UI completa (Passo 4): choose.already_added,
    choose.count, choose.empty, choose.loading, choose.no_match,
    choose.note_path, choose.refresh, choose.search, choose.show_more,
    choose.source_cache, choose.source_embedded, choose.source_network,
    choose.title, choose.unverified_body, choose.unverified_confirm,
    choose.unverified_title, choose.use_game, dialog.close, dialog.no,
    dialog.yes, home.choose_game, home.connection_title,
    home.daily_title, log.copy, msg.game_removed, msg.log_copied,
    msg.token_copied, nav.home, tray.open, tray.quit, tray.sync_now,
    conn.copy_token.
  - Validação feita por script (sem compilar): as 209 chaves têm ES
    não vazio e os mesmos `{placeholders}` do PT; sem `%1$s` restante.
    25 chaves portadas do Python não são usadas pela UI Rust (a janela
    "Base de recomps" foi substituída pelo "Escolher jogo", e há
    rótulos de botão e mensagens de flash alternativas): `recomps.*` (7),
    `btn.quit`, `btn.recomps`, `btn.settings`, `btn.theme_dark`,
    `btn.theme_light`, `dialog.close`, `dialog.no`,
    `msg.autostart_windows_only`, `msg.close_game_first`,
    `msg.open_selector_failed`, `msg.state_read_failed`,
    `confirm.export_body`, `confirm.export_failed_body`,
    `backups.restored`, `choose.note_path`, `settings.cancel`,
    `settings.save`, `update.downloaded`. Mantêm-se no dicionário
    para o port ficar completo; se o Harley preferir, removem-se.
    (As chaves `status.*` e `dir.*` parecem sem uso à primeira vista,
    mas são usadas via `match` em `status_text`/`direction_text`.)
- **Modo "só sincronizar manualmente" (1.1.9) e intervalo de visita do PC:**
  são do lado ANDROID — não existem na config do Windows Python e por isso
  não existem no Rust Windows. Nada a fazer aqui.
- **Instância única:** o Python usa mutex Win32 + socket; o Rust usa só o
  socket (127.0.0.1:18765). O comportamento observável é o mesmo; o mutex
  nomeado é um refinamento futuro.
- **`SyncServer.games` / `DiscoveryResponder.games`:** no Python são listas
  mutáveis atualizadas ao salvar na UI (`restart_game_services`). No Rust
  são fixas no arranque — `restart_game_services` ainda não as atualiza
  (pendente: partilhar a lista com `Arc<Mutex<...>>` ou reler por chamada).
- **`sync_now` sem watcher:** o Python reinicia os serviços do jogo quando
  o watcher não existe (pasta configurada depois do arranque); o Rust
  marca erro. Pendente (precisa de um `Weak<Service>` nos callbacks).
- **Tolerância de 2 s no mtime — DECIDIDO (Harley, 2026-12-09):**
  mantém-se o código, SEM tolerância. A docstring do Python fala nela,
  mas o código compara o mtime exato e o Rust faz o mesmo.
- **`VERSION` no `/api/ping` — CONFIRMADO (Harley, 2026-12-09):** o
  Android só exibe a versão, não compara. O Rust usa a versão do
  pacote (2.0.2); o `sync_core.py` tinha `VERSION = "1.1.2"`
  desatualizado.
- **Limites honestos do egui (UI):** não há widgets nativos — cartões,
  pílulas e botões são desenhados com `Frame`/`Button` e os tokens do
  Android são aproximados onde o egui não chega: a aba ativa usa o
  accent a ~25% (o doc pede 20%), os botões usam `fill` + cantos do
  doc (12dp) mas sem o mesmo efeito de elevação/sombra do Android, e
  não há "seguir o tema do sistema" (só escuro/claro manual — o
  "sistema" só se o framework o suportar sem custo, e no egui teria
  custo). Contorno: os tokens de cor/tipografia/espaçamento são os
  exatos do Android e a estrutura das telas é a mesma; a fidelidade
  fica no layout + cores, não nos controlos nativos.
- **Cobertura de testes do servidor:** os endpoints HTTP têm testes de
  `safe_rel`/`parse_query`, mas não um teste de servidor ligado (o
  `tiny_http` real). A adicionar quando o Actions validar o resto.

## Mapa Python → Rust (ponto de partida)

- `sync_core.py` da versão antiga em Python → núcleo: scan, hash, comparação, transferência.
- `server.py` da versão antiga em Python → servidor HTTP; `watcher.py` → vigia de pastas.
- `profiles.py` da versão antiga em Python + `recomps.json` → perfis de jogos.
- `updater.py` da versão antiga em Python → checagem de atualização (releases/latest).
- `i18n.py`, `wifi.py`, `paths.py` → apoio (idioma, Wi-Fi, AppData).
