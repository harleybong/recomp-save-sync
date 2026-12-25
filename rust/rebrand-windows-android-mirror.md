# Rebrand Windows — espelho do Android

> **Estado: IMPLEMENTADA (09–10/12/2026) — prévia aprovada pelo Harley.**
> Prévia (09/12/2026): `rust/preview-rebrand-windows.html` — mockup
> estático da Principal (tema escuro/claro) + esqueleto egui em
> `rust/recomp-sync/src/ui_app.rs` (`--demo` mostra o cartão de
> exemplo). Framework decidido (ver §6). **A UI completa foi
> implementada a seguir** (4 telas + diálogos + bandeja — ver
> `rust/README.md`, Passo 4); falta validar no Actions.
> Direção confirmada por ele em 2026-12-09: a interface Windows da versão
> Rust (2.0) tem de ficar **parecida com o app de Android**. A interface do
> Android NÃO muda. O rebrand é visual — **não pode cortar recurso**
> (regra permanente de paridade com a 1.1.x).

## 1. De onde vem o visual (fonte, não invenção)

Extraído do Android atual (main, 1.1.11):

- `android/app/src/main/res/values/colors.xml` (tema claro) e
  `values-night/colors.xml` (tema escuro, padrão desde a 1.1.0)
- `values/themes.xml` (`AppTheme`, `DayNight`, sem ActionBar)
- `layout/activity_main.xml`, `activity_connection.xml`,
  `activity_settings.xml`, `activity_log.xml`, `bottom_nav.xml`,
  `item_game_card.xml`, `support_section.xml`
- `drawable/card_background.xml`, `btn_primary.xml`, `btn_kofi.xml`,
  `btn_outline.xml`, `bottom_nav_background.xml`,
  `bottom_nav_active.xml`, `status_pill.xml`, `dot.xml`

O Windows Python (o `app.py` da versão antiga em Python, `THEMES`) já partilha a paleta com o
Android — o tema **claro é idêntico** nos dois lados. O rebrand é, na
prática: adotar os tokens exatos do Android no tema escuro (que hoje difere
ligeiramente) e adotar o **layout** do Android (4 telas + barra de navegação
+ cartões + secção de apoio).

## 2. Tokens visuais (copiar, não reinterpretar)

### Cores

| Papel | Claro | Escuro (padrão) |
|---|---|---|
| `bg` (fundo) | `#F6F6F4` | `#0B0E13` |
| `surface` (cartão) | `#FFFFFF` | `#171C24` |
| `text` | `#1A1A1C` | `#E6E9EF` |
| `secondary` | `#71717A` | `#9AA4B2` |
| `border` | `#E7E7E4` | `#262E3A` |
| `accent` | `#2563EB` | `#5B9DFF` |
| `accent_fg` (texto sobre accent) | `#FFFFFF` | `#0B0E13` |
| `ok` | `#16A34A` | `#3FB950` |
| `warn` | `#D97706` | `#D29922` |
| `error` | `#DC2626` | `#F85149` |
| `muted` | `#9C9C9E` | `#6E7681` |
| Ko-fi (botão, cor da marca) | `#FF5E5B` (texto `#FFFFFF`) | igual |

Diferenças face ao Windows Python atual (só no escuro): fundo `#0F0F11` →
`#0B0E13`, superfície `#1B1B1F` → `#171C24`, texto `#F4F4F5` → `#E6E9EF`,
secundário `#A1A1AA` → `#9AA4B2`, borda `#2C2C31` → `#262E3A`, acento
`#60A5FA` → `#5B9DFF`, ok `#4ADE80` → `#3FB950`, warn `#FBBF24` →
`#D29922`, error `#F87171` → `#F85149`, muted `#71717A` → `#6E7681`.
O tema claro não muda nada.

### Cantos, espaçamentos, tipografia

