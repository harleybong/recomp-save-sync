# Recomp Save Sync — Android (Kotlin)

App Android (minSdk 26, targetSdk 34) que sincroniza os saves de jogos
recompilados com o servidor Windows, usando **Shizuku** para ler/escrever
as pastas bloqueadas em `Android/data/<pacote-do-jogo>/...` — sem root.

**Multi-jogo:** o Wind Waker HD Recomp vem pré-configurado; outros jogos
são adicionados na tela principal (“Adicionar”), com nome, pasta do save
no Android, pacote, save no PC, processos no Windows e arquivos a
sincronizar. O botão “Testar pasta (Shizuku)” valida a pasta antes de
salvar. Cada jogo pode ter o sync ativado/desativado.

## Versão 1.0 (2026-12-05)

### Sync diário às 06:00

Um trabalho periódico do **WorkManager** (`sync/DailySyncWorker.kt`)
sincroniza todos os jogos ativados (com o sync inicial feito) todos os
dias às 06:00, hora local do aparelho (America/Sao_Paulo no telefone
do Harley). Salta **em silêncio** — só uma linha no Registro, sem
Toast nem notificação — se o PC não responder, se algum jogo estiver
aberto, ou se o Shizuku não estiver a correr/com permissão. Depois de
cada corrida, o Registro mostra `Último sync diário: <data/hora>` e a
tela principal mostra a mesma hora por baixo do interruptor.

O interruptor **“Sync diário às 06:00”** na tela principal liga/desliga
o trabalho (SharedPreferences `daily_sync_enabled`, **ligado por
omissão**); desligar cancela o trabalho, ligar agenda-o de novo. O
agendamento é garantido a cada abertura do app.

**Porquê WorkManager e não AlarmManager:** o sync diário é deferível
(não precisa de ser às 06:00 em ponto) e tem de sobreviver ao Doze, à
poupança de bateria e a reinícios sem código extra — o WorkManager já
faz isso (agenda com conhecimento do Doze, persiste entre reinícios).
Um alarme exato precisava da permissão `SCHEDULE_EXACT_ALARM`
(revogável pelo utilizador no Android 14+) e de um recetor
`BOOT_COMPLETED` para reagendar. Contrapartida honesta: a hora é uma
janela — em Doze profundo o Android pode adiar a execução para a
janela de manutenção seguinte.

### Base de dados de jogos recompilados + deteção automática

`app/src/main/assets/recomps.json` (lido por `sync/RecompDatabase.kt`)
lista 22 jogos recompilados recolhidos em 2026-12-05 no Quiver
(quiverlauncher.com) e no RecompHaven (recomphaven.com). **Só o Wind
Waker HD Recomp está verificado** (pacote `org.wwhdrecomp.app` e
caminho `…/files/save/user` confirmados pelo Harley no S25+); todos
os outros têm pacote/caminho a `null` e `verified: false` — os valores
só entram depois de confirmados no aparelho, nunca inventados.

Ao abrir o app (e a cada `onResume`), o app compara os pacotes
instalados com a base de dados:

- **Caminho do save conhecido** → o jogo é adicionado ativado e pede
  o sync inicial como qualquer jogo novo (Registo: “Jogo detectado e
  adicionado: \<nome\>”).
- **Caminho por confirmar** → o jogo é adicionado **desativado** com
  a nota “caminho do save a confirmar” e **não sincroniza**.

O botão **“Ver jogos de recomp”** mostra TODAS as entradas da base
de dados com “Instalado” / “Não instalado”, “a confirmar” onde não
está verificado, e a etiqueta de compatibilidade do save.

### Indicador de compatibilidade do save PC ↔ Android

Cada entrada da base de dados tem `save_compatibility`:
`compatible` | `partial` | `unknown` (+ `compatibility_note`).
**Só o Wind Waker é `compatible`** — verificado no primeiro sync
telefone→PC (2026-12-05): os mesmos arquivos de save (`cking`,
`cking_pic_*`) em `files/save/user` no Android e `data/save/user`
no PC. Todos os outros são `unknown`: nem o Quiver nem o RecompHaven
dizem nada sobre compatibilidade do formato do save entre PC e
Android, por isso não se afirma compatibilidade nenhuma.

Cada cartão de jogo (e a lista “Jogos de recomp”) mostra a etiqueta:

- `compatible` → **“Save compatível PC ↔ Android”** (verde);
- `partial` → **“Compatibilidade parcial: \<nota\>”** (âmbar);
- `unknown` → **“Compatibilidade não verificada”** (âmbar).

