"""Internacionalização (i18n) — Windows, versão 1.1.

Módulo simples, sem dependências: dicionários PT + EN e deteção do
idioma do sistema. A UI usa-o nas strings principais; o Registro
técnico continua em português.

Regras (decididas com o Harley):
- Português continua a ser o padrão.
- Sem escolha manual, o app segue o idioma do sistema: se o sistema
  estiver em português ou inglês, usa-o; noutro idioma, cai para
  português.
- A escolha manual vive em config.json ("language"): "auto" (seguir o
  sistema), "pt" ou "en". Valores desconhecidos caem para português.
- `t()` nunca rebenta por falta de chave: cai para o português e, em
  último caso, devolve a própria chave.
"""
from __future__ import annotations

import locale
import os

DEFAULT_LANGUAGE = "pt"
AUTO = "auto"

SUPPORTED_LANGUAGES = {
    "pt": "Português",
    "en": "English",
}


def _primary_from_locale_name(name: str | None) -> str | None:
    """'pt_BR' -> 'pt'; 'en-US' -> 'en'; None ou sem suporte -> None."""
    if not name:
        return None
    code = name.replace("-", "_").split("_")[0].lower()
    return code if code in SUPPORTED_LANGUAGES else None


def detect_system_language() -> str:
    """Idioma do sistema (só 'pt' ou 'en'; resto -> português).

    1. `locale.getlocale()` e as variáveis de ambiente (LANGUAGE, LC_ALL,
       LC_MESSAGES, LANG) — funciona no Windows e no Linux.
    2. Em último caso, português (o padrão).

    Nota: houve um ramo que lia o LANGID da UI do Windows
    (GetUserDefaultUILanguage) quando o locale não dizia nada, mas ele
    fazia o idioma efetivo depender da UI do Windows em vez da regra
    documentada ("noutro idioma, cai para português") e quebrava os
    testes num Windows em inglês — por isso foi removido. Na prática o
    locale do Windows quase nunca é silencioso, por isso nada muda
    para o utilizador normal.
    """
    try:
        code = _primary_from_locale_name(locale.getlocale()[0])
        if code:
            return code
    except Exception:  # noqa: BLE001 — locale pode falhar; há fallback
        pass
    for var in ("LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"):
        code = _primary_from_locale_name(os.environ.get(var))
        if code:
            return code
    return DEFAULT_LANGUAGE


def resolve_language(value) -> str:
    """Normaliza o valor de config.json ("language") para 'pt' | 'en'.

    "auto" (ou vazio / em falta) = seguir o sistema; código conhecido
    = ele próprio; qualquer outra coisa = português.
    """
    if value is None:
        return detect_system_language()
    code = str(value).strip().lower()
    if code in ("", AUTO):
        return detect_system_language()
    return code if code in SUPPORTED_LANGUAGES else DEFAULT_LANGUAGE


def available_languages() -> list[tuple[str, str]]:
    """[(código, nome)] na ordem de apresentação nas Configurações."""
    return [(code, SUPPORTED_LANGUAGES[code])
            for code in ("pt", "en")]


