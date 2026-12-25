# recomp-sync-android — núcleo de sync do Android em Rust via NDK

Biblioteca partilhada JNI (`librecompsavesync.so`) com a decisão de
sync do Android. A UI continua Kotlin e o Shizuku continua a
ler/escrever os saves; o Rust decide O QUÊ copiar, com as mesmas
regras do `plan_sync_lazy` do núcleo do PC, e o Kotlin executa as
transferências. Desenho completo em `rust/android-ndk-core.md`.

Este crate não depende do crate do PC: compila só o plano
(`src/core.rs`), o glob com padrão preparado e casamento sem
alocação (`src/glob.rs`) e a ponte JNI. Servidor, descoberta, capas
e atualizador do PC nem entram na árvore de dependências.

## O que expõe (JNI, classe `com.recompsavesync.sync.RustCore`)

| Função | O que faz |
|---|---|
| `planSync(localJson, remoteJson, includeJson): String?` | Plano de sync em JSON (`actions` push/pull, `need_hash`, `skipped_equal`) |
| `planInitialSync(localJson, remoteJson, source, includeJson): String?` | Plano do sync inicial forçado (`"android"` = envia tudo; `"pc"` = recebe tudo) |
| `sha256Hex(data: ByteArray): String?` | SHA-256 hexadecimal de bytes |
| `globMatch(pattern, text): Boolean` | Glob estilo `fnmatch`, igual ao `matches_include` do Windows |
| `version(): String?` | Versão do núcleo (a do pacote) |

Erros (JSON inválido, JNI) devolvem `null` — o Kotlin trata `null`
como falha e regista-a no Registro.

## Contratos JSON

Manifesto (entrada): `[{"rel": "a.sav", "size": 10, "mtime": 1700000000,
"sha256": "abc..." | null}]` — o `sha256` local é opcional (o hash via
Shizuku é caro; só se calcula quando o plano o pede em `need_hash`).

Plano (saída): `{"actions": [{"rel", "direction": "push"|"pull",
"reason"}], "need_hash": ["rel"...], "skipped_equal": n}`.
`"push"` = o celular envia para o PC; `"pull"` = o celular recebe do
PC (com backup local primeiro, como o Kotlin já faz).

## Compilar

No host (testes da lógica pura, sem Android):

```sh
cargo test -p recomp-sync-android
```

Para Android (ainda sem integração no Gradle — ver o doc):

```sh
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release
```

ABIs: `arm64-v8a` é a do S25+ do Harley (o alvo principal);
`armeabi-v7a` e `x86_64` para o resto. `minSdk` do app: 26.

## Dependências

Só `jni` 0.21, `serde`/`serde_json` e `sha2`. Nada de Android aqui:
o crate compila no host para o CI (`cargo test` no workspace) e só
vira `.so` com o `cargo-ndk`. Conferir a árvore com
`cargo tree -p recomp-sync-android`. Bench de hash, parse e glob
para medir `opt-level`: `python3 scripts/bench_opt_level.py`.