Um jogo `unknown` que o utilizador tente **ativar** (menu ⋮ →
Ativar sync) ou **sincronizar** manualmente mostra primeiro um aviso
(“o save pode não ser compatível — confirme o formato antes”) com
**Cancelar** / **“Entendo, ativar/sincronizar mesmo assim”**. Jogos
detetados sem caminho conhecido ficam desativados com a nota visível
no cartão, para se perceber porque não sincronizam.

## Gatilhos de sync (correção do Harley, 2026-12-05)

**NUNCA sincronizar com o jogo aberto, e NUNCA ao abrir este app.**

1. **Jogo fechou** (principal — `GameMonitorService`): via Acesso de uso,
   detecta quando o `org.wwhdrecomp.app` sai do primeiro plano, espera
   5 s e sincroniza. **Quando o jogo abre, não faz nada** — o save certo
   já está na pasta por causa da última sincronização.
2. **Arquivo novo/alterado no save**: o serviço verifica a pasta via
   Shizuku a cada 30 s; se algo mudou e o jogo não está em primeiro
   plano, espera o arquivo ficar estável por 2 verificações (~60 s,
   debounce) e sincroniza.
3. **PC descoberto na rede**: o serviço faz descoberta UDP a cada 5 min;
   se o PC aparecer e o jogo não estiver em primeiro plano, sincroniza.

Botão manual **“Sincronizar agora”** — recusado se o jogo estiver aberto.
Backup local antes de sobrescrever em
`Download/Recomp-Save-Sync-Backups/<jogo>/<data-hora>/` (restaurar faz
backup do save atual antes de trocar). Hash SHA-256, mais recente por
mtime vence.

## Sync inicial — escolher a origem do primeiro sync (0.1.5, 2026-12-05)

Na primeira vez de cada jogo, o app pergunta de qual aparelho vem o
save — não decide sozinho pelo mtime. O cartão mostra “Escolha a
origem” e o botão **“Escolher origem”** abre o seletor:

- **Começar pelo celular** — o save deste celular vai para o PC.
- **Começar pelo PC** — o primeiro sync é feito no PC; este lado
  fica à espera (o cartão diz “Aguardando o PC fazer o primeiro sync”).

Depois de escolher, o botão **muda de nome**: origem **celular** →
**“ENVIAR SAVE DO CELULAR”** (e o envio também arranca sozinho ao
abrir o app, com o jogo fechado e o Shizuku ativo — sem precisar de
tocar em nada); origem **PC** → **“Sincronizar agora”** (verifica se
o PC já fez o primeiro sync). O botão nunca fica desativado em
silêncio: se o jogo estiver aberto, o cartão diz “Jogo aberto” e o
toque explica o motivo com um aviso. Cada toque fica registado no
**Registro** ("Botão tocado…") com o estado e o motivo de qualquer
recusa — se tocar e não acontecer nada, o Registro mostra porquê.

O save do outro lado fica guardado num **backup com timestamp antes
de ser substituído — nada é apagado sem backup**. Enquanto não houver
escolha, o serviço em segundo plano **não sincroniza esse jogo**, e o
botão “Sincronizar agora” abre o seletor em vez de sincronizar às
cegas. A escolha fica guardada nas SharedPreferences e num marcador
no store do PC (`GET`/`POST /api/initial`), que é a fonte de verdade
entre os dois aparelhos — **escolher num lado dispensa escolher no
outro**. Depois do primeiro sync feito, os syncs voltam à regra
normal (mtime vence). Para refazer: menu ⋮ do jogo → **“Refazer sync
inicial”**. Jogos que já sincronizaram alguma vez nunca pedem o sync
inicial.

### Primeiro sync travado em "Aguardando"?

Se o PC diz "Aguardando o celular", toque em **ENVIAR SAVE DO
CELULAR** no celular (ou só abra o app no celular — o envio é
automático). Se o celular diz "Aguardando o PC", toque em
**Sincronizar agora (origem: PC)** no PC.

### Sync inicial não sai do "a enviar o save" (0.1.6)

O caminho do save no celular estava errado (`…/files/data/save/user`
em vez de **`…/files/save/user`**) e o caminho colado com espaços
(`…/Android/ data/…`) também quebrava a pasta — a 0.1.6 corrige os
dois sozinha ao atualizar. Confira em **Editar jogo → “Testar pasta
(Shizuku)”**: deve dizer “Pasta OK: 41 arquivo(s)”; “Pasta não
existe” significa caminho errado. O Registro agora mostra cada passo
(ping com código HTTP, listar saves, enviar cada arquivo) e o sync
expira aos 60 s com a última etapa, em vez de ficar pendurado.