| Elemento | Android | Notas |
|---|---|---|
| Cartão | raio 16dp, borda 1dp `border`, fundo `surface`, padding 16dp | `card_background.xml` |
| Botão primário | raio 12dp, fundo `accent`, texto `accent_fg`, altura 48dp, texto 14sp bold | `btn_primary.xml`; desativado = fundo `border` |
| Botão outline | raio 12dp, transparente, borda 1dp `accent`, texto `accent` | `btn_outline.xml` |
| Botão Ko-fi | raio 12dp, fundo `#FF5E5B`, texto branco, altura 48dp | `btn_kofi.xml` |
| Pílula de estado | raio total (999dp), padding 10dp horizontal / 4dp vertical, texto 13sp bold | `status_pill.xml`; fundo tintado com a cor do estado, texto com a cor sólida do estado |
| Ponto de estado | círculo 10dp, cor do estado | `dot.xml` |
| Barra de navegação | pílula raio 28dp, fundo `surface`, borda 1dp, elevação 8dp, padding 6dp, margem 16dp dos lados e embaixo | `bottom_nav_background.xml`; aba ativa com fundo `#332563EB` (accent a 20%) e raio 20dp (`bottom_nav_active.xml`) |
| Padding da tela | 20dp | conteúdo rola até à barra fixa (1.1.11) |
| Gap entre cartões | 12dp | `layout_marginBottom` do cartão |
| Gap entre secções | 24dp | `layout_marginTop` |
| Título da tela | 22sp, bold, `text` | ex.: nome do app na Principal |
| Subtítulo | 14sp, `secondary`, margem 4dp | |
| Título de secção | 15–16sp, bold, `text` | ex.: "Jogos", "Wi-Fi" |
| Corpo | 14sp, `text` | |
| Texto secundário | 12–13sp, `secondary` | último sync, dicas |
| Ícone de navegação | 24dp, rótulo 11sp | aba inativa em `muted`, ativa em `accent` |
| Capa do jogo | 72×72dp, inicial do nome 28sp bold em `accent` quando não há capa | arte via catálogo (SteamGridDB/Recompa) |

### Estados do cartão (pílula + ponto)

Os mesmos do Windows (`STATUS_META` em `app.py`, partilhados com o
Android): `synced` → `ok`; `syncing`, `open`, `pending`,
`awaiting_initial`, `wifi_blocked` → `warn`; `never`, `disabled` →
`muted`; `error` → `error`. No Android a pílula lê-se à primeira vista
pela cor (tema escuro inspirado no painel do OpenStreamMS v2.3.2).

### Secção "Apoie o projeto" (1.1.10, igual nos dois lados)

Cartão no **fim das 4 telas**: ☕ + "Apoie o projeto" (16sp bold), texto
de apoio (13sp, `secondary`), botão Ko-fi 48dp ("Apoiar no Ko-fi",
`#FF5E5B`) e a URL `ko-fi.com/harleynascimento` centrada (12sp,
`secondary`). No Windows atual já existe no fim da janela
(`support_section.py`); no rebrand mantém-se no fim de cada tela.

## 3. Mapa tela a tela (Android → Windows Rust)

