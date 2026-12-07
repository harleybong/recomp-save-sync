# Recomp Save Sync 2.0 — reescrita em Rust

Objetivo: reescrever o app Windows (Python) em Rust — mesmo comportamento e
mesmo protocolo HTTP/UDP — e depois o núcleo de sync do Android em Rust via NDK
(UI e Shizuku continuam Kotlin). Branch `rust-rewrite`; nunca tocar `main` nem a
linha 1.1.x. Versão alvo: 2.0.

## Ordem do trabalho

1. Windows primeiro (2–3 semanas): binário `recomp-sync` com o mesmo protocolo.
2. Núcleo Android em Rust via NDK (3–4 semanas), UI Kotlin por cima.
3. Testes e correções (1–2 semanas).

## Protocolo (não mudar — compatibilidade com o app atual)

- HTTP na LAN, porta 8765; descoberta UDP na porta 8766.
- Token gerado no PC (config.json), copiado para o celular.
- Regras de sync: nunca sincronizar com o app aberto; só quando o jogo fecha,
  quando arquivos mudam (com debounce, jogo fechado) ou na descoberta na LAN
  (jogo fechado). Backup com timestamp antes de sobrescrever, SHA-256, o mais
  novo por mtime vence após o sync inicial.
- Perfis por jogo em `recomps.json` (só Wind Waker verificado; BOTW em 1.1.0).

## Mapa Python → Rust (ponto de partida)

- `windows/recomp_sync/sync_core.py` → núcleo: scan, hash, comparação, transferência.
- `windows/recomp_sync/server.py` → servidor HTTP; `watcher.py` → vigia de pastas.
- `windows/recomp_sync/profiles.py` + `recomps.json` → perfis de jogos.
- `windows/recomp_sync/updater.py` → checagem de atualização (releases/latest).
- `windows/recomp_sync/i18n.py`, `wifi.py`, `paths.py` → apoio (idioma, Wi-Fi, AppData).

## Regras

- Só edição de código; nada de compilar localmente (GitHub Actions valida).
- Cada push precisa de aprovação do Harley.
- Passo 1 (07/12/2026): scaffold do workspace + este plano.