## Interface (limpa, igual ao Windows)

Mesma identidade visual do lado Windows: fundo claro `#F6F6F4`
(escuro `#101012`, segue o tema do sistema), cartões brancos
`#FFFFFF` (escuro `#1C1C1F`), texto `#1A1A1C`, acento `#2563EB`
(escuro `#60A5FA`), estados discretos — ● verde Sincronizado, ● âmbar
A sincronizar / Pendente / Jogo aberto, ● cinza Nunca sincronizado,
● vermelho só erro. Um cartão por jogo (nome, estado, último sync,
qual lado está mais recente, botão “Sincronizar agora”, menu ⋮ com
Backups / Editar / **Refazer sync inicial** / Ativar-Desativar sync / Remover). Sem logs técnicos
na tela principal — o registro fica na tela “Registro”.

Telas: **Principal** (cartão de ligação PC + Shizuku + lista de jogos),
**Ligação** (procurar PC na rede, IP manual, token, permissões Shizuku
e acesso de uso), **Adicionar/Editar jogo** (secções Jogo / Android /
PC, botão “Testar pasta (Shizuku)”), **Backups** (lista + Restaurar) e
**Registro** (últimas ações).

## Setup no celular

1. Instale o **Shizuku — fork thedjchi** (GitHub thedjchi/Shizuku, v13.7.0 — recomendado, não o oficial da Play Store; se já tiver o oficial, desinstale-o primeiro, pois usam o mesmo pacote com assinatura diferente), ative a
   depuração sem fio (Opções do desenvolvedor > Depuração sem fio) e
   inicie o Shizuku. Depois, em Configurações do Shizuku, ligue **Start on boot** e **Watchdog** para ele voltar sozinho após reiniciar.
2. Instale o APK do Recomp Save Sync (abaixo).
3. Abra o app: “Ligação” → “Pedir permissão ao Shizuku” → conceda.
4. “Permitir acesso de uso” → ative o Recomp Save Sync (sem isso o app não sabe
   quando o jogo fechou).
5. “Procurar PC na rede” (ou digite o IP) e o mesmo token do PC.
6. Mantenha o app instalado — o serviço em primeiro plano vigia o jogo.
   **Não precisa abrir o app para jogar.**

## Compilar o APK

Pré-requisitos no PC: JDK 17, Android SDK (cmdline tools) com
`platforms;android-34` e `build-tools;34.0.0`, Gradle 8.7.

```bash
cd android
# aponte o SDK (crie local.properties):
echo "sdk.dir=/caminho/para/Android/Sdk" > local.properties
./gradlew :app:assembleDebug
# APK em: app/build/outputs/apk/debug/app-debug.apk
```

Para release assinado, gere um keystore e configure `signingConfigs`
em `app/build.gradle.kts` (o MVP usa debug — instale com
`adb install app-debug.apk` ou copiando o APK para o celular).