| Tela Android | Conteúdo (Android) | Windows Rust (proposta) |
|---|---|---|
| **Principal** (`activity_main`) | Título + subtítulo; banner de atualização (só quando há versão nova); cartão Ligação (PC + Shizuku, com pontos de estado); "Jogos" + cartões; botão "+ Adicionar jogo" (outline); cartão sync diário 06:00 (switch + último sync); botão "Escolher jogo" (outline, base de recomps); texto dos gatilhos; Apoie o projeto | Igual, com adaptações: o cartão Ligação mostra **PC + IP/token** (lado servidor) em vez de PC + Shizuku — Shizuku não existe no Windows; o switch do sync diário e o último sync mantêm-se; "Escolher jogo" abre a base de recomps (~818 jogos, com a otimização de lazy loading da Space task 24). Os botões de topo do Windows atual (Registro, Base de recomps, Configurações, tema, Sair) **saem do cabeçalho** — passam para a navegação (ver §4). |
| **Ligação** (`activity_connection`) | IP do PC, token, botão "Procurar PC" (descoberta); secção Wi-Fi (rede atual, SSIDs permitidos, "usar a atual"); secção Shizuku (estado, instalar) | Igual na estrutura, com o lado invertido (é o PC que **é** o servidor): mostra IP local + porta 8765 + token (com copiar), estado da descoberta UDP, secção Wi-Fi permitida (a mesma do Windows atual: `allowed_wifis`, "só nesta Wi-Fi" / "qualquer rede"), e **sem** secção Shizuku — em vez dela, estado do servidor HTTP (a ouvir / porta). |
| **Configurações** (`activity_settings`) | Idioma (sistema/PT/EN/ES), tema (escuro/claro/sistema), gatilho do PC, intervalo de visita, "só manual", atualização (versão, verificar, nota sem instalação silenciosa), recuperação/bateria | Idioma (auto/PT/EN/ES — ES incluído na 2.0, ver README), tema (escuro/claro; "sistema" não há no egui sem custo — fica escuro/claro manual), arranque com o Windows, sync diário 06:00, atualização (versão 2.0.2, verificar, baixar Setup.exe — o instalador pede confirmação, nada silencioso). **Fora:** gatilho do PC, intervalo de visita, "só manual" e recuperação/bateria — são recursos do Android, não existem no Windows 1.1.11 e a paridade não os exige no Windows. |
| **Log / Registro** (`activity_log`) | Texto do registro, "Partilhar registro", "Limpar crash" | Texto do registro (últimas 300 linhas, como o `log_q` do Python), botões "Exportar backup" e "Partilhar/Copiar registro". "Limpar crash" não existe no Windows (é ficheiro de crash do Android) — não replicar. |
| **Cartão de jogo** (`item_game_card`) | Capa 72dp (ou inicial), nome 17sp bold, último sync 13sp, aviso 13sp `warn`, ponto + pílula de estado, linha de compatibilidade 12sp, botão "Sincronizar agora" 48dp (primário), menu ⋮ (ações secundárias) | Igual, com a capa maior no desktop (ex.: 96px) e o botão "Sincronizar agora" com a mesma regra (recusado com o jogo aberto). Ações do menu ⋮: Backups, Editar, Repor sync inicial, Ativar/Desativar, Remover — as mesmas do Windows atual. |
| **Diálogos** (fora das 4 telas) | Escolha do sync inicial (origem PC/celular), adicionar/editar jogo, backups, Wi-Fi | Mantêm-se como diálogos/janelas no Windows, com os mesmos tokens (cartão 16dp, botões 12dp, padding 20dp). O seletor de origem do sync inicial é o mesmo fluxo (PC → copia forçada + marca feito; celular → espera o save). |

## 4. Adaptações para desktop (só onde é inevitável)

1. **Navegação: barra lateral esquerda em vez de barra inferior fixa.**
   Porquê: no celular a barra inferior está ao alcance do polegar; no PC,
   uma barra inferior fixa rouba altura vertical (o conteúdo principal do
   app são listas de cartões) e o padrão desktop é a navegação lateral ou
   as abas no topo. Decisão: **barra lateral fixa à esquerda** (ícone 24px
   + rótulo, mesmas 4 entradas — Início, Ligação, Configurações, Log —,
   aba ativa com o fundo `#332563EB` / accent a 20% e texto em `accent`),
   com o conteúdo à direita. Alternativa descartada: abas no topo
   (pior para janelas estreitas e menos parecida com o Android, onde a
   navegação é uma pílula destacada). O comportamento é o mesmo do Android
   (1.1.11): o conteúdo rola só até ao fim, nada fica coberto pela
   navegação.
2. **Largura do conteúdo:** coluna centrada com largura máxima (~720px),
   como uma tela de celular larga; em janelas maiores o fundo `bg` preenche
   as margens. Os cartões mantêm o padding e os raios do Android.
3. **Janela:** tamanho inicial parecido com o Windows atual (a confirmar na
   prévia), redimensionável, com a bandeja do sistema (fechar esconde a
   janela; `--tray` arranca escondido). Título da janela: nome do app.
