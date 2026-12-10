# Núcleo Android em Rust via NDK — desenho

> **Estado (10/12/2026): INTEGRADO, por testar no aparelho.** O
> `RustCore.kt` existe, o `SyncEngine.sync()`/`syncForced()` já
> decidem no Rust, e o Gradle compila o `.so` com `cargo-ndk`
> (arm64-v8a). O limite da falha do plano está resolvido
> (`IOException`, ver §8). Falta: o teste no S25+ com Shizuku
> (ver §5.4) — **e antes dele o merge da `main` 1.1.11 na
> `rust-rewrite`, porque o Android na branch está na 1.1.2 (ver
> §9)**.

## 1. Princípio

O Kotlin continua dono de tudo o que é Android — Shizuku (ler/escrever
os saves), `SyncClient` (HTTP ao PC), workers, `WifiGate`,
`InitialSync`, base de dados e UI. O Rust decide O QUÊ copiar. A
fronteira é JSON por JNI: o Kotlin manda os dois manifestos e recebe
um plano; depois executa as transferências como já faz hoje.

Isto evita duplicar a regra de sync (que já vive no `sync_core.rs` do
Windows e no `SyncEngine.kt`) e mantém o código que precisa de
permissões Android e de Shizuku onde ele já está.

| Peça | Fica em | Porquê |
|---|---|---|
| `SyncEngine.sync()` — decisão (o quê copiar) | Rust (`plan_sync_lazy`) | Uma só implementação da regra, partilhada com o Windows |
| `SyncEngine.sync()` — execução (ler/enviar/receber/escrever) | Kotlin | Precisa do Shizuku e do `SyncClient` |
| `SyncEngine.syncForced()` — decisão | Rust (`plan_initial_sync_json`) | Push-all / pull-all, trivial no Rust |
| `SyncEngine.syncForced()` — execução | Kotlin | Idem |
| `SyncEngine.restoreBackup()` | Kotlin | `ShizukuShell.backupFolder`/`copyFolder` — só Shizuku |
| `SyncClient` (HTTP + UDP discover) | Kotlin (fase 2b: Rust) | Hoje é `HttpURLConnection`; passar para `ureq`/UDP em Rust é a fase seguinte, ver §6 |
| `ShizukuShell` | Kotlin | Só existe via Shizuku |
| `GameMonitorService`, workers, `WifiGate`, `InitialSync`, `RecompDatabase`, UI | Kotlin | Sem mudança |
| Glob `include` | Rust (`fnmatch_case`, via `matches_include`) | O Kotlin já tem o seu; o Rust passa a ser a referência quando o `SyncEngine` migrar |
| SHA-256 | Rust (`sha256Hex`) | Uma só implementação (`sha2`) |

## 2. A ponte JNI

Crate `rust/recomp-sync-android/` (`cdylib`, lib `recompsavesync` →
`librecompsavesync.so`, `System.loadLibrary("recompsavesync")`).
Classe Kotlin (a criar): `com.recompsavesync.sync.RustCore` — ver o
exemplo no cabeçalho de `src/lib.rs`. `jni` 0.21 (API verificada na
fonte do crate). Erros devolvem `null` — o Kotlin trata `null` como
falha e regista-a no Registro, sem rebentar o app.

### `planSync(localJson, remoteJson, includeJson): String?`

- `localJson`: manifesto local do `ShizukuShell.listFiles`
  (`Triple<rel, size, mtime>`), sem hash:
  `[{"rel": "a.sav", "size": 10, "mtime": 1700000000, "sha256": null}]`.
  O `mtime` é o `%Y` do `stat` — segundos inteiros (Long). O Rust lê-o
  como `f64`, por isso aceita inteiro ou fração.
- `remoteJson`: manifesto do PC (`SyncClient.manifest`), com `sha256`
  sempre presente.
- `includeJson`: padrões do perfil, ex.: `["*"]` ou `["*.sav"]`.
- Devolve: `{"actions": [{"rel", "direction": "push"|"pull",
  "reason"}], "need_hash": ["rel"...], "skipped_equal": n}`.
  `"push"` = o celular envia para o PC; `"pull"` = o celular recebe
  do PC (com backup local primeiro, como o Kotlin já faz).

Fluxo em duas fases (a otimização 1.0.1 do Kotlin — mesmo tamanho E
mesmo mtime = igual sem ler o arquivo — é preservada):

1. O Kotlin chama com o manifesto local sem hashes.
2. Se `need_hash` vier com arquivos, o Kotlin calcula-lhes o hash
   (lê via Shizuku, `sha256Hex` ou o `MessageDigest` que já tem) e
   volta a chamar com os hashes preenchidos — aí o plano final já
   não traz `need_hash`.