> **Estado do build (2026-12-05): o APK foi compilado nesta VM**
> (`app/build/outputs/apk/debug/app-debug.apk`, 3,5 MB, `com.wwhdsync`
> 0.1.2) — mas **não foi testado num celular real**. O primeiro teste
> tem de ser no S25+ do Harley, com o Shizuku a correr e o jogo
> instalado: confirmar que o UserService liga, que a pasta
> `Android/data/org.wwhdrecomp.app/...` é lida/escrita via Shizuku e
> que o sync ao fechar o jogo funciona.
>
> **Correção 0.1.1 — crash ao abrir (2026-12-05):** a 0.1.0 fechava
> logo ao abrir no S25+ do Harley, antes de qualquer UI aparecer
> ("nem iniciou interface"). Hipótese principal (serviço em 2º plano
> iniciado de forma síncrona no `onCreate`) — corrigida, mas o app
> continuou a fechar na 0.1.1. Ver a correção 0.1.2 abaixo: a
> hipótese 0.1.1 estava errada ou incompleta.
>
> **Correção 0.1.2 — crash ao abrir, ainda (2026-12-05):** o app
> continuou a fechar logo ao abrir na 0.1.1, e o Harley confirmou
> via USB que nem a pasta `Android/data/com.wwhdsync/` existe —
> ou seja, o processo nunca chegou a criar o seu diretório de
> arquivos: o crash acontece ANTES do `Application.onCreate()`,
> antes de qualquer código nosso correr (por isso o `crash-log.txt`
> também não existia — o handler global só é instalado no
> `Application`). Suspeito principal, confirmado no bytecode da
> biblioteca Shizuku 13.1.5: o `ShizukuProvider` (ContentProvider)
> corre antes do `Application` e o seu `onCreate()` chama
> `Sui.init()`, que faz reflection em APIs escondidas
> (`android.os.ServiceManager.getService`) e um transact Binder
> com código mágico. Correções na 0.1.2:
> 1. `RecompApp.attachBaseContext()` desliga a inicialização
>    automática do Sui (`ShizukuProvider.disableAutomaticSuiInitialization()`)
>    e instala o handler global de crashes logo aí — `attachBaseContext()`
>    corre ANTES dos providers, por isso um crash no provider agora
>    também fica gravado. Desligar o Sui não tira nada ao sync: o
>    Sui só serve ao modo root; com o app Shizuku (fork thedjchi)
>    o binder chega pelo provider (`call "getBinder"`).
> 2. Cada crash também deixa uma cópia em
>    `Downloads/recomp-save-sync-crash-log.txt` (via MediaStore,
>    sem permissão extra) — o crash-log NÃO contém segredos (só
>    nomes de jogos, o IP local do PC e mensagens de erro; o token
>    de sync nunca é escrito em log).
> 3. AppCompat 1.7.0 → 1.8.0 (estável atual, ago/2026).
> 4. APKs de diagnóstico em `downloads/` (ver secção abaixo) para
>    isolar a causa se a 0.1.2 também fechar.
>
> **Descartado por verificação:** 16 KB page size — o APK não tem
> nenhuma biblioteca nativa (`.so`), por isso não pode ser esse o
> motivo. `targetSdk` 34 no Android 17 também não tem nenhuma
> mudança conhecida que mate um app ao abrir (pesquisado em
> 2026-12-05: listas de mudanças do Android 17, Shizuku no
> Android 17, AppCompat 1.7.0/1.8.0, One UI 9).
>
> **Notas só para esta VM** (não precisa no PC do Harley): o
> `sdkmanager` não funciona aqui (o proxy autenticado faz o Java dele
> falhar em `doTunneling`), por isso os pacotes do SDK foram baixados
> por `curl` direto de `dl.google.com` para `android/build-tools/sdk/`;
> o Gradle precisou de `-Djava.net.preferIPv4Stack=true` (o daemon
> falhava no handshake IPv6), de um proxy local em 127.0.0.1:18080
> (o egress proxy rejeita CONNECTs sem autenticação preemptiva do
> HttpClient do Java) e de um cacerts com a CA de egress desta VM
> importada (o MITM desta VM quebra o TLS do `dl.google.com` no Java).
> No PC do Harley, com internet direta, o passo simples acima funciona.
> Os downloads da toolchain estão em `android/build-tools/` (~1 GB,
> ignorado pelo git) — podem ser apagados depois de compilar; o APK é
> o entregável.

## Se o app fechar ao abrir (ou der erro)

1. **Sem logcat:** abra o app e toque em **Registro** (na tela
   principal, embaixo). Se houve um fechamento com erro, o motivo
   aparece no topo da tela, com o erro completo. Toque em
   **Compartilhar registro** e mande o texto (WhatsApp/e-mail).
   O arquivo também fica em
   `Android/data/com.wwhdsync/files/crash-log.txt` (acessível pelo
   PC via USB) e o registro geral em
   `Android/data/com.wwhdsync/files/app-log.txt`.
2. **Pelo PC via USB (sem abrir o app, sem adb):** ligue o celular
   ao PC com o cabo USB, no celular toque na notificação USB e
   escolha **Transferência de arquivos**. No PC, abra o celular e
   procure:
   - `Downloads/recomp-save-sync-crash-log.txt` — cópia do último
     crash (a partir da 0.1.2; é o lugar mais fácil de achar);
   - `Android/data/com.wwhdsync/files/crash-log.txt` — o mesmo
     arquivo, e `app-log.txt` ao lado (registro geral).
   Se nem a pasta `Android/data/com.wwhdsync/` existir, o app
   morreu antes de qualquer código nosso correr (foi o que
   aconteceu até a 0.1.1) — nesse caso use os APKs de diagnóstico
   abaixo, que isolam a causa.