4. **Tipografia:** fonte de sistema do Windows (Segoe UI) nos mesmos pesos
   e tamanhos equivalentes (sp ≈ px nestas densidades; 22/17/15/14/13/12).
   Nada de fonte custom — o Android também usa a fonte do sistema.
5. **Interações:** clique em vez de toque (alvos de 48dp mantêm-se como
   altura de botão — bom para rato e para toque em portáteis); menu ⋮ com
   clique direito também; switches e caixas de verificação desenhados
   pelo egui (não nativos), tintados com `accent`.
6. **Shizuku não existe no Windows:** o cartão Ligação da Principal mostra
   o estado do servidor (a ouvir em `IP:porta`) em vez de Shizuku. Nada de
   inventar um equivalente.
7. **Tema:** escuro por omissão (igual ao Android 1.1.0 e ao Windows atual),
   com alternância claro/escuro nas Configurações. "Seguir o sistema"
   não há no egui sem custo — fica escuro/claro manual (ver §6).

## 5. O que NÃO muda (paridade)

- Todas as funcionalidades da 1.1.11: sync manual, sync ao fechar, sync
  diário 06:00 (+ pendente), sync inicial com escolha de origem, backups
  com restauro, base de recomps, Wi-Fi permitida, verificação de
  atualização (com Setup.exe), deteção de processo, descoberta UDP,
  token, multi-jogo, compatibilidade de save.
- Textos: as mesmas 209 chaves PT/EN/ES do `i18n.rs` (ES incluído na 2.0).
- O botão "Apoie o projeto" continua no fim das telas e no Windows também
  no fim da janela principal (1.1.10).

## 6. Implementação — framework decidido: egui/eframe

- **Decisão do Harley (2026-12-09): a framework MAIS LEVE em uso
  (RAM/arranque), não o menor exe — `egui`/`eframe` 0.32.** Base:
  arranque 200–300 ms, RAM nativa baixa (~80–110 MiB no conjunto
  nativo); Tauri tem exe menor mas carrega WebView2/Chromium (~200 MiB
  RAM); Slint tem binário maior (~13 MiB). Esqueleto em
  `rust/recomp-sync/src/ui_app.rs` (só no Windows; o binário compila
  no Ubuntu sem ela).
- **Ressalva honesta — onde o egui fica aquém do Android:** não há
  widgets nativos. Cartões, pílulas e botões são desenhados com
  `Frame`/`Button`: a aba ativa usa o accent a ~25% (o doc pede 20%),
  os botões têm `fill` + cantos de 12dp mas sem a elevação/sombra do
  Android, e não há "seguir o tema do sistema" (só escuro/claro
  manual). Contorno: os tokens de cor, tipografia e espaçamento são
  os exatos do Android e a estrutura das telas é a mesma — a
  fidelidade fica no layout + cores, não nos controlos nativos.
  Se na prévia ele achar o ar "de ferramenta" demasiado forte, a
  alternativa é o Tauri (fidelidade total em HTML/CSS, ao custo da
  RAM do WebView2) — trocar depois é decisão dele, não desta rodada.
- **Tray:** `tray-icon` 0.21 partilha o winit 0.30 com o eframe 0.32 e
  expõe eventos por canal (`TrayIconEvent::receiver()`), por isso dá
  para integrar a sondar o canal a cada frame — **implementado**
  (`src/ui_tray.rs`): menu Abrir / Sincronizar agora / Sair, fechar
  (X) esconde a janela, `--tray` arranca escondido, 2ª instância
  mostra a janela.
- A UI lê o estado do `Service` (`game_state`, `log_lines`, `ui_version`)
  e chama `sync_now` / `choose_initial_sync` / `run_daily_sync` — nada da
  lógica de sync vive na UI.
- **Diálogos não modais (diferença do egui):** o egui não tem janelas
  modais — os diálogos são janelas centradas com X. O fluxo é o mesmo
  do Python; a única diferença visível é que o resto da janela continua
  clicável atrás do diálogo.
- **Próximo passo:** validar no Actions (push aguarda aprovação do
  Harley) e depois começar o núcleo Android via NDK
  (`rust/android-ndk-core.md`).