Regras do plano (as do `SyncEngine.sync` + `plan_sync` do Windows):
mesmo tamanho+mtime → igual; hashes iguais → igual; sem hash local e
com hash remoto → `need_hash`; no resto vence o mais recente por
mtime (mtime igual com conteúdo diferente → aplica-se o remoto, o
backup protege o local); só existe de um lado → copia-se para o outro.

### `planInitialSync(localJson, remoteJson, source, includeJson): String?`

Plano do sync inicial forçado (`syncForced` do Kotlin), sem olhar ao
mtime. `source "android"` → push de todos os arquivos locais;
`"pc"` → pull de todos os arquivos do PC. Mesmo formato JSON (sem
`need_hash`).

### `sha256Hex(data: ByteArray): String?` · `globMatch(pattern, text): Boolean` · `version(): String?`

Hash de bytes (o Kotlin lê o arquivo via Shizuku e passa os bytes);
glob estilo `fnmatch` (o mesmo do `matches_include` do Windows);
versão do núcleo (2.0.2).

## 3. Como o `SyncEngine` Kotlin usa (implementado nesta rodada)

Esboço do novo `sync()` — a execução mantém-se, só a decisão muda:

```kotlin
fun sync(): String {
    val local = ShizukuShell.listFiles(game.androidSavePath)
        .filter { RustCore.globMatch(...) } // ou o matches() atual
    val remote = client.manifest(game.gameId)
    var plan = RustCore.planSync(toJson(local), toJson(remote), toJson(game.include))
        ?: return "Falha ao calcular o plano (Rust) — ver Registro."
    // Segunda fase: hashes em falta.
    if (plan.needHash.isNotEmpty()) {
        val hashed = local.map { (rel, size, mtime) ->
            val sha = if (rel in plan.needHash) sha256Of(rel) else null
            // ...
        }
        plan = RustCore.planSync(toJson(hashed), toJson(remote), toJson(game.include))
            ?: return "Falha ao calcular o plano (Rust) — ver Registro."
    }
    var sent = 0; var received = 0; val changed = mutableListOf<String>()
    var backedUp = false
    for (action in plan.actions) {
        if (action.direction == "push") {
            val data = ShizukuShell.readFileBase64("${game.androidSavePath}/${action.rel}")
                ?: continue
            client.upload(game.gameId, action.rel, data)
            sent++; changed += "enviado ${action.rel} (este celular mais recente)"
        } else {
            if (!backedUp) { /* backupFolder como hoje */; backedUp = true }
            val bytes = client.download(game.gameId, action.rel)
            ShizukuShell.writeFileBase64("${game.androidSavePath}/${action.rel}", bytes)
            received++; changed += "recebido ${action.rel} (PC mais recente)"
        }
    }
    // lastChanged / lastDirection / resumo: as mesmas regras de hoje.
}
```

Pontos de chamada (os 3 sítios que constroem `SyncEngine` hoje):
`GameMonitorService` (~linha 601), `DailySyncWorker` (~121),
`DiscoveryWorker` (~96) — todos chamam `engine.sync()` e não mudam;
só o interior do `SyncEngine` muda. `syncForced` passa a chamar
`planInitialSync` em vez de listar tudo à mão.

## 4. O que está feito nesta rodada

- `rust/recomp-sync-android/` — crate novo: `Cargo.toml` (cdylib
  `recompsavesync`, deps `recomp-sync` por caminho, `jni` 0.21,
  `serde`/`serde_json`, `sha2`), `src/lib.rs` (5 funções JNI),
  `src/plan.rs` (lógica pura + 4 testes), `README.md`.
- `rust/Cargo.toml` — workspace com os dois crates (o workflow
  `rust.yml` corre `cargo fmt/clippy/test` com `working-directory:
  rust`; sem workspace o `cargo` nem encontrava o manifesto).
- `sync_core.rs` (crate Windows) — `plan_sync_lazy` +
  `MaybeHashedEntry` + `LazyPlan` + 2 testes novos, e `Serialize`/
  `Deserialize` no `SyncAction` (para o JSON do plano). O `plan_sync`
  do Windows não muda.

## 5. O que falta (por ordem)

1. ~~`RustCore.kt` em
   `android/app/src/main/java/com/recompsavesync/sync/` (declarações
   `external` do cabeçalho de `lib.rs` + `System.loadLibrary`) e
   `try/catch` à volta dos `null`s.~~ **Feito (10/12/2026)** —
   `external` públicas como no exemplo do `lib.rs`, mais a flag
   `available` (ver §8).
2. ~~Reescrever `SyncEngine.sync()` / `syncForced()` por cima do plano
   (§3), mantendo `lastDirection`/`lastChanged`, os logs e as mensagens
   de resumo em português exatamente como hoje.~~ **Feito
   (10/12/2026)** — ver §8 para os ajustes ao desenho.