3. **Com logcat (PC + `adb`):** com o celular ligado ao PC e a
   depuração USB ativa:
   ```bat
   adb logcat -d | findstr com.wwhdsync
   ```
   No Linux/macOS troque `findstr` por `grep com.wwhdsync`. Para só
   o último crash: `adb logcat -d -b crash | findstr com.wwhdsync`.

## APKs de diagnóstico (bisseção 2026-12-05 — resultado)

Resultado no S25+ (SM-S936B, API 37): o **mínimo ABRIU** ("Teste OK",
API 37, targetSdk 34) e o **shizuku FECHOU**. A causa é o provider
do Shizuku / Sui — confirmada por bisseção. Mecanismo (bytecode da
biblioteca 13.1.5): `ShizukuProvider.onCreate()` chama `Sui.init()`,
que vai a `SystemServiceHelper.getSystemService("activity")` por
reflection em `android.os.ServiceManager.getService`; se esse método
escondido estiver bloqueado na API 37, o campo `getService` fica
`null` e o `invoke()` seguinte lança `NullPointerException` sem
try/catch — o processo morre antes do `Application`, sem crash-log
nem pasta. A 0.1.2 (só o `disableAutomaticSuiInitialization()` no
`attachBaseContext`) pode já resolver, mas não foi confirmada no
aparelho — a 0.1.3 resolve de forma definitiva com o
`SafeShizukuProvider` (abaixo).

Em `downloads/` (mesmo pacote `com.wwhdsync` — desinstale o app
completo antes de instalar um diagnóstico, e desinstale o
diagnóstico antes de voltar ao app completo). Teste **nesta ordem**
(só se a 0.1.3 também fechar — se ela abrir, não precisa disto):

1. **`diagnostico-minimo.apk`** (797 KB) — só uma tela com o texto
   "Teste OK" e a versão do Android. Sem AppCompat, sem provider,
   sem Shizuku, sem serviço, sem Application própria. (Já testado:
   ABRE no S25+.)
2. **`diagnostico-shizuku.apk`** (824 KB) — igual ao mínimo, mas
   COM a biblioteca Shizuku 13.1.5 e o `ShizukuProvider` original.
   (Já testado: FECHA no S25+.)
3. **`diagnostico-shizuku-v2.apk`** (825 KB) — igual ao 2, mas com
   o `disableAutomaticSuiInitialization()` no `attachBaseContext`
   (igual à 0.1.2). Se abrir, só o disable já chegava.
4. **`diagnostico-shizuku-seguro.apk`** (825 KB) — igual ao 2, mas
   com o `SafeShizukuProvider` (o fix da 0.1.3). Se abrir, o fix
   está provado.
5. **`diagnostico-sem-provider.apk`** (821 KB) — com a API do
   Shizuku, mas SEM nenhum provider no manifest. Só para isolar:
   a tela mostra o `pingBinder` (vai dar indisponível, porque sem
   provider o binder nunca chega — é esperado).

Os APKs gravam um arquivo de prova em
`Android/data/com.wwhdsync/files/diag-<flavor>-ok.txt` quando a
tela aparece. Fontes em `android/diag/` (módulo Gradle, flavors:
`minimo`, `shizuku`, `v2`, `safe`, `noprovider`).

## Correção 0.1.3 — SafeShizukuProvider (2026-12-05)

`app/src/main/java/com/wwhdsync/shizuku/SafeShizukuProvider.kt`:
subclasse do `ShizukuProvider` cuja `onCreate()` devolve `true` sem
chamar `super.onCreate()` — o `Sui.init()` nunca corre,
independentemente da ordem do `disableAutomaticSuiInitialization()`
(que continua no `RecompApp.attachBaseContext()` como segunda
camada). Herdados e intactos: `attachInfo()` (marca o processo do
provider) e `call("getBinder"/"sendBinder")`, por onde o binder do
Shizuku (fork thedjchi) chega e o `bindUserService()` funciona. O
Sui só serve ao modo root; o Harley usa o Shizuku via ADB sem fio,
por isso nada se perde. Gatilhos de sync inalterados.
3. **O app tem de abrir mesmo sem Shizuku:** se o Shizuku não
   estiver rodando ou sem permissão, a tela principal abre do mesmo
   jeito e mostra "Shizuku: não está rodando" — se fechar nesse
   estado, é bug: mande o registro (passo 1) e diga o que estava
   fazendo (só abrir, tocar em Ligação, conceder permissão...).

## Arquivos

