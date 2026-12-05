# Recomp Save Sync — sincronização de saves de jogos recompilados (PC ↔ Android)

Sincroniza as pastas de save de **jogos recompilados que têm versão de PC
e de Android, com save compatível entre as duas** — entre o PC (Windows)
e o celular (Android), **só na rede local** (mesmo Wi-Fi), sem nuvem.

O **primeiro jogo** é The Legend of Zelda: The Wind Waker HD Recomp
(PC: `<pasta-do-jogo>/data/save/user/`; Android:
`/storage/emulated/0/Android/data/org.wwhdrecomp.app/files/save/user/`),
mas o app é **multi-jogo desde o início**: cada jogo é um perfil
configurável (nome, pastas de save no PC e no Android, processo no
Windows, pacote Android, arquivos a sincronizar, ativado/desativado).
A lógica de sync é a mesma para todos — só muda o perfil.

> **Nenhum arquivo do jogo está incluído aqui** — sem dumps, sem `.wud`/`.wua`,
> sem chaves. Você usa a sua própria cópia do jogo, como o projeto Recomp exige.

## Versão 1.0 (2026-12-05)

- **Sync diário às 06:00** nos dois lados (interruptor "Sync diário às 06:00", padrão ligado; se o PC estiver desligado às 06:00, o sync perdido roda na próxima vez que ligar; nunca acorda você com erro — se o PC não responder, só registra e pula).
- **Base de recomps** com 22 jogos com versão Android (de [quiverlauncher.com](https://quiverlauncher.com/) e [recomphaven.com](https://recomphaven.com/)): `android/app/src/main/assets/recomps.json` e `windows/recomp_sync/recomps.json` (a mesma lista nos dois lados). No celular, os jogos instalados são detectados sozinhos e adicionados; "Ver jogos de recomp" lista todos com "Instalado"/"Não instalado".
- **Indicador de compatibilidade do save** em cada cartão: "Save compatível PC ↔ Android" (só o Wind Waker, verificado no primeiro sync real), "Compatibilidade parcial" ou "Compatibilidade não verificada" (os outros 21 — o app avisa e não sincroniza sem você confirmar o formato do save).
- **Atualizar sem perder nada:** o instalador do Windows preserva `config.json`, `store/`, `save-backups/` e os marcadores do sync inicial (e faz backup `config.json.bak.<data>` antes de instalar); botão "Exportar backup" gera um zip das configurações em Downloads.
- **Publicar no GitHub:** veja [`GITHUB.md`](GITHUB.md) (tutorial passo a passo) e [`DESCRICAO-GITHUB.md`](DESCRICAO-GITHUB.md) (descrição completa do projeto, pronta para virar o README do GitHub). Licença MIT (`LICENSE`).

## Versão 1.0.1 — mudança de nome (2026-12-05)

O projeto deixou de se chamar `wwhd-sync` / `com.wwhdsync` (nome focado
no Wind Waker) e passou a **Recomp Save Sync** em todo o lado:

- Pasta do projeto: `wwhd-sync/` → `recomp-save-sync/`
- Pacote Windows (Python): `wwhd_sync` → `recomp_sync`
- Pacote Android: `com.wwhdsync` → `com.recompsavesync` (APK 1.0.1, versionCode 9)

O jogo Wind Waker HD Recomp continua sendo um dos 22 jogos da base de
recomps — só o **nome do app** ficou genérico. Nenhuma função mudou.

> **Migração — leia antes de instalar a 1.0.1:**
>
> - **No celular, é um app NOVO:** como o pacote Android mudou, o
>   Android trata a 1.0.1 como outro app — **desinstale o `com.wwhdsync`
>   antigo e instale o APK novo**. As configurações do app antigo **não
>   passam sozinhas**: volte a preencher o IP do PC e o token em
>   "Ligação", confirme a pasta do save do jogo em "Editar jogo" e, se
>   preciso, refaça a escolha da origem do primeiro sync. O Shizuku
>   continua o mesmo (o fork thedjchi) e **não precisa reinstalar nem
>   emparelhar de novo** — só conceda a permissão ao app novo quando ele
>   pedir ("Pedir permissão ao Shizuku").
> - **No PC, nada se perde:** a atualização é por cima da instalação
>   antiga, como sempre — `config.json` (token, jogos, pastas),
>   `store/`, `save-backups/` e os marcadores do sync inicial são
>   preservados pelo instalador (e há backup `config.json.bak.<data>`
>   antes de instalar).
>
> **Windows 1.0.1 — correção do crash "Permission denied" (2026-12-05):**
> a 1.0.0 guardava `config.json`, `store/` e `save-backups/` em
> `C:\Program Files\Recomp Save Sync`, que um utilizador normal não
> pode escrever — o app fechava ao arrancar ("Failed to execute
> script 'app'"). A 1.0.1 passa os dados para
> `%APPDATA%\Recomp Save Sync` (ver `windows/recomp_sync/paths.py`)
> e, na primeira execução, **migra sozinha** os dados antigos da
> pasta de instalação para o AppData (os originais ficam lá,
> intactos) — sem perder token, jogos, saves, backups nem marcadores
> do sync inicial, e sem reconfigurar nada. Se a gravação falhar por
> algum motivo, o app já não rebenta: regista o erro no Registro e
> mostra a mensagem em vez de fechar. **Ainda por compilar:** o
> Setup.exe 1.0.1 só é gerado na próxima semana, no PC do Harley
> (`windows/build-installer.bat`).

## Versão 1.0.2 (2026-12-05)

- **Sync automático do Wind Waker corrigido:** o executável real do jogo no PC é `wwhd.exe`, que não estava na lista de processos do perfil — por isso o app nunca detectava o jogo a abrir/fechar e o sync automático não disparava. A 1.0.2 inclui o `wwhd.exe` no perfil (Windows e Android).
- **Wi-Fi permitida:** dá para escolher em que rede(s) Wi-Fi o sync pode acontecer, nos dois lados. Fora da rede permitida, nada de descoberta, sync automático ou sync diário em segundo plano; o sync manual mostra um aviso e não roda. Sem nada marcado, continua como antes (qualquer rede). No Android, ler o nome da rede exige a permissão de localização, pedida na hora de escolher a rede.
- **Sync diário perdido:** se as 06:00 passarem com PC ou celular desconectados, o sync fica pendente e dispara sozinho assim que os dois se reencontrarem na rede, com a regra normal (save mais recente vence, backup antes de sobrescrever).
- **Campo do executável mais visível:** no "Adicionar/Editar jogo" do Windows, o campo dos nomes de processo explica que o nome tem de ser igual ao do Gerenciador de Tarefas (ex.: `wwhd.exe`); se nenhum nome for detectado, o app avisa no Registro e no cartão do jogo.
- **Desempenho e bateria:** no celular, a verificação de jogo aberto e a descoberta do PC usam intervalos crescentes quando nada acontece, o hash só é recalculado nos arquivos que mudaram (tamanho/data), e o sync diário não roda com bateria baixa. No PC, a descoberta e o reconciler também espaçam os ciclos quando nada muda, e os logs repetidos foram reduzidos.
- **AppData:** corrigido um caso em que `store_root`/`backup_root` relativos (ex.: `store`, `save-backups`) escapavam da migração e continuavam a resolver-se na pasta de instalação — agora qualquer caminho relativo vai para o AppData. O app também regista no Registro, a cada arranque, a pasta de dados que está a usar, para confirmar onde estão `config.json`, `store/` e `save-backups/`.

### Capturas de tela (Windows)

![Windows — tema claro](screenshots/windows-claro.png)
![Windows — tema escuro](screenshots/windows-escuro.png)
![Windows — diálogo do sync inicial](screenshots/windows-dialogo-inicial.png)

> Capturas do Android: tirar no S25+ e colocar em `screenshots/` (`android-principal.png`, `android-registro.png`).

## Como funciona (os 3 gatilhos — correção do Harley, 2026-12-05)

**Regra de ouro: NUNCA sincronizar / sobrescrever enquanto o jogo estiver
aberto/rodando em qualquer dos lados. E NUNCA sincronizar ao abrir o app
ou ao abrir o jogo.** Se o jogo estiver aberto, o sync espera ele fechar.
Antes de abrir o jogo, você já tem o save certo, porque a última
sincronização aconteceu no fecho anterior ou quando os aparelhos se
encontraram na rede — não na abertura.

| # | Gatilho | O que acontece |
|---|---|---|
| 1 | **Jogo FECHOU** (principal) | O jogo já escreveu o save. O lado onde ele fechou envia o save para o servidor/cofre. No PC, o watcher detecta o fim do processo; no Android, o serviço detecta via Acesso de uso e espera 5 s. |
| 2 | **Arquivo novo/alterado na pasta do save** | O watcher da pasta detecta a mudança, espera o arquivo parar de mudar (debounce: 5 s no PC, ~60 s no Android) e só então sincroniza — nunca copia um save no meio da escrita. Só com o jogo fechado. |
| 3 | **Aparelhos se reconheceram na rede** | Quando o celular descobre o PC na mesma Wi-Fi (broadcast UDP), os dois comparam os saves e sincronizam o mais novo — desde que o jogo não esteja aberto/rodando naquele momento. No PC, o reconciler também verifica a cada 30 s. É assim que o save que veio do celular chega à pasta do jogo **antes** de você abrir o jogo. |

Além disso: botão manual **Sincronizar agora** nos dois lados — recusado se o
jogo estiver aberto. Em todo sync: **backup com timestamp antes de
sobrescrever**, comparação por **SHA-256** (hash igual = nada a fazer) e
**o mais recente por mtime vence**.

## Sync inicial — escolher a origem do primeiro sync (2026-12-05)

Na primeira vez de cada jogo, o app **pergunta de qual aparelho vem o save**
— não decide sozinho pelo mtime. O cartão mostra “Escolha a origem” e o
botão **“Escolher origem do primeiro sync”** abre o seletor:

- **Começar pelo PC (Windows)** — o save do PC vai para o celular.
- **Começar pelo celular (Android)** — o save do celular vai para o PC.

O save do outro lado **fica guardado num backup com timestamp antes de ser
substituído — nada é apagado sem backup**. Enquanto você não escolher, os
gatilhos automáticos **não sincronizam esse jogo** (nem ao fechar o jogo,
nem na descoberta na rede), e o botão “Sincronizar agora” abre o seletor
em vez de sincronizar às cegas. A escolha fica guardada (na config e num
marcador no store, `store/.initial/<jogo>.json`, que é a fonte de verdade
entre os dois aparelhos) — **escolher num lado dispensa escolher no outro**,
e depois do primeiro sync feito os syncs voltam à regra normal (mtime
vence). Para refazer: menu do jogo → **“Refazer sync inicial”**. Jogos que
já sincronizaram alguma vez nunca pedem o sync inicial.

**Primeiro sync do Wind Waker:** escolha o aparelho onde está o seu save
atual — se você jogou no PC, “Começar pelo PC”; se o save bom está no
celular, “Começar pelo celular”.

### Primeiro sync travado em "Aguardando"? (0.1.5, 2026-12-05)

Depois de escolher a origem, o botão **muda de nome** — ele não volta a
dizer "Escolher origem":

- Origem **celular**: no celular o botão passa a **“ENVIAR SAVE DO
  CELULAR”** — toque nele para enviar o save. O envio também arranca
  sozinho ao abrir o app no celular (com o jogo fechado e o Shizuku
  ativo). No PC o botão fica desativado a dizer **“Aguardando o celular
  enviar o save…”** — a ação é no celular, não no PC.
- Origem **PC**: no PC o botão passa a **“Sincronizar agora (origem:
  PC)”** — toque nele para enviar o save do PC. No celular o botão
  fica **“Sincronizar agora”** e só verifica se o PC já fez o primeiro
  sync.
- Se tocar no botão e **não acontecer nada** (nem diálogo, nem erro):
  abra o **Registro** no celular — o toque fica registado lá
  ("Botão tocado…") com o motivo de qualquer recusa (jogo aberto,
  Shizuku, PC sem resposta). No PC, o Registro mostra o mesmo.

### Sync inicial não sai do "a enviar o save" (0.1.6, 2026-12-05)

O Registro repetia "a enviar o save deste celular" sem concluir nem
dar erro. Duas causas, ambas corrigidas na 0.1.6:

- **Caminho errado do save no celular:** o perfil antigo usava
  `…/files/data/save/user` (copiado do PC), mas no port Android o
  save está em **`…/files/save/user`** (sem o `data/`). A 0.1.6
  corrige o caminho sozinha ao atualizar — nada para redigitar.
  Para conferir: **Editar jogo → “Testar pasta (Shizuku)”** — deve
  dizer “Pasta OK: 41 arquivo(s)” (cking, cking_pic_*, …). Se disser
  “Pasta não existe”, o caminho está errado.
- **Espaços no caminho:** colar o caminho com espaços depois das
  barras (`…/Android/ data/ org…`) quebra a pasta. A 0.1.6 remove
  esses espaços sozinha ao guardar.
- **Se ainda parar:** a 0.1.6 regista cada passo no Registro (ping ao
  PC com o código HTTP — 401 = token diferente nos dois lados;
  listar os saves; enviar cada arquivo) e, se o sync demorar mais
  de 60 s, interrompe com “tempo esgotado” e a última etapa — nunca
  mais fica pendurado em silêncio. Envie o Registro se pedir ajuda.

## Rodando em segundo plano (Windows — bandeja, não serviço)

O app do Windows vive na **bandeja do sistema** (ícone perto do relógio):
fechar a janela (X) ou minimizar **não sai do app** — esconde a janela e
o servidor, o watcher e o reconciler continuam a correr. Clicar no ícone
(ou no atalho do Menu Iniciar) volta a abrir a janela; o menu da bandeja
tem **Abrir**, **Sincronizar agora** e **Sair**. Só “Sair” termina o app
(também há um botão “Sair” no cabeçalho da janela). Ligar a opção
**“Iniciar com o Windows”** no cabeçalho faz o app arrancar escondido na
bandeja ao iniciar sessão. Se lançar o app com ele já a correr, não abre
uma segunda cópia — traz a janela existente para a frente.

> Não é um serviço do Windows — e de propósito: um serviço corre numa
> sessão isolada (sessão 0) e **não pode mostrar janela nem ser aberto
> com um clique**. A bandeja é o padrão correto para um app com janela
> que vive em segundo plano.

## Interface (limpa, igual nos dois lados)

Mesma identidade visual no Windows e no Android: minimalista, muito
espaço em branco, um cartão simples por jogo com só o essencial à vista
(nome, estado numa pílula colorida, último sync, botão Sincronizar
agora). Sem logs técnicos na tela principal — o registro vive numa tela
secundária (“Registro”).

> Correções 2026-12-05: o botão **Salvar** do diálogo Adicionar/Editar
> jogo está agora sempre visível (rodapé fixo + campos com scroll), o
> **Alt-Tab** volta ao app mesmo com o diálogo aberto, e salvar um jogo
> aplica a pasta nova logo, sem reiniciar o app. Detalhes em
> `windows/README.md`.

**Paleta (sóbria, coerente):**

| Papel | Claro | Escuro |
|---|---|---|
| Fundo | `#F6F6F4` | `#101012` |
| Superfície (cartão) | `#FFFFFF` | `#1C1C1F` |
| Texto | `#1A1A1C` | `#F4F4F5` |
| Secundário | `#71717A` | `#A1A1AA` |
| Acento (botões) | `#2563EB` | `#60A5FA` |

**Estados (cor discreta):** ● verde = Sincronizado · ● âmbar = A
sincronizar / Pendente / Jogo aberto · ● cinza = Nunca sincronizado /
Sync desativado · ● vermelho = só erro. O tema claro/escuro segue o
sistema no Android e tem botão ◐ na janela do Windows.

**Windows** (janela 560×680, tema claro/escuro com botão):

```
┌─ Recomp Save Sync ─────────────────────────┐
│ Saves de jogos recompilados · PC ↔ Android │
│ [Registro]  [◐ Tema escuro]                │
│ ● Servidor ativo — 192.168.1.5:8765        │
│ Celular encontrado (192.168.1.20) · agora  │
│ ┌─ cartão ───────────────────────────────┐ │
│ │ ● Sincronizado        [Sincronizar agora]│ │
│ │ The Legend of Zelda: The Wind Waker     │ │
│ │ HD Recomp                               │ │
│ │ Último sync: hoje, 14:20 · Mais recente:│ │
│ │ PC                                      │ │
│ │ Backups · Editar · Desativar sync ·     │ │
│ │ Remover                                 │ │
│ └─────────────────────────────────────────┘ │
│ [+ Adicionar jogo]                         │
└────────────────────────────────────────────┘
```

![UI Windows — tema claro](screenshots/windows-claro.png)
![UI Windows — tema escuro](screenshots/windows-escuro.png)

**Android** (mesma estrutura, Material limpo):

```
┌─ Recomp Save Sync ─────────────────────────┐
│ Saves de jogos recompilados · PC ↔ Android │
│ ┌─ ligação ──────────────────────────────┐ │
│ │ ● PC: 192.168.1.5                      │ │
│ │ ● Shizuku: ativo e com permissão       │ │
│ └────────────────────────────────────────┘ │
│ Jogos                                      │
│ ┌─ cartão ───────────────────────────────┐ │
│ │ ● Sincronizado                    ⋮      │ │
│ │ The Legend of Zelda: The Wind Waker     │ │
│ │ HD Recomp                               │ │
│ │ Último sync: hoje, 14:20 · Mais recente:│ │
│ │ PC                                      │ │
│ │ [Sincronizar agora]                     │ │
│ └────────────────────────────────────────┘ │
│ [+ Adicionar jogo]                         │
│ Ligação · Registro                         │
└────────────────────────────────────────────┘
```

Telas secundárias nos dois lados: **Ligação** (IP/token do PC, procurar
PC, Shizuku, acesso de uso), **Adicionar/Editar jogo** (secções Jogo /
Android / PC, com “Testar pasta (Shizuku)” no Android), **Backups**
(lista com data, arquivos e tamanho + Restaurar) e **Registro**
(últimas ações). Estados vazios explicados (ex.: “Nenhum celular
encontrado ainda — abra o app no celular, na mesma Wi-Fi.”).

Qualquer outro jogo recompilado com save compatível PC/Android entra como
um novo perfil — não precisa de código novo, só dos caminhos certos:

1. **No PC:** “Adicionar jogo” → preencha nome, pasta do jogo, save no PC
   (ex.: `data/save`), processos no Windows (ex.: `OutroJogo.exe`) e
   arquivos (`*` = pasta inteira, ou `*.sav`).
2. **No celular:** “Adicionar” → mesmo nome/ID, pasta do save no Android
   (ex.: `/storage/emulated/0/Android/data/com.exemplo.jogo/files/save`),
   pacote Android (ex.: `com.exemplo.jogo`) e save no PC. Use o botão
   **“Testar pasta (Shizuku)”** para confirmar que a pasta existe e tem
   arquivos antes de salvar.
3. Ative o jogo na lista dos dois lados. O sync passa a valer para ele
   com os mesmos 3 gatilhos, backup e regras.

> Exemplo concreto: outro port recompilado (por exemplo, um port de
> Zelda/Mario com versão Android própria) — descubra onde ele guarda o
> save no PC (geralmente uma pasta `data/save/...` dentro da pasta do
> jogo) e no Android (geralmente
> `Android/data/<pacote-do-jogo>/files/...`) e crie o perfil com esses
> dois caminhos. Se o save não for byte a byte compatível entre PC e
> Android, o sync não vai funcionar para esse jogo — o backup protege
> o save, mas o jogo pode não carregar o arquivo do outro lado.

## Arquitetura

```
PC (Windows)                          Celular (Android, S25+)
┌──────────────────────────┐          ┌──────────────────────────┐
│ app Windows (Python)     │          │ app Android (Kotlin)     │
│  • servidor HTTP :8765   │◄────────►│  • cliente HTTP            │
│    store/ = cofre central│  LAN     │  • Shizuku p/ ler/escrever│
│    + .versions/ (histórico│  token   │    Android/data/...        │
│  • watcher: jogo fechou  │          │  • serviço: jogo fechou,   │
│  • reconciler: pasta do  │          │    arquivo mudou,          │
│    save + descoberta     │          │    PC descoberto na rede   │
│  • descoberta UDP :8766  │          └──────────────────────────┘
└──────────────────────────┘
```

O servidor Windows é o cofre central: o celular envia/recebe saves dele, e o
PC copia entre o cofre e a pasta do jogo. O celular nunca precisa ser servidor.

Por que Shizuku no Android? No Android 13+ a pasta `Android/data/` é
bloqueada para apps normais e para o seletor de arquivos — foi o que o
Harley viu na captura de tela. O app usa a API do Shizuku para rodar
comandos shell com privilégio de ADB e ler/escrever essa pasta, **sem root**.
Usamos o **fork thedjchi** (v13.7.0) em vez do oficial: ele inicia sozinho no boot e tem watchdog que o reinicia se parar.
Ver `EVALUACAO-EXISTENTES.md` (nenhum app pronto resolve este caso).

## Pastas

| Caminho | Conteúdo |
|---|---|
| `windows/` | App Windows em Python (só biblioteca padrão; `psutil` opcional) — com `build-installer.bat` + `installer/Recomp-Save-Sync.iss` para gerar o instalador no PC |
| `android/` | App Android em Kotlin + Gradle (Shizuku 13.1.5) |
| `EVALUACAO-EXISTENTES.md` | Por que nenhum app existente (Syncthing, OmniSave, SaveState, Ludusavi, balatro-save-sync) resolve o caso completo |

## Setup — passo a passo

### 1. No PC (Windows 10/11)
1. **Recomendado — instalador:** copie a pasta `windows/` para o PC,
   clique duas vezes em `build-installer.bat` (ele gera o `.exe` e o
   instalador) e rode o `Recomp-Save-Sync-Setup-1.0.1.exe` gerado em
   `installer-output/`. Abre pelo Menu Iniciar. Detalhes em
   `windows/README.md` (“Instalador (recomendado)”).
   Alternativa: rode `python app.py` direto (precisa do Python 3.12+).
2. Na lista de jogos, o Wind Waker já vem pré-configurado — escolha a
   pasta do jogo (onde está o `Wind Waker HD.exe`). Para outros jogos,
   use “Adicionar jogo”.
3. Anote o IP e o token que aparecem na janela.
4. Deixe o app rodando (ele fica vigiando os jogos e servindo o celular).

> O instalador é construído no seu PC (5 a 10 min na primeira vez):
> um `.exe` Windows não pode ser compilado na VM Linux onde este
> projeto foi feito, por isso não vem um Setup.exe pronto no pacote.

### 2. No celular (Galaxy S25+)
1. Instale o **Shizuku — fork thedjchi** (GitHub thedjchi/Shizuku, v13.7.0 — recomendado, não o oficial da Play Store) e o nosso APK. Se já tiver o Shizuku oficial instalado, desinstale-o primeiro: usam o mesmo nome de pacote, mas assinatura diferente, então não dá para atualizar um com o outro.
2. No Shizuku (thedjchi): ative a depuração sem fio (Opções do desenvolvedor >
   Depuração sem fio > parear, só uma vez) e inicie o Shizuku. Depois, em Configurações do Shizuku, ligue **Start on boot** e **Watchdog** — assim ele volta sozinho após reiniciar e se reinicia se parar, sem você precisar abrir o app. Desative a otimização de bateria para o Shizuku se ele pedir.
3. Abra o **Recomp Save Sync**: toque em “Ligação” → “Pedir permissão
   ao Shizuku” e conceda.
4. Na mesma tela, toque em “Permitir acesso de uso” e ative o app (é
   assim que o app sabe quando o jogo fechou).
5. Toque em “Procurar PC na rede” (ou digite o IP do PC) e cole o mesmo
   token. Salve.
6. Pronto — não precisa abrir o app para jogar. **Feche o jogo ao trocar de
   aparelho** e espere a notificação de sync antes de abrir no outro lado.

Detalhes e como compilar o APK em `android/README.md`.

## Regras de uso (importante)

- **Nunca jogue nos dois aparelhos ao mesmo tempo.** Feche o jogo num lado,
  espere a sincronização, e só então abra no outro.
- **Não abra o jogo imediatamente após fechar no outro lado** — dê alguns
  segundos para o sync terminar (o PC reconcilia a cada 30 s; o celular
  sincroniza ao fechar o jogo).
- Se os dois lados jogaram sem sincronizar (offline), vence o save com o
  mtime mais recente — o outro fica preservado em backup, nunca é apagado.
- Backups: no PC em `windows/save-backups/<jogo>/<data-hora>/`; no servidor,
  em `windows/store/<jogo>/.versions/`; no celular, em
  `Download/Recomp-Save-Sync-Backups/<jogo>/<data-hora>/`. Os 20 mais
  recentes são mantidos no PC. Restaurar faz backup do save atual antes
  de trocar, nos dois lados.

## Limitações conhecidas (MVP 0.1.0)

- Cada jogo precisa do seu perfil com os caminhos certos; o app não
  descobre sozinho onde outro jogo guarda o save.
- O relógio do PC e do celular precisam estar certos (o “mais recente”
  é decidido por mtime). Se um deles estiver muito adiantado/atrasado,
  o sync pode escolher o lado errado — o backup protege o save.
- A descoberta UDP por broadcast pode não funcionar em alguns roteadores
  (rede de convidados, AP isolado) — use o IP manual nesse caso.
- No Android, se o sistema matar o serviço em segundo plano, o sync
  automático ao fechar o jogo para até o app abrir de novo; o botão
  manual continua funcionando.
- Save states do jogo (`.wwstate`) não são sincronizados — só o save
  normal (`save/user/`).

## Estado dos testes (nesta VM, 2026-12-05)

- Windows: **48 testes passam, 3 saltam (só GUI sem ecrã)**
  (`python -m pytest tests/`): hash igual não faz nada, mais recente
  vence, backup antes de sobrescrever, abrir o jogo **não** sincroniza,
  fechar sincroniza, arquivo alterado dispara com debounce, reconciler
  adiado com jogo aberto, descoberta reconcilia com jogo fechado,
  perfis multi-jogo e filtro `include`, estado por jogo (direção
  PC/Celular), listar e restaurar backups, **sync inicial** (sem
  escolha não sincroniza; origem PC/celular forçada com backup do lado
  substituído; depois volta a mtime vence) e **instância única /
  arranque automático**.
- Android: **APK 0.1.4** (`com.recompsavesync`, versionCode 5) compilado
  nesta VM — ver `android/README.md`. **Testado no S25+ do Harley:
  a 0.1.3 abriu normalmente** (o crash ao abrir foi o
  `ShizukuProvider`/`Sui` — corrigido com o `SafeShizukuProvider`).
- UI Windows verificada com screenshots reais (Xvfb) em
  `screenshots/windows-claro.png` e `screenshots/windows-escuro.png`.