STRINGS: dict[str, dict[str, str]] = {
    # -- janela principal ---------------------------------------------
    "app.subtitle": {
        "pt": "Saves de jogos recompilados · PC ↔ Android · só na rede local",
        "en": "Recompiled game saves · PC ↔ Android · local network only",
    },
    "btn.log": {"pt": "Registro", "en": "Log"},
    "support.title": {"pt": "Apoie o projeto", "en": "Support the project"},
    "support.text": {
        "pt": "O Recomp Save Sync é gratuito e feito por uma pessoa só. Se ele te ajuda, considere pagar um café para o desenvolvedor.",
        "en": "Recomp Save Sync is free and made by one person. If it helps you, consider buying the developer a coffee.",
    },
    "support.button": {"pt": "Apoiar no Ko-fi", "en": "Support on Ko-fi"},
    "btn.recomps": {"pt": "Base de recomps", "en": "Recomp database"},
    "btn.export_backup": {"pt": "Exportar backup", "en": "Export backup"},
    "btn.settings": {"pt": "Configurações", "en": "Settings"},
    "btn.check_updates": {"pt": "Verificar atualizações",
                          "en": "Check for updates"},
    "btn.update_available": {"pt": "⬆ Atualização {version} disponível",
                             "en": "⬆ Update {version} available"},
    "btn.theme_dark": {"pt": "◐ Tema escuro", "en": "◐ Dark theme"},
    "btn.theme_light": {"pt": "◐ Tema claro", "en": "◐ Light theme"},
    "btn.quit": {"pt": "Sair", "en": "Quit"},
    "btn.add_game": {"pt": "+ Adicionar jogo", "en": "+ Add game"},
    "btn.add_first_game": {"pt": "Adicionar o primeiro jogo",
                           "en": "Add your first game"},
    # -- ligação -------------------------------------------------------
    "conn.server": {"pt": "●  Servidor ativo — {ip}:{port}",
                    "en": "●  Server running — {ip}:{port}"},
    "conn.no_phone": {
        "pt": "Nenhum celular encontrado ainda — abra o app no celular, "
              "na mesma Wi-Fi.",
        "en": "No phone found yet — open the app on your phone, "
              "on the same Wi-Fi.",
    },
    "conn.phone_now": {"pt": "Celular encontrado ({ip}) · agora mesmo",
                       "en": "Phone found ({ip}) · just now"},
    "conn.phone_ago": {"pt": "Celular encontrado ({ip}) · há {mins} min",
                       "en": "Phone found ({ip}) · {mins} min ago"},
    "conn.daily_last": {"pt": "Último sync diário: {when}",
                        "en": "Last daily sync: {when}"},
    "conn.daily_on_never": {
        "pt": "Sync diário às 06:00 ligado — ainda não correu hoje",
        "en": "Daily sync at 06:00 is on — it hasn't run today yet",
    },
    "conn.daily_off": {"pt": "Sync diário às 06:00 desligado",
                       "en": "Daily sync at 06:00 is off"},
    "conn.daily_pending": {
        "pt": "  ·  ⏳ pendente — dispara quando o celular for "
              "descoberto na rede",
        "en": "  ·  ⏳ pending — runs when the phone is found "
              "on the network",
    },
    "wifi.any": {"pt": "Wi-Fi: {ssid} · sync em qualquer rede",
                 "en": "Wi-Fi: {ssid} · sync on any network"},
    "wifi.unknown_any": {"pt": "Wi-Fi: desconhecida · sync em qualquer rede",
                         "en": "Wi-Fi: unknown · sync on any network"},
    "wifi.ok": {"pt": "Wi-Fi: {ssid} · rede permitida ✓",
                "en": "Wi-Fi: {ssid} · allowed network ✓"},
    "wifi.blocked": {
        "pt": "Wi-Fi: {ssid} · fora da Wi-Fi permitida — sync em pausa",
        "en": "Wi-Fi: {ssid} · outside the allowed Wi-Fi — sync paused",
    },
    "wifi.unknown_allowed": {
        "pt": "Wi-Fi: desconhecida (cabo?) · sync liberado",
        "en": "Wi-Fi: unknown (wired?) · sync allowed",
    },
    "btn.wifi_only_here": {"pt": "Só nesta Wi-Fi", "en": "Only on this Wi-Fi"},
    "btn.wifi_any": {"pt": "Qualquer rede", "en": "Any network"},
    "btn.wifi_edit": {"pt": "Editar Wi-Fi…", "en": "Edit Wi-Fi…"},
    # -- estado dos cartões --------------------------------------------
    "status.synced": {"pt": "Sincronizado", "en": "Synced"},
    "status.syncing": {"pt": "A sincronizar…", "en": "Syncing…"},
    "status.open": {"pt": "Jogo aberto", "en": "Game open"},
    "status.pending": {"pt": "Pendente", "en": "Pending"},
    "status.never": {"pt": "Nunca sincronizado", "en": "Never synced"},
    "status.awaiting_initial": {"pt": "Escolha a origem",
                                "en": "Choose the source"},
    "status.error": {"pt": "Erro ao sincronizar", "en": "Sync error"},
    "status.disabled": {"pt": "Sync desativado", "en": "Sync disabled"},
    "status.wifi_blocked": {"pt": "Fora da Wi-Fi",
                            "en": "Outside allowed Wi-Fi"},
    # -- cartões --------------------------------------------------------
    "card.sync_now": {"pt": "Sincronizar agora", "en": "Sync now"},
    "card.syncing": {"pt": "A sincronizar…", "en": "Syncing…"},
    "card.choose_initial": {"pt": "Escolher origem do primeiro sync",
                            "en": "Choose first-sync source"},
    "card.sync_initial_pc": {"pt": "Sincronizar agora (origem: PC)",
                             "en": "Sync now (source: PC)"},
    "card.waiting_phone": {"pt": "Aguardando o celular enviar o save…",
                           "en": "Waiting for the phone to send the save…"},
    "card.no_games_title": {"pt": "Nenhum jogo ainda", "en": "No games yet"},
    "card.no_games_body": {
        "pt": "Adicione o primeiro jogo recompilado — por exemplo, o "
              "Wind Waker HD Recomp — e escolha a pasta dele no PC.",
        "en": "Add your first recompiled game — for example, Wind Waker "
              "HD Recomp — and pick its folder on the PC.",
    },
    "card.last_sync_never": {"pt": "Ainda não sincronizado",
                             "en": "Not synced yet"},
    "card.last_sync_today": {"pt": "Último sync: hoje, {hour}",
                             "en": "Last sync: today, {hour}"},
    "card.last_sync_yesterday": {"pt": "Último sync: ontem, {hour}",
                                 "en": "Last sync: yesterday, {hour}"},
    "card.last_sync_date": {"pt": "Último sync: {date}, {hour}",
                            "en": "Last sync: {date}, {hour}"},
    "dir.pc": {"pt": "Mais recente: PC", "en": "Newest: PC"},
    "dir.phone": {"pt": "Mais recente: celular", "en": "Newest: phone"},
    "dir.both": {"pt": "Novidades nos dois lados",
                 "en": "Changes on both sides"},
    "dir.same": {"pt": "Saves iguais", "en": "Saves are identical"},
    "compat.ok": {"pt": "✓ Save compatível PC ↔ Android",
                  "en": "✓ Save compatible PC ↔ Android"},
    "compat.partial": {"pt": "Compatibilidade parcial: {note}",
                       "en": "Partial compatibility: {note}"},
    "compat.partial_short": {"pt": "Compatibilidade parcial",
                             "en": "Partial compatibility"},
    "compat.unknown": {"pt": "⚠ Compatibilidade não verificada",
                       "en": "⚠ Compatibility not verified"},
    "proc.warn": {
        "pt": "⚠ Processo do jogo ainda não detetado ({names}) — confira "
              "o nome exato no Gerenciador de Tarefas (ex.: wwhd.exe). "
              "Sem o nome certo, o sync ao fechar o jogo não dispara.",
        "en": "⚠ Game process not detected yet ({names}) — check the exact "
              "name in Task Manager (e.g.: wwhd.exe). With the wrong name, "
              "the sync on game close never fires.",
    },
    "card.no_folder": {
        "pt": "Falta escolher a pasta do jogo no PC — toque em Editar.",
        "en": "Pick the game's folder on the PC first — tap Edit.",
    },
    "card.initial_pending": {
        "pt": "Primeiro sync por fazer — escolha de qual aparelho vem o "
              "save (o outro fica em backup).",
        "en": "First sync pending — choose which device the save comes "
              "from (the other one is kept in a backup).",
    },
    "card.initial_pc": {
        "pt": "Origem: PC — toque em Sincronizar agora (origem: PC) aqui "
              "para enviar o save do PC.",
        "en": "Source: PC — tap Sync now (source: PC) here to send the "
              "PC save.",
    },
    "card.initial_android": {
        "pt": "Aguardando o save do celular — no celular, toque em "
              "ENVIAR SAVE DO CELULAR.",
        "en": "Waiting for the phone's save — on the phone, tap "
              "SEND PHONE SAVE.",
    },
    "card.action_backups": {"pt": "Backups", "en": "Backups"},
    "card.action_edit": {"pt": "Editar", "en": "Edit"},
    "card.action_reset_initial": {"pt": "Refazer sync inicial",
                                  "en": "Redo first sync"},
    "card.action_disable": {"pt": "Desativar sync", "en": "Disable sync"},
    "card.action_enable": {"pt": "Ativar sync", "en": "Enable sync"},
    "card.action_remove": {"pt": "Remover", "en": "Remove"},
    "card.wifi_paused": {
        "pt": "⏸ Fora da Wi-Fi permitida — o sync de rede está em pausa "
              "nesta rede.",
        "en": "⏸ Outside the allowed Wi-Fi — network sync is paused "
              "on this network.",
    },
    # -- mensagens curtas (flash) ---------------------------------------
    "msg.wifi_blocked_sync": {
        "pt": "Fora da Wi-Fi permitida — o sync está em pausa nesta rede.",
        "en": "Outside the allowed Wi-Fi — sync is paused on this network.",
    },
    "msg.game_open_sync": {
        "pt": "O jogo está aberto — feche o jogo para sincronizar.",
        "en": "The game is open — close the game to sync.",
    },
    "msg.no_folder_sync": {
        "pt": "Escolha a pasta do jogo (Editar) antes de sincronizar.",
        "en": "Pick the game's folder (Edit) before syncing.",
    },
    "msg.waiting_phone": {
        "pt": "Aguardando o celular enviar o save — no celular, toque em "
              "ENVIAR SAVE DO CELULAR.",
        "en": "Waiting for the phone to send the save — on the phone, "
              "tap SEND PHONE SAVE.",
    },
    "msg.first_sync_done_pc": {
        "pt": "✓ Primeiro sync feito — a origem foi o PC.",
        "en": "✓ First sync done — the source was the PC.",
    },
    "msg.first_sync_done_phone": {
        "pt": "✓ Primeiro sync feito — a origem foi o celular.",
        "en": "✓ First sync done — the source was the phone.",
    },
    "msg.first_sync_waiting": {
        "pt": "✓ Origem guardada — à espera de o celular enviar o save.",
        "en": "✓ Source saved — waiting for the phone to send the save.",
    },
    "msg.close_game_first": {
        "pt": "Feche o jogo primeiro — o sync inicial espera o jogo fechar.",
        "en": "Close the game first — the first sync waits for it to close.",
    },
    "msg.game_saved": {
        "pt": "✓ {name} salvo — a vigiar a pasta do jogo.",
        "en": "✓ {name} saved — watching the game folder.",
    },
    "msg.sync_disabled": {"pt": "Sync desativado.", "en": "Sync disabled."},
    "msg.sync_enabled": {"pt": "Sync ativado.", "en": "Sync enabled."},
    "msg.autostart_failed": {
        "pt": "Não consegui alterar o arranque automático.",
        "en": "Couldn't change the autostart setting.",
    },
    "msg.autostart_windows_only": {
        "pt": "Arranque automático só funciona no Windows — escolha guardada.",
        "en": "Autostart only works on Windows — choice saved.",
    },
    "msg.wifi_only_here": {"pt": "✓ Sync só na Wi-Fi {ssid}.",
                           "en": "✓ Sync only on Wi-Fi {ssid}."},
    "msg.wifi_any": {"pt": "✓ Sync em qualquer rede.",
                     "en": "✓ Sync on any network."},
    "msg.wifi_read_fail": {
        "pt": "Não consegui ler a Wi-Fi atual — ligue o Wi-Fi e tente "
              "de novo.",
        "en": "Couldn't read the current Wi-Fi — turn Wi-Fi on and try again.",
    },
    "msg.settings_saved": {"pt": "✓ Configurações guardadas.",
                           "en": "✓ Settings saved."},
    "msg.open_selector_failed": {
        "pt": "Não consegui abrir o seletor — veja o Registro.",
        "en": "Couldn't open the picker — see the Log.",
    },
    "msg.state_read_failed": {
        "pt": "Não consegui ler o estado do jogo — veja o Registro.",
        "en": "Couldn't read the game's state — see the Log.",
    },
    # -- Configurações ----------------------------------------------------
    "settings.title": {"pt": "Configurações", "en": "Settings"},
    "settings.language": {"pt": "Idioma", "en": "Language"},
    "settings.language_auto": {"pt": "Automático (idioma do sistema)",
                               "en": "Automatic (system language)"},
    "settings.theme": {"pt": "Tema", "en": "Theme"},
    "settings.theme_dark": {"pt": "Escuro", "en": "Dark"},
    "settings.theme_light": {"pt": "Claro", "en": "Light"},
    "settings.autostart": {"pt": "Iniciar com o Windows",
                           "en": "Start with Windows"},
    "settings.daily": {"pt": "Sync diário às 06:00",
                       "en": "Daily sync at 06:00"},
    "settings.save": {"pt": "Salvar", "en": "Save"},
    "settings.cancel": {"pt": "Cancelar", "en": "Cancel"},
    # -- atualizações -----------------------------------------------------
    "update.title": {"pt": "Atualizações", "en": "Updates"},
    "update.checking": {"pt": "A verificar atualizações…",
                        "en": "Checking for updates…"},
    "update.up_to_date": {"pt": "Você já tem a versão mais recente ({version}).",
                          "en": "You're already on the latest version ({version})."},
    "update.available": {"pt": "Nova versão disponível: {version}",
                         "en": "New version available: {version}"},
    "update.current": {"pt": "Versão atual: {version}",
                       "en": "Current version: {version}"},
    "update.download_install": {"pt": "Baixar e instalar",
                                "en": "Download and install"},
    "update.later": {"pt": "Depois", "en": "Later"},
    "update.downloading": {"pt": "A baixar {name}…",
                           "en": "Downloading {name}…"},
    "update.downloaded": {"pt": "Instalador guardado em {path} — a abrir…",
                          "en": "Installer saved to {path} — opening…"},
    "update.failed": {"pt": "Não consegui verificar atualizações: {error}",
                      "en": "Couldn't check for updates: {error}"},
    "update.installer_open": {
        "pt": "O instalador foi aberto — siga as instruções dele para "
              "atualizar. O app atual continua a correr até você fechar.",
        "en": "The installer is open — follow its steps to update. "
              "The current app keeps running until you close it.",
    },
    "update.notes": {"pt": "Novidades:", "en": "What's new:"},
    # -- diálogo do sync inicial ------------------------------------------
    "initial.title": {"pt": "Sync inicial — {name}",
                      "en": "First sync — {name}"},
    "initial.heading": {"pt": "De onde vem o save do primeiro sync?",
                        "en": "Where does the first sync's save come from?"},
    "initial.body": {
        "pt": "Escolha o aparelho onde está o save que vale — o save do "
              "outro lado fica guardado num backup antes de ser "
              "substituído: nada é apagado sem backup.",
        "en": "Choose the device holding the save that counts — the other "
              "side's save is kept in a backup before being replaced: "
              "nothing is deleted without a backup.",
    },
    "initial.from_pc": {"pt": "Começar pelo PC (Windows)\n"
                              "O save do PC vai para o celular",
                        "en": "Start from the PC (Windows)\n"
                              "The PC save goes to the phone"},
    "initial.from_android": {"pt": "Começar pelo celular (Android)\n"
                                   "O save do celular vai para o PC",
                             "en": "Start from the phone (Android)\n"
                                   "The phone save goes to the PC"},
    "initial.cancel": {"pt": "Cancelar", "en": "Cancel"},
    "initial.footer": {
        "pt": "Depois desta escolha, os próximos syncs decidem sozinhos "
              "pelo save mais recente.",
        "en": "After this choice, later syncs decide on their own by the "
              "newest save.",
    },
    # -- diálogo do jogo ---------------------------------------------------
    "game.add_title": {"pt": "Adicionar jogo", "en": "Add game"},
    "game.edit_title": {"pt": "Editar jogo", "en": "Edit game"},
    "game.section_game": {"pt": "Jogo", "en": "Game"},
    "game.section_pc": {"pt": "No PC", "en": "On the PC"},
    "game.section_android": {"pt": "No Android", "en": "On Android"},
    "game.name": {"pt": "Nome do jogo", "en": "Game name"},
    "game.id": {"pt": "ID (letras minúsculas, sem espaços)",
                "en": "ID (lowercase letters, no spaces)"},
    "game.folder": {"pt": "Pasta do jogo", "en": "Game folder"},
    "game.pc_save_rel": {"pt": "Save no PC (relativo à pasta do jogo, "
                               "ou absoluto)",
                         "en": "Save on the PC (relative to the game "
                               "folder, or absolute)"},
    "game.pc_process_names": {
        "pt": "Processos no Windows — nome EXATO do Gerenciador de "
              "Tarefas (separados por vírgula)",
        "en": "Windows processes — EXACT Task Manager name "
              "(comma-separated)",
    },
    "game.pc_process_hint": {
        "pt": "Tem de ser igual ao nome que aparece no Gerenciador de "
              "Tarefas (ex.: wwhd.exe). É por este nome que o app sabe "
              "quando o jogo abre e quando fecha — com o nome errado, "
              "o sync ao fechar nunca dispara. Ao salvar, o app avisa "
              "no Registro se nenhum dos nomes for detetado, e o "
              "cartão do jogo mostra o aviso até o jogo ser visto a "
              "rodar uma vez.",
        "en": "It must match the name shown in Task Manager (e.g.: "
              "wwhd.exe). This name tells the app when the game opens "
              "and closes — with the wrong name, the sync on close "
              "never fires. On save, the app warns in the Log if none "
              "of the names is detected, and the game card shows the "
              "warning until the game is seen running once.",
    },
    "game.include": {
        "pt": "Arquivos a sincronizar (* = pasta inteira; ex.: *.sav)",
        "en": "Files to sync (* = whole folder; e.g.: *.sav)",
    },
    "game.choose_folder": {"pt": "Escolher pasta do jogo…",
                           "en": "Choose game folder…"},
    "game.android_save_path": {"pt": "Save no Android (caminho absoluto, "
                                     "via Shizuku)",
                              "en": "Save on Android (absolute path, "
                                    "via Shizuku)"},
    "game.android_package": {"pt": "Pacote Android (ex.: org.wwhdrecomp.app)",
                             "en": "Android package (e.g.: org.wwhdrecomp.app)"},
    "game.save": {"pt": "Salvar", "en": "Save"},
    "game.cancel": {"pt": "Cancelar", "en": "Cancel"},
    "game.name_required": {"pt": "Dê um nome ao jogo para salvar.",
                           "en": "Give the game a name to save."},
    "game.folder_required": {"pt": "Escolha a pasta do jogo no PC para "
                                   "salvar — sem ela o jogo não aparece na "
                                   "tela inicial.",
                             "en": "Choose the game folder on the PC to "
                                   "save — without it the game will not show "
                                   "on the home screen."},
    # -- diálogo da Wi-Fi ---------------------------------------------------
    "wifi.title": {"pt": "Wi-Fi permitida", "en": "Allowed Wi-Fi"},
    "wifi.heading": {"pt": "Em que Wi-Fi o sync pode correr?",
                     "en": "On which Wi-Fi may sync run?"},
    "wifi.body": {
        "pt": "Fora da(s) rede(s) escolhida(s), a descoberta na rede, o "
              "sync manual e o sync diário ficam em pausa (o sync diário "
              "fica pendente e dispara quando o celular voltar à rede). "
              "Vazio = qualquer rede.",
        "en": "Outside the chosen network(s), network discovery, manual "
              "sync and daily sync pause (daily sync stays pending and "
              "fires when the phone is back on the network). "
              "Empty = any network.",
    },
    "wifi.current": {"pt": "Wi-Fi atual: {ssid}",
                     "en": "Current Wi-Fi: {ssid}"},
    "wifi.current_unknown": {"pt": "Wi-Fi atual: desconhecida (cabo, ou sem Wi-Fi)",
                             "en": "Current Wi-Fi: unknown (wired, or no Wi-Fi)"},
    "wifi.entry_label": {"pt": "Redes permitidas (SSIDs separados por vírgula):",
                         "en": "Allowed networks (SSIDs, comma-separated):"},
    "wifi.use_current": {"pt": "Usar a Wi-Fi atual",
                         "en": "Use the current Wi-Fi"},
    "wifi.save": {"pt": "Salvar", "en": "Save"},
    "wifi.cancel": {"pt": "Cancelar", "en": "Cancel"},
    # -- janela de backups ---------------------------------------------------
    "backups.title": {"pt": "Backups — {name}", "en": "Backups — {name}"},
    "backups.intro": {
        "pt": "Cada sync faz backup antes de sobrescrever. Restaurar faz "
              "backup do save atual antes de trocar.",
        "en": "Every sync backs up before overwriting. Restoring backs up "
              "the current save before swapping.",
    },
    "backups.empty": {
        "pt": "Nenhum backup ainda — o primeiro aparece no primeiro sync "
              "com mudanças.",
        "en": "No backups yet — the first one shows up on the first sync "
              "with changes.",
    },
    "backups.restore": {"pt": "Restaurar backup selecionado",
                        "en": "Restore selected backup"},
    "backups.restore_title": {"pt": "Restaurar backup",
                              "en": "Restore backup"},
    "backups.restored": {"pt": "Backup restaurado",
                         "en": "Backup restored"},
    "backups.restore_failed": {"pt": "Não foi possível restaurar",
                               "en": "Couldn't restore"},
    # -- títulos de janelas secundárias ---------------------------------------
    "log.title": {"pt": "Registro — últimas ações", "en": "Log — recent actions"},
    "recomps.title": {"pt": "Base de recomps", "en": "Recomp database"},
    "recomps.unavailable": {
        "pt": "Base de recomps indisponível (recomp_sync/recomps.json em falta).",
        "en": "Recomp database unavailable (recomp_sync/recomps.json missing).",
    },
    "recomps.header": {
        "pt": "Base de recomps — {verified} verificado(s), {pending} por confirmar.\n\n",
        "en": "Recomp database — {verified} verified, {pending} to confirm.\n\n",
    },
    "recomps.verified": {"pt": "✓ Verificado", "en": "✓ Verified"},
    "recomps.pending": {"pt": "a confirmar", "en": "to confirm"},
    "recomps.android_package": {"pt": "Pacote Android: {value}",
                                "en": "Android package: {value}"},
    "recomps.android_save": {"pt": "Save Android: {value}",
                             "en": "Android save: {value}"},
    "recomps.pc_save": {"pt": "Save PC: {value}", "en": "PC save: {value}"},
    "recomps.source": {"pt": "Fonte: {source} — {url}",
                       "en": "Source: {source} — {url}"},
    # -- exportar backup -------------------------------------------------------
    "export.failed_title": {"pt": "Não foi possível exportar",
                            "en": "Couldn't export"},
    "export.done_title": {"pt": "Backup exportado", "en": "Backup exported"},
    # -- diálogo de confirmação genérico ----------------------------------------
    "confirm.remove_title": {"pt": "Remover", "en": "Remove"},
    "confirm.remove_body": {"pt": "Remover {name}?", "en": "Remove {name}?"},
    "confirm.reset_initial_title": {"pt": "Refazer sync inicial",
                                    "en": "Redo first sync"},
    "confirm.reset_initial_body": {
        "pt": "Apagar a escolha do primeiro sync de {name}?\n"
              "O próximo sync volta a pedir a origem. Nenhum save é apagado.",
        "en": "Clear the first-sync choice for {name}?\n"
              "The next sync will ask for the source again. No save is deleted.",
    },
    "confirm.compat_title": {"pt": "Compatibilidade não verificada",
                             "en": "Compatibility not verified"},
    "confirm.compat_body": {
        "pt": "O save de {name} pode não ser compatível entre PC e Android.\n\n"
              "{note}\n\n"
              "Sincronizar na mesma? O save atual fica guardado num backup "
              "antes de ser substituído.",
        "en": "The save for {name} may not be compatible between PC and Android.\n\n"
              "{note}\n\n"
              "Sync anyway? The current save is kept in a backup before "
              "being replaced.",
    },
    "confirm.restore_body": {
        "pt": "Restaurar o backup de {when} para a pasta do jogo?\n"
              "O save atual fica guardado num backup.",
        "en": "Restore the backup from {when} to the game folder?\n"
              "The current save is kept in a backup.",
    },
    "confirm.restored_body": {"pt": "{count} arquivo(s) restaurados.",
                              "en": "{count} file(s) restored."},
    "confirm.export_body": {
        "pt": "Configurações e índice do store guardados em:\n{path}\n\n"
              "Os arquivos de save continuam na pasta store/ — o instalador "
              "e o desinstalador preservam-nos. Este zip guarda a config, o "
              "índice do store e os marcadores do sync inicial.",
        "en": "Settings and store index saved to:\n{path}\n\n"
              "Save files stay in the store/ folder — the installer and "
              "uninstaller keep them. This zip holds the config, the store "
              "index and the first-sync markers.",
    },
    "confirm.export_failed_body": {"pt": "Não consegui criar o backup:\n{error}",
                                   "en": "Couldn't create the backup:\n{error}"},
}