| Arquivo | Papel |
|---|---|
| `app/src/main/AndroidManifest.xml` | Permissões (internet, foreground service, acesso de uso), provider do Shizuku, atividades |
| `app/src/main/java/com/wwhdsync/RecompApp.kt` | Application: handler global de crashes + registro persistente |
| `app/src/main/java/com/wwhdsync/sync/CrashLog.kt` | Registro em arquivo + último crash (sobrevive ao fechar o app) |
| `app/src/main/java/com/wwhdsync/ui/MainActivity.kt` | UI em português, status, Sync Now (com guarda de jogo aberto) |
| `app/src/main/java/com/wwhdsync/ui/ConnectionActivity.kt` | Tela Ligação (PC, token, Shizuku, acesso de uso) |
| `app/src/main/java/com/wwhdsync/ui/AddGameActivity.kt` | Adicionar/editar jogo, “Testar pasta (Shizuku)” |
| `app/src/main/java/com/wwhdsync/ui/BackupsActivity.kt` | Lista de backups + Restaurar |
| `app/src/main/java/com/wwhdsync/ui/LogActivity.kt` | Registro (tela secundária) |
| `app/src/main/java/com/wwhdsync/sync/GameMonitorService.kt` | Serviço: os 3 gatilhos |
| `app/src/main/java/com/wwhdsync/sync/SyncEngine.kt` | Motor de sync (espelho do `sync_core.py`) |
| `app/src/main/java/com/wwhdsync/sync/InitialSync.kt` | Estado do sync inicial + marcador do servidor (0.1.4) |
| `app/src/main/java/com/wwhdsync/sync/SyncClient.kt` | Cliente HTTP + descoberta UDP |
| `app/src/main/java/com/wwhdsync/sync/GameProfile.kt` | Perfil do jogo |
| `app/src/main/java/com/wwhdsync/sync/RecompDatabase.kt` | Base de dados de recomps (`assets/recomps.json`) + compatibilidade do save (1.0) |
| `app/src/main/assets/recomps.json` | Lista de 22 jogos recompilados (Quiver + RecompHaven, 2026-12-05); só o Wind Waker verificado |
| `app/src/main/java/com/wwhdsync/sync/DailySyncWorker.kt` | Sync diário das 06:00 (WorkManager) + agendador (1.0) |
| `app/src/main/java/com/wwhdsync/sync/GameSyncState.kt` | Estado por jogo (persistido) |
| `app/src/main/java/com/wwhdsync/sync/LogStore.kt` | Registro em memória + persistente em arquivo via CrashLog |
| `app/src/main/java/com/wwhdsync/shizuku/ShizukuShell.kt` | Comandos shell via UserService do Shizuku |
| `app/src/main/java/com/wwhdsync/shizuku/SafeShizukuProvider.kt` | Provider do Shizuku sem Sui.init() (fix 0.1.3 do crash ao abrir na API 37) |
| `app/src/main/java/com/wwhdsync/shell/ShellUserService.kt` | UserService do Shizuku (corre `sh -c`) |
| `app/src/main/aidl/com/wwhdsync/shell/IShellService.aidl` | Interface AIDL do UserService |
| `app/src/main/res/` | Layouts, cores (claro/escuro), strings em português |

## Notas de implementação

- **Shizuku via UserService (não `newProcess`):** a API 13.1.5 tornou
  `Shizuku.newProcess` privada (será removida na API 14) — o acesso ao
  shell é feito pelo caminho oficial: um `UserService` nosso
  (`ShellUserService`, interface AIDL `IShellService`) que corre
  `sh -c <comando>` com privilégio de ADB. A classe do UserService é
  o próprio Binder (estende `IShellService.Stub`, não `Service`),
  com o método `destroy()` no código de transação reservado
  `16777114`. O bind é feito cedo (`MainActivity.onCreate()` e
  `GameMonitorService.onCreate()`), de forma assíncrona.
- Leitura/escrita de arquivos binários via Shizuku usa `base64` (o save
  é pequeno; o `cking.sav` tem dezenas de KB). Escrita via arquivo
  temporário + rename, e `chmod 666` para o jogo conseguir ler/escrever
  depois (o fork do jogo já deixa as pastas group-writable para sync).
- A detecção de “jogo em primeiro plano” usa `UsageStatsManager` — por
  isso o acesso de uso é obrigatório para o gatilho 1.
- `Shizuku` 13.1.5 é o artefato cliente mais recente no Maven Central
  (o app Shizuku em si está na v13.6.0).