3. ~~Integração no Gradle: `cargo-ndk` (`arm64-v8a` primeiro — é o S25+
   do Harley; depois `armeabi-v7a`/`x86_64`), `.so` em
   `app/src/main/jniLibs/<abi>/`, NDK no CI (o workflow Android
   `build.yml` precisa do passo `cargo-ndk`; o `rust.yml` só valida o
   Rust no host).~~ **Feito em parte (10/12/2026)** — tarefa
   `buildRustArm64` no `app/build.gradle.kts` (Exec `cargo ndk`,
   ligada ao `preBuild`, com entradas/saídas declaradas). Falta o
   passo `cargo-ndk` + NDK no `build.yml` do CI (workflow fora do
   âmbito desta rodada) e os outros ABIs depois.
4. Teste no aparelho: sync normal, sync inicial nas duas origens,
   `need_hash` (editar um save no PC e no celular), jogo sem
   alterações (plano vazio, sem leituras via Shizuku — confirmar que
   a otimização 1.0.1 se mantém), restauro de backup (continua Kotlin).
5. Depois disto, apagar o `SyncEngine` antigo só quando o novo estiver
   validado no aparelho — não antes.

## 6. Fase 2b (depois do plano validado)

- `SyncClient` em Rust: `ureq` para o HTTP (`/api/ping`,
  `/api/manifest`, `/api/download`, `/api/upload`, `/api/initial`) e
  `std::net::UdpSocket` para a descoberta (porta 8766, broadcast
  `RECOMP-SAVE-SYNC-DISCOVER`). Tudo `std`, sem TLS (LAN) — deve
  compilar para Android sem dependências novas. Aí o Kotlin passa a
  mandar ao Rust só o `host`/`port`/`token` e os bytes, e o Rust
  devolve manifestos/bytes. A descoberta UDP no Android precisa da
  permissão de rede normal (já existe).
- `WifiGate`/`DailySyncWorker`/`DiscoveryWorker`: continuam Kotlin
  (WorkManager, estado da Wi-Fi e do sistema são Android puros).

## 7. Notas e limites honestos

- **mtime em segundos:** o Kotlin lê o mtime com `stat %Y` (segundos
  inteiros) e o manifesto do servidor traz `mtime` em segundos com
  fração, que o Kotlin trunca com `getLong`. O plano Rust compara os
  valores truncados, exatamente como o Kotlin faz hoje — sem mudança
  de comportamento. Se um dia o Kotlin passar a ler milissegundos, o
  Rust já aceita frações (`f64`).
- **Sem tolerância de 2 s no mtime** (decisão do Harley, 2026-12-09) —
  tal como no Windows.
- **Nada de rede no Rust nesta fase:** o `ureq` do crate Windows não
  é usado aqui; o HTTP continua no Kotlin até à fase 2b.
- **O `.so` não é compilado pelo `rust.yml` atual** (só `cargo test`
  no host) — a compilação para Android (`cargo-ndk`) entra com a
  integração no Gradle (§5.3).
- **Kotlin intocado nesta rodada** — de propósito: a ponte existe, a
  migração do `SyncEngine` é a próxima rodada, com o aparelho para testar.
  *(Atualização 10/12/2026: a migração foi feita — ver §8. A UI não mudou.)*

## 8. Ajustes ao desenho (integração, 10/12/2026)

O que mudou em relação ao desenho acima, e porquê:

- **`RustCore.available` + `try/catch (Throwable)`:** as `external`
  ficam públicas como no exemplo do `lib.rs`, mas o
  `System.loadLibrary` pode falhar (o `.so` não estar no APK) e
  chamar um método nativo sem a biblioteca lança
  `UnsatisfiedLinkError` (um `Error`, não `Exception`). Por isso o
  `RustCore` regista `available = false` nesse caso e o `SyncEngine`
  nem tenta chamar — devolve "Núcleo Rust indisponível
  (librecompsavesync.so não carregou) — ver Registro." em vez de
  rebentar o app. Os `null`s da ponte continuam a ser tratados como
  falha ("Falha ao calcular o plano (Rust) — ver Registro.").
- **Hash da segunda fase com o `MessageDigest` do Kotlin:** o
  `sha256Of` usa o `sha256()` privado que o `SyncEngine` já tinha,
  em vez do `sha256Hex` do Rust — evita copiar o arquivo inteiro
  por JNI só para o hash. O `sha256Hex` continua exposto no
  `RustCore` para uso futuro. O desenho (§2) permitia os dois.