class Translator:
    """Tradutor mínimo: `t("chave", **vars)` na língua resolvida.

    `lang` pode ser "auto" (seguir o sistema), "pt" ou "en" — é o
    valor que vive em config.json ("language"). A língua efetiva fica
    em `.lang`; mudar a escolha é `set_language()` + guardar a config.
    """

    def __init__(self, lang=AUTO):
        self.config_value = lang if lang is not None else AUTO
        self.lang = resolve_language(self.config_value)

    def set_language(self, value) -> str:
        """Guarda a escolha ("auto" | "pt" | "en") e resolve-a.

        Valores desconhecidos caem para português, mas a escolha
        guardada é a que o utilizador fez (só a resolução é que cai).
        Devolve a língua efetiva.
        """
        self.config_value = value if value is not None else AUTO
        self.lang = resolve_language(self.config_value)
        return self.lang

    def t(self, key: str, **kwargs) -> str:
        entry = STRINGS.get(key)
        if entry is None:
            return key
        text = entry.get(self.lang) or entry.get(DEFAULT_LANGUAGE) or key
        if kwargs:
            try:
                return text.format(**kwargs)
            except (KeyError, IndexError, ValueError):
                return text
        return text


def get_translator(config_value=AUTO) -> Translator:
    """Atalho: Translator já resolvido a partir do valor da config."""
    return Translator(config_value)


__all__ = [
    "AUTO",
    "DEFAULT_LANGUAGE",
    "STRINGS",
    "SUPPORTED_LANGUAGES",
    "Translator",
    "available_languages",
    "detect_system_language",
    "get_translator",
    "resolve_language",
]