- **`syncForced`: o lado que não é a origem vai como `"[]"`:** o
  plano inicial só usa o lado da origem, e isto evita chamadas que
  o código antigo nunca fazia — pedir o manifesto ao PC no ramo
  `"android"` (que nunca falava com o PC antes dos uploads) e
  listar os arquivos no ramo `"pc"`.
- **Mensagens "só existe aqui / só existe no PC":** reconstruídas a
  partir da pertença aos manifestos local/remoto, não do `reason`
  do plano — as mensagens visíveis ficam exatamente as da 1.1.11
  sem depender do texto do `reason` do Rust.
- **`matches`/`globMatch` do Kotlin removidos:** o filtro de
  `include` passou para o Rust (`matches_include`, que testa o rel
  e o nome do arquivo como o Kotlin fazia). Diferença conhecida: o
  Rust ainda aceita classes `[...]` nos padrões, o Kotlin tratava
  `[` como literal. Os padrões reais são `*` e `*.sav`.
- **Gradle:** tarefa Exec `buildRustArm64` ligada ao `preBuild`,
  com entradas (fontes Rust dos dois crates) e saída
  (`jniLibs/arm64-v8a`) declaradas, para só recompilar quando o
  Rust muda. O `.so` não é commitado — é gerado a cada build. O
  `build.yml` do CI ainda precisa do passo `cargo-ndk` + NDK
  (fora do âmbito desta rodada; o workflow não foi tocado).

## 9. Paridade com a 1.1.11 — ACHADO (10/12/2026, por resolver antes do teste no aparelho)

A `rust-rewrite` nasceu da `main` no commit `841898de`, que é o
estado da **1.1.2** — e nunca recebeu o merge das 1.1.3–1.1.11. O
Android na `rust-rewrite` está por isso na 1.1.2, não na 1.1.11,
apesar de a regra do projeto ser paridade com a 1.1.11. Evidência
(lida no repo, branch `rust-rewrite` vs `main`):

- `android/app/build.gradle.kts`: `versionCode = 13` /
  `versionName = "1.1.2"` na `rust-rewrite` contra `22` / `"1.1.11"`
  na `main` (corrigido para `23` / `"2.0.0"` nesta rodada — ver §8).
- `MainActivity.kt` (rust-rewrite): zero ocorrências de Ko-fi /
  "Apoie o projeto" (botão da 1.1.10) e zero de barra inferior /
  `BottomNavigation` (barra fixa da 1.1.11); sem o limite de 300
  linhas do Registro (1.1.10).
- Sem o modo "só sincronizar manualmente" (1.1.9) nos workers.

Isto não impede o CI de gerar o APK, mas o APK 2.0 que o Harley
testar no S25+ vai estar sem as correções Android da 1.1.3–1.1.11
— incluindo as que ele próprio pediu (modo manual, barra fixa).
**Antes do teste no aparelho, fazer merge da `main` (1.1.11) na
`rust-rewrite`** e resolver os conflitos (o `SyncEngine.kt` e o
`build.gradle.kts` mudaram dos dois lados; o `RustCore.kt` é novo
e não conflita). Não foi feito nesta rodada: é uma decisão de
merge, fora do âmbito do trabalho de código, e precisa de revisão
antes de empurrar.
- **Limite conhecido — falha do Rust vs. chamadores: RESOLVIDO
  (10/12/2026).** O `SyncEngine.sync()`/`syncForced()` agora lança
  `IOException` quando o plano falha (biblioteca por carregar ou
  plano `null`) — `planFailed(): Nothing` regista no Registro e
  lança. Os 5 pontos de chamada foram verificados por leitura e já
  apanham `Exception` e marcam erro: `GameMonitorService`
  (`sync()` + `syncForced()`), `DailySyncWorker`, `DiscoveryWorker`
  e `MainActivity` (sync manual + sync inicial). Com isto o sync
  inicial falhado também já não é marcado como concluído (o
  `markDone` vem depois do `syncForced`). Uma correção de leitura
  junto: o log da segunda fase dizia "decide-se pelo mtime" quando
  o hash não se lia — o Rust na verdade deixa o arquivo sem ação
  nesse sync; o log agora diz "fica para o próximo sync".
- **Versão do APK (10/12/2026):** o `build.gradle.kts` da
  `rust-rewrite` estava em `versionCode = 13` / `versionName =
  "1.1.2"` — com o `versionCode` 22 da 1.1.11 instalada, o APK 2.0
  nem instalava por cima (`INSTALL_FAILED_VERSION_DOWNGRADE`) e
  saía rotulado 1.1.2. Passou a `versionCode = 23` / `versionName
  = "2.0.0"` (o passo "Renomear APK" do `build.yml` lê o
  `versionName`, por isso o artefato passa a ser
  `Recomp-Save-Sync-2.0.0.apk`).
