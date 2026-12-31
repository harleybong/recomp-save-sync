//! Internacionalização - port de `i18n.py` (1.1).
//!
//! Dicionários PT + EN + ES (chaves pt, en e es: 176 do Python + `games.title`,
//! da UI, + 32 da UI completa desta rodada - ver abaixo).
//! PT e EN gerados a partir das strings reais do Python; ES
//! decidido pelo Harley em 2026-12-09 - a Rust já nasce com espanhol.
//! 78 chaves de ES vêm do `values-es` do Android
//! (`android/app/src/main/res/values-es/strings.xml`, main 1.1.11);
//! 130 são traduções novas do PT, fiéis à terminologia do Android
//! (teléfono, copia de seguridad, sincronización) e marcadas para
//! revisão dele - ver `ES_NEW_TRANSLATIONS` em `rust/README.md`.
//! (`games.title` também é nova, da UI - "Juegos" do Android.)
//! Português continua o padrão. Sem escolha manual, o app segue o
//! idioma do sistema; noutro idioma, cai para português.
//! `t()` nunca falha por falta de chave: cai para o português e, em
//! último caso, devolve a própria chave.

/// Valor de config que significa "seguir o idioma do sistema".
pub const AUTO: &str = "auto";
/// Idioma padrão.
pub const DEFAULT_LANGUAGE: &str = "pt";

/// Idiomas suportados: (código, nome para mostrar).
pub const SUPPORTED_LANGUAGES: &[(&str, &str)] =
    &[("pt", "Português"), ("en", "English"), ("es", "Español")];

/// (chave, texto em PT, texto em EN, texto em ES). PT/EN gerados a partir do Python - não editar à mão.
pub static STRINGS: &[(&str, &str, &str, &str)] = &[
    ("app.subtitle", "Saves de jogos recompilados · PC ↔ Android · só na rede local", "Recompiled game saves · PC ↔ Android · local network only", "Saves de juegos recompilados · PC ↔ Android · solo en la red local"),
    ("backups.empty", "Nenhum backup ainda - o primeiro aparece no primeiro sync com mudanças.", "No backups yet - the first one shows up on the first sync with changes.", "Aún no hay copias - la primera aparece en la primera sincronización con cambios."),
    ("backups.intro", "Cada sync faz backup antes de sobrescrever. Restaurar faz backup do save atual antes de trocar.", "Every sync backs up before overwriting. Restoring backs up the current save before swapping.", "Cada sincronización hace una copia antes de sobrescribir. Restaurar guarda primero el save actual en una copia."),
    ("backups.restore", "Restaurar backup selecionado", "Restore selected backup", "Restaurar copia seleccionada"),
    ("backups.restore_failed", "Não foi possível restaurar", "Couldn't restore", "No se pudo restaurar."),
    ("backups.restore_title", "Restaurar backup", "Restore backup", "Restaurar copia"),
    ("backups.restored", "Backup restaurado", "Backup restored", "Copia restaurada."),
    ("backups.title", "Backups - {name}", "Backups - {name}", "Copias de seguridad - {name}"),
    ("btn.add_first_game", "Adicionar o primeiro jogo", "Add your first game", "Añadir el primer juego"),
    ("btn.add_game", "+ Adicionar jogo", "+ Add game", "+ Añadir juego"),
    ("btn.check_updates", "Verificar atualizações", "Check for updates", "Buscar actualizaciones"),
    ("btn.export_backup", "Exportar backup", "Export backup", "Exportar copia"),
    ("btn.log", "Registro", "Log", "Registro"),
    ("btn.quit", "Sair", "Quit", "Salir"),
    ("btn.recomps", "Base de recomps", "Recomp database", "Base de recomps"),
    ("btn.settings", "Configurações", "Settings", "Ajustes"),
    ("btn.theme_dark", "◐ Tema escuro", "◐ Dark theme", "◐ Tema oscuro"),
    ("btn.theme_light", "◐ Tema claro", "◐ Light theme", "◐ Tema claro"),
    ("btn.update_available", "⬆ Atualização {version} disponível", "⬆ Update {version} available", "⬆ Actualización {version} disponible"),
    ("btn.wifi_any", "Qualquer rede", "Any network", "Cualquier red"),
    ("btn.wifi_edit", "Editar Wi-Fi…", "Edit Wi-Fi…", "Editar Wi-Fi…"),
    ("btn.wifi_only_here", "Só nesta Wi-Fi", "Only on this Wi-Fi", "Solo en esta Wi-Fi"),
    ("card.action_backups", "Backups", "Backups", "Copias de seguridad"),
    ("card.action_disable", "Desativar sync", "Disable sync", "Desactivar sincronización"),
    ("card.action_edit", "Editar", "Edit", "Editar"),
    ("card.action_enable", "Ativar sync", "Enable sync", "Activar sincronización"),
    ("card.action_remove", "Remover", "Remove", "Eliminar"),
    ("card.action_reset_initial", "Refazer sync inicial", "Redo first sync", "Rehacer sincronización inicial"),
    ("card.action_preview", "Prévia do sync", "Sync preview", "Vista previa de sincronización"),
    ("preview.title", "Prévia do sync - {name}", "Sync preview - {name}", "Vista previa - {name}"),
    ("preview.body", "Nada foi gravado ainda. Confira o que sobe, o que desce e o que já está igual.", "Nothing has been written yet. Check what goes up, what comes down and what is already equal.", "Todavía no se ha grabado nada. Revisa qué sube, qué baja y qué ya está igual."),
    ("preview.empty", "Os saves já estão iguais. Nenhum arquivo mudaria.", "The saves are already equal. No file would change.", "Los saves ya están iguales. Ningún archivo cambiaría."),
    ("preview.equal", "{count} arquivo(s) já igual(is).", "{count} file(s) already equal.", "{count} archivo(s) ya igual(es)."),
    ("preview.to_phone", "{rel}: PC para celular ({size})", "{rel}: PC to phone ({size})", "{rel}: PC al teléfono ({size})"),
    ("preview.to_pc", "{rel}: celular para PC ({size})", "{rel}: phone to PC ({size})", "{rel}: teléfono al PC ({size})"),
    ("preview.conflict", "Conflito em {rel}: PC {pc_size} em {pc_when}; celular {phone_size} em {phone_when}. Escolha qual lado vence. O outro fica em backup.", "Conflict in {rel}: PC {pc_size} at {pc_when}; phone {phone_size} at {phone_when}. Choose which side wins. The other stays in a backup.", "Conflicto en {rel}: PC {pc_size} el {pc_when}; teléfono {phone_size} el {phone_when}. Elige qué lado gana. El otro queda en una copia."),
    ("preview.use_pc", "Usar o PC", "Use the PC", "Usar el PC"),
    ("preview.use_phone", "Usar o celular", "Use the phone", "Usar el teléfono"),
    ("preview.sync_now", "Sincronizar agora", "Sync now", "Sincronizar ahora"),
    ("status.conflict", "Conflito", "Conflict", "Conflicto"),
    ("diag.title", "Diagnóstico de conexão", "Connection diagnostics", "Diagnóstico de conexión"),
    ("diag.button", "Diagnosticar conexão", "Run connection diagnostics", "Diagnosticar conexión"),
    ("diag.body", "Verificação sem mostrar token nem conteúdo dos saves.", "Checks without showing the token or save contents.", "Comprobación sin mostrar el token ni el contenido de los saves."),
    ("diag.ok", "OK", "OK", "OK"),
    ("diag.fail", "Falhou", "Failed", "Falló"),
    ("diag.server", "Servidor local na porta {detail}", "Local server on port {detail}", "Servidor local en el puerto {detail}"),
    ("diag.token", "Token configurado", "Token configured", "Token configurado"),
    ("diag.wifi", "Wi-Fi permitida {detail}", "Allowed Wi-Fi {detail}", "Wi-Fi permitida {detail}"),
    ("diag.phone", "Celular visto na rede {detail}", "Phone seen on the network {detail}", "Teléfono visto en la red {detail}"),
    ("diag.clock", "Relógio do PC: {detail}", "PC clock: {detail}", "Reloj del PC: {detail}"),
    ("diag.game_folder", "Pasta do save encontrada: {detail}", "Save folder found: {detail}", "Carpeta del save encontrada: {detail}"),
    ("diag.game_closed", "Jogo fechado: {detail}", "Game closed: {detail}", "Juego cerrado: {detail}"),
    ("card.choose_initial", "Escolher origem do primeiro sync", "Choose first-sync source", "Elegir el origen de la primera sincronización"),
    ("card.initial_android", "Aguardando o save do celular - no celular, toque em ENVIAR SAVE DO CELULAR.", "Waiting for the phone's save - on the phone, tap SEND PHONE SAVE.", "Esperando el save del teléfono - en el teléfono, toca ENVIAR SAVE DEL TELÉFONO."),
    ("card.initial_pc", "Origem: PC - toque em Sincronizar agora (origem: PC) aqui para enviar o save do PC.", "Source: PC - tap Sync now (source: PC) here to send the PC save.", "Origen: PC - toca Sincronizar ahora (origen: PC) aquí para enviar el save del PC."),
    ("card.initial_pending", "Primeiro sync por fazer - escolha de qual aparelho vem o save (o outro fica em backup).", "First sync pending - choose which device the save comes from (the other one is kept in a backup).", "Primera sincronización pendiente - elige de qué dispositivo viene el save (el otro queda en una copia)."),
    ("card.last_sync_date", "Último sync: {date}, {hour}", "Last sync: {date}, {hour}", "Última sincronización: {date}, {hour}"),
    ("card.last_sync_never", "Ainda não sincronizado", "Not synced yet", "Aún no sincronizado"),
    ("card.last_sync_today", "Último sync: hoje, {hour}", "Last sync: today, {hour}", "Última sincronización: hoy, {hour}"),
    ("card.last_sync_yesterday", "Último sync: ontem, {hour}", "Last sync: yesterday, {hour}", "Última sincronización: ayer, {hour}"),
    ("card.no_folder", "Falta escolher a pasta do jogo no PC - toque em Editar.", "Pick the game's folder on the PC first - tap Edit.", "Falta elegir la carpeta del juego en el PC - toca Editar."),
    ("card.no_games_body", "Adicione o primeiro jogo recompilado - por exemplo, o Wind Waker HD Recomp - e escolha a pasta dele no PC.", "Add your first recompiled game - for example, Wind Waker HD Recomp - and pick its folder on the PC.", "Añade tu primer juego recompilado - por ejemplo, Wind Waker HD Recomp - y elige su carpeta en el PC."),
    ("card.no_games_title", "Nenhum jogo ainda", "No games yet", "Aún no hay juegos"),
    ("card.sync_initial_pc", "Sincronizar agora (origem: PC)", "Sync now (source: PC)", "Sincronizar ahora (origen: PC)"),
    ("card.sync_now", "Sincronizar agora", "Sync now", "Sincronizar ahora"),
    ("card.syncing", "A sincronizar…", "Syncing…", "Sincronizando…"),
    ("card.waiting_phone", "Aguardando o celular enviar o save…", "Waiting for the phone to send the save…", "Esperando a que el teléfono envíe el save…"),
    ("card.wifi_paused", "⏸ Fora da Wi-Fi permitida - o sync de rede está em pausa nesta rede.", "⏸ Outside the allowed Wi-Fi - network sync is paused on this network.", "⏸ Fuera de la Wi-Fi permitida - la sincronización de red está en pausa en esta red."),
    ("choose.already_added", "Já adicionado - abrir para editar", "Already added - open to edit", "Ya añadido - abrir para editar"),
    ("choose.count", "{count} jogos", "{count} games", "{count} juegos"),
    ("choose.empty", "Catálogo vazio.", "Catalog is empty.", "Catálogo vacío."),
    ("choose.loading", "A carregar o catálogo Recompa…", "Loading the Recompa catalog…", "Cargando el catálogo de Recompa…"),
    ("choose.no_match", "Nenhum jogo com esse nome.", "No game with that name.", "Ningún juego con ese nombre."),
    ("choose.note_path", "caminho do save a confirmar", "save path to confirm", "ruta del save por confirmar"),
    ("choose.refresh", "Atualizar", "Refresh", "Actualizar"),
    ("choose.search", "Procurar jogo…", "Search games…", "Buscar juego…"),
    ("choose.show_more", "Mostrar mais ({remaining} restantes)", "Show more ({remaining} left)", "Mostrar más ({remaining} restantes)"),
    ("choose.source_cache", "Catálogo Recompa (cache)", "Recompa catalog (cache)", "Catálogo de Recompa (caché)"),
    ("choose.source_embedded", "Base embutida", "Built-in database", "Base integrada"),
    ("choose.source_network", "Catálogo Recompa (rede)", "Recompa catalog (network)", "Catálogo de Recompa (red)"),
    ("choose.title", "Escolher jogo", "Choose game", "Elegir juego"),
    ("choose.unverified_body", "O save de {name} ainda não foi verificado entre PC e Android - os caminhos precisam de ser confirmados na tela de edição antes de sincronizar.", "The save for {name} hasn't been verified between PC and Android yet - the paths need to be confirmed on the edit screen before syncing.", "El save de {name} aún no se ha verificado entre PC y Android - las rutas deben confirmarse en la pantalla de edición antes de sincronizar."),
    ("choose.unverified_confirm", "Adicionar mesmo assim", "Add anyway", "Añadir de todos modos"),
    ("choose.unverified_title", "Jogo não verificado", "Unverified game", "Juego no verificado"),
    ("choose.use_game", "Usar este jogo", "Use this game", "Usar este juego"),
    ("compat.ok", "Save compatível PC ↔ Android", "Save compatible PC ↔ Android", "Save compatible PC ↔ Android"),
    ("compat.partial", "Compatibilidade parcial: {note}", "Partial compatibility: {note}", "Compatibilidad parcial: {note}"),
    ("compat.partial_short", "Compatibilidade parcial", "Partial compatibility", "Compatibilidad parcial"),
    ("compat.unknown", "⚠ Compatibilidade não verificada", "⚠ Compatibility not verified", "Compatibilidad no verificada"),
    ("confirm.compat_body", "O save de {name} pode não ser compatível entre PC e Android.

{note}

Sincronizar na mesma? O save atual fica guardado num backup antes de ser substituído.", "The save for {name} may not be compatible between PC and Android.

{note}

Sync anyway? The current save is kept in a backup before being replaced.", "Es posible que el save de {name} no sea compatible entre PC y Android.

{note}

¿Sincronizar de todos modos? El save actual queda guardado en una copia antes de ser sustituido."),
    ("confirm.compat_title", "Compatibilidade não verificada", "Compatibility not verified", "Compatibilidad no verificada"),
    ("confirm.export_body", "Configurações e índice do store guardados em:
{path}

Os arquivos de save continuam na pasta store/ - o instalador e o desinstalador preservam-nos. Este zip guarda a config, o índice do store e os marcadores do sync inicial.", "Settings and store index saved to:
{path}

Save files stay in the store/ folder - the installer and uninstaller keep them. This zip holds the config, the store index and the first-sync markers.", "Configuración e índice del store guardados en:
{path}

Los archivos de save siguen en la carpeta store/ - el instalador y el desinstalador los conservan. Este zip guarda la configuración, el índice del store y los marcadores de la sincronización inicial."),
    ("confirm.export_failed_body", "Não consegui criar o backup:
{error}", "Couldn't create the backup:
{error}", "No se pudo crear la copia:
{error}"),
    ("confirm.remove_body", "Remover {name}?", "Remove {name}?", "¿Eliminar {name}?"),
    ("confirm.remove_title", "Remover", "Remove", "Eliminar"),
    ("confirm.reset_initial_body", "Apagar a escolha do primeiro sync de {name}?
O próximo sync volta a pedir a origem. Nenhum save é apagado.", "Clear the first-sync choice for {name}?
The next sync will ask for the source again. No save is deleted.", "¿Borrar la elección de la primera sincronización de {name}? La próxima sincronización volverá a pedir el origen. Ningún save se borra."),
    ("confirm.reset_initial_title", "Refazer sync inicial", "Redo first sync", "Rehacer sincronización inicial"),
    ("confirm.restore_body", "Restaurar o backup de {when} para a pasta do jogo?
O save atual fica guardado num backup.", "Restore the backup from {when} to the game folder?
The current save is kept in a backup.", "¿Restaurar la copia de {when} en la carpeta del juego?
El save actual queda guardado en una copia."),
    ("confirm.restored_body", "{count} arquivo(s) restaurados.", "{count} file(s) restored.", "{count} archivo(s) restaurados."),
    ("conn.copy_token", "Copiar token", "Copy token", "Copiar token"),
    ("conn.daily_last", "Último sync diário: {when}", "Last daily sync: {when}", "Última sincronización diaria: {when}"),
    ("conn.daily_off", "Sync diário às 06:00 desligado", "Daily sync at 06:00 is off", "Sincronización diaria a las 06:00 desactivada"),
    ("conn.daily_on_never", "Sync diário às 06:00 ligado - ainda não correu hoje", "Daily sync at 06:00 is on - it hasn't run today yet", "Sincronización diaria a las 06:00 activada - aún no se ha ejecutado hoy"),
    ("conn.daily_pending", "  ·  ⏳ pendente - dispara quando o celular for descoberto na rede", "  ·  ⏳ pending - runs when the phone is found on the network", "  ·  ⏳ pendiente - se ejecuta cuando se descubra el teléfono en la red"),
    ("conn.no_phone", "Nenhum celular encontrado ainda - abra o app no celular, na mesma Wi-Fi.", "No phone found yet - open the app on your phone, on the same Wi-Fi.", "Aún no se ha encontrado ningún teléfono - abre la app en el teléfono, en la misma Wi-Fi."),
    ("conn.phone_ago", "Celular encontrado ({ip}) · há {mins} min", "Phone found ({ip}) · {mins} min ago", "Teléfono encontrado ({ip}) · hace {mins} min"),
    ("conn.phone_now", "Celular encontrado ({ip}) · agora mesmo", "Phone found ({ip}) · just now", "Teléfono encontrado ({ip}) · ahora mismo"),
    ("conn.server", "Servidor ativo - {ip}:{port}", "Server running - {ip}:{port}", "Servidor activo - {ip}:{port}"),
    ("dialog.close", "Fechar", "Close", "Cerrar"),
    ("dialog.no", "Não", "No", "No"),
    ("dialog.yes", "Sim", "Yes", "Sí"),
    ("dir.both", "Novidades nos dois lados", "Changes on both sides", "Novedades en ambos lados"),
    ("dir.pc", "Mais recente: PC", "Newest: PC", "Más reciente: PC"),
    ("dir.phone", "Mais recente: celular", "Newest: phone", "Más reciente: teléfono"),
    ("dir.same", "Saves iguais", "Saves are identical", "Saves iguales"),
    ("export.done_title", "Backup exportado", "Backup exported", "Copia exportada"),
    ("export.failed_title", "Não foi possível exportar", "Couldn't export", "No se pudo exportar"),
    ("game.add_title", "Adicionar jogo", "Add game", "Añadir juego"),
    ("game.android_package", "Pacote Android (ex.: org.wwhdrecomp.app)", "Android package (e.g.: org.wwhdrecomp.app)", "Paquete Android (ej.: org.wwhdrecomp.app)"),
    ("game.android_save_path", "Save no Android (caminho absoluto, via Shizuku)", "Save on Android (absolute path, via Shizuku)", "Save en Android (ruta absoluta, vía Shizuku)"),
    ("game.cancel", "Cancelar", "Cancel", "Cancelar"),
    ("game.choose_folder", "Escolher pasta do jogo…", "Choose game folder…", "Elegir carpeta del juego…"),
    ("game.edit_title", "Editar jogo", "Edit game", "Editar juego"),
    ("game.folder", "Pasta do jogo", "Game folder", "Carpeta del juego"),
    ("game.folder_required", "Escolha a pasta do jogo no PC para salvar - sem ela o jogo não aparece na tela inicial.", "Choose the game folder on the PC to save - without it the game will not show on the home screen.", "Elige la carpeta del juego en el PC para guardar - sin ella, el juego no aparece en la pantalla principal."),
    ("game.id", "ID (letras minúsculas, sem espaços)", "ID (lowercase letters, no spaces)", "ID (letras minúsculas, sin espacios)"),
    ("game.include", "Arquivos a sincronizar (* = pasta inteira; ex.: *.sav)", "Files to sync (* = whole folder; e.g.: *.sav)", "Archivos a sincronizar (* = carpeta entera; ej.: *.sav)"),
    ("game.name", "Nome do jogo", "Game name", "Nombre del juego"),
    ("game.name_required", "Dê um nome ao jogo para salvar.", "Give the game a name to save.", "Dale un nombre al juego para guardar."),
    ("game.pc_process_hint", "Tem de ser igual ao nome que aparece no Gerenciador de Tarefas (ex.: wwhd.exe). É por este nome que o app sabe quando o jogo abre e quando fecha - com o nome errado, o sync ao fechar nunca dispara. Ao salvar, o app avisa no Registro se nenhum dos nomes for detetado, e o cartão do jogo mostra o aviso até o jogo ser visto a rodar uma vez.", "It must match the name shown in Task Manager (e.g.: wwhd.exe). This name tells the app when the game opens and closes - with the wrong name, the sync on close never fires. On save, the app warns in the Log if none of the names is detected, and the game card shows the warning until the game is seen running once.", "Tiene que ser igual al nombre que aparece en el Administrador de tareas (ej.: wwhd.exe). Es por este nombre que la app sabe cuándo se abre el juego y cuándo se cierra - con el nombre equivocado, la sincronización al cerrar nunca se dispara. Al guardar, la app avisa en el Registro si no se detecta ninguno de los nombres, y la tarjeta del juego muestra el aviso hasta que el juego se vea ejecutándose una vez."),
    ("game.pc_process_names", "Processos no Windows - nome EXATO do Gerenciador de Tarefas (separados por vírgula)", "Windows processes - EXACT Task Manager name (comma-separated)", "Procesos en Windows - nombre EXACTO del Administrador de tareas (separados por comas)"),
    ("game.pc_save_rel", "Save no PC (relativo à pasta do jogo, ou absoluto)", "Save on the PC (relative to the game folder, or absolute)", "Save en el PC (relativo a la carpeta del juego, o absoluto)"),
    ("game.save", "Salvar", "Save", "Guardar"),
    ("game.section_android", "No Android", "On Android", "En Android"),
    ("game.section_game", "Jogo", "Game", "Juego"),
    ("game.section_pc", "No PC", "On the PC", "En el PC"),
    ("games.title", "Jogos", "Games", "Juegos"),
    ("home.choose_game", "Escolher jogo", "Choose game", "Elegir juego"),
    ("home.connection_title", "Ligação", "Connection", "Conexión"),
    ("home.daily_title", "Sync diário às 06:00", "Daily sync at 06:00", "Sincronización diaria a las 06:00"),
    ("initial.body", "Escolha o aparelho onde está o save que vale - o save do outro lado fica guardado num backup antes de ser substituído: nada é apagado sem backup.", "Choose the device holding the save that counts - the other side's save is kept in a backup before being replaced: nothing is deleted without a backup.", "Elige el dispositivo donde está el save que vale - el save del otro lado queda guardado en una copia antes de ser sustituido: nada se borra sin copia."),
    ("initial.cancel", "Cancelar", "Cancel", "Cancelar"),
    ("initial.footer", "Depois desta escolha, os próximos syncs decidem sozinhos pelo save mais recente.", "After this choice, later syncs decide on their own by the newest save.", "Después de esta elección, las próximas sincronizaciones deciden solas por el save más reciente."),
    ("initial.from_android", "Começar pelo celular (Android)
O save do celular vai para o PC", "Start from the phone (Android)
The phone save goes to the PC", "Empezar por el teléfono (Android)
El save del teléfono va al PC"),
    ("initial.from_pc", "Começar pelo PC (Windows)
O save do PC vai para o celular", "Start from the PC (Windows)
The PC save goes to the phone", "Empezar por el PC (Windows)
El save del PC va al teléfono"),
    ("initial.heading", "De onde vem o save do primeiro sync?", "Where does the first sync's save come from?", "¿De dónde viene el save de la primera sincronización?"),
    ("initial.title", "Sync inicial - {name}", "First sync - {name}", "Sincronización inicial - {name}"),
    ("log.copy", "Copiar registro", "Copy log", "Copiar registro"),
    ("log.title", "Registro - últimas ações", "Log - recent actions", "Registro - últimas acciones"),
    ("log.show_full", "Ver registro inteiro", "View full log", "Ver registro completo"),
    ("log.collapse", "Recolher registro", "Collapse log", "Contraer registro"),
    ("log.showing_recent", "Mostrando as últimas {shown} de {total} linhas.", "Showing the last {shown} of {total} lines.", "Mostrando las últimas {shown} de {total} líneas."),
    ("log.showing_all", "Mostrando todas as {total} linhas.", "Showing all {total} lines.", "Mostrando todas las {total} líneas."),
    ("msg.autostart_failed", "Não consegui alterar o arranque automático.", "Couldn't change the autostart setting.", "No se pudo cambiar el inicio automático."),
    ("msg.autostart_windows_only", "Arranque automático só funciona no Windows - escolha guardada.", "Autostart only works on Windows - choice saved.", "El inicio automático solo funciona en Windows - elección guardada."),
    ("msg.close_game_first", "Feche o jogo primeiro - o sync inicial espera o jogo fechar.", "Close the game first - the first sync waits for it to close.", "Cierra el juego primero - la sincronización inicial espera a que se cierre el juego."),
    ("msg.first_sync_done_pc", "Primeiro sync feito - a origem foi o PC.", "First sync done - the source was the PC.", "Primera sincronización hecha - el origen fue el PC."),
    ("msg.first_sync_done_phone", "Primeiro sync feito - a origem foi o celular.", "First sync done - the source was the phone.", "Primera sincronización hecha - el origen fue el teléfono."),
    ("msg.first_sync_waiting", "Origem guardada - à espera de o celular enviar o save.", "Source saved - waiting for the phone to send the save.", "Origen guardado - esperando a que el teléfono envíe el save."),
    ("msg.game_open_sync", "O jogo está aberto - feche o jogo para sincronizar.", "The game is open - close the game to sync.", "El juego está abierto - ciérralo para sincronizar."),
    ("msg.game_removed", "{name} removido.", "{name} removed.", "{name} eliminado."),
    ("msg.game_saved", "{name} salvo - a vigiar a pasta do jogo.", "{name} saved - watching the game folder.", "{name} guardado - vigilando la carpeta del juego."),
    ("msg.log_copied", "Registro copiado.", "Log copied.", "Registro copiado."),
    ("msg.no_folder_sync", "Escolha a pasta do jogo (Editar) antes de sincronizar.", "Pick the game's folder (Edit) before syncing.", "Elige la carpeta del juego (Editar) antes de sincronizar."),
    ("msg.open_selector_failed", "Não consegui abrir o seletor - veja o Registro.", "Couldn't open the picker - see the Log.", "No se pudo abrir el selector - mira el Registro."),
    ("msg.settings_saved", "Configurações guardadas.", "Settings saved.", "Configuración guardada."),
    ("msg.state_read_failed", "Não consegui ler o estado do jogo - veja o Registro.", "Couldn't read the game's state - see the Log.", "No se pudo leer el estado del juego - mira el Registro."),
    ("msg.sync_disabled", "Sync desativado.", "Sync disabled.", "Sincronización desactivada"),
    ("msg.sync_enabled", "Sync ativado.", "Sync enabled.", "Sincronización activada."),
    ("msg.token_copied", "Token copiado.", "Token copied.", "Token copiado."),
    ("msg.waiting_phone", "Aguardando o celular enviar o save - no celular, toque em ENVIAR SAVE DO CELULAR.", "Waiting for the phone to send the save - on the phone, tap SEND PHONE SAVE.", "Esperando a que el teléfono envíe el save - en el teléfono, toca ENVIAR SAVE DEL TELÉFONO."),
    ("msg.wifi_any", "Sync em qualquer rede.", "Sync on any network.", "Sincronización en cualquier red."),
    ("msg.wifi_blocked_sync", "Fora da Wi-Fi permitida - o sync está em pausa nesta rede.", "Outside the allowed Wi-Fi - sync is paused on this network.", "Fuera de la Wi-Fi permitida - la sincronización está en pausa en esta red."),
    ("msg.wifi_only_here", "Sync só na Wi-Fi {ssid}.", "Sync only on Wi-Fi {ssid}.", "Sincronización solo en la Wi-Fi {ssid}."),
    ("msg.wifi_read_fail", "Não consegui ler a Wi-Fi atual - ligue o Wi-Fi e tente de novo.", "Couldn't read the current Wi-Fi - turn Wi-Fi on and try again.", "No se pudo leer la Wi-Fi actual - enciende el Wi-Fi e inténtalo de nuevo."),
    ("nav.home", "Início", "Home", "Inicio"),
    ("proc.warn", "⚠ Processo do jogo ainda não detetado ({names}) - confira o nome exato no Gerenciador de Tarefas (ex.: wwhd.exe). Sem o nome certo, o sync ao fechar o jogo não dispara.", "⚠ Game process not detected yet ({names}) - check the exact name in Task Manager (e.g.: wwhd.exe). With the wrong name, the sync on game close never fires.", "⚠ Proceso del juego aún no detectado ({names}) - comprueba el nombre exacto en el Administrador de tareas (ej.: wwhd.exe). Sin el nombre correcto, la sincronización al cerrar el juego no se dispara."),
    ("recomps.android_package", "Pacote Android: {value}", "Android package: {value}", "Paquete de Android: {value}"),
    ("recomps.android_save", "Save Android: {value}", "Android save: {value}", "Save de Android: {value}"),
    ("recomps.header", "Base de recomps - {verified} verificado(s), {pending} por confirmar.

", "Recomp database - {verified} verified, {pending} to confirm.

", "Base de recomps - {verified} verificado(s), {pending} por confirmar.

"),
    ("recomps.pc_save", "Save PC: {value}", "PC save: {value}", "Save de PC: {value}"),
    ("recomps.pending", "a confirmar", "to confirm", "por confirmar"),
    ("recomps.source", "Fonte: {source} - {url}", "Source: {source} - {url}", "Fuente: {source} - {url}"),
    ("recomps.title", "Base de recomps", "Recomp database", "Base de recomps"),
    ("recomps.unavailable", "Base de recomps indisponível (recomp_sync/recomps.json em falta).", "Recomp database unavailable (recomp_sync/recomps.json missing).", "Base de recomps no disponible (falta recomp_sync/recomps.json)."),
    ("recomps.verified", "Verificado", "Verified", "Verificado"),
    ("settings.autostart", "Iniciar com o Windows", "Start with Windows", "Iniciar con Windows"),
    ("settings.cancel", "Cancelar", "Cancel", "Cancelar"),
    ("settings.daily", "Sync diário às 06:00", "Daily sync at 06:00", "Sincronización diaria a las 06:00"),
    ("settings.language", "Idioma", "Language", "Idioma"),
    ("settings.language_auto", "Automático (idioma do sistema)", "Automatic (system language)", "Automático (idioma del sistema)"),
    ("settings.save", "Salvar", "Save", "Guardar"),
    ("settings.start_minimized", "Iniciar minimizado", "Start minimized", "Iniciar minimizado"),
    ("settings.appearance", "Aparência", "Appearance", "Apariencia"),
    ("settings.appearance_glass", "Vidro (Liquid Glass)", "Glass (Liquid Glass)", "Vidrio (Liquid Glass)"),
    ("settings.appearance_normal", "Normal", "Normal", "Normal"),
    ("settings.theme", "Tema", "Theme", "Tema"),
    ("settings.theme_dark", "Escuro", "Dark", "Oscuro"),
    ("settings.theme_light", "Claro", "Light", "Claro"),
    ("settings.title", "Configurações", "Settings", "Ajustes"),
    ("status.awaiting_initial", "Escolha a origem", "Choose the source", "Elegir el origen"),
    ("status.disabled", "Sync desativado", "Sync disabled", "Sincronización desactivada"),
    ("status.error", "Erro ao sincronizar", "Sync error", "Error al sincronizar"),
    ("status.never", "Nunca sincronizado", "Never synced", "Nunca sincronizado"),
    ("status.open", "Jogo aberto", "Game open", "Juego abierto"),
    ("status.pending", "Pendente", "Pending", "Pendiente"),
    ("status.synced", "Sincronizado", "Synced", "Sincronizado"),
    ("status.syncing", "A sincronizar…", "Syncing…", "Sincronizando…"),
    ("status.wifi_blocked", "Fora da Wi-Fi", "Outside allowed Wi-Fi", "Fuera de la Wi-Fi"),
    ("support.button", "Apoiar no Ko-fi", "Support on Ko-fi", "Apoyar en Ko-fi"),
    ("support.text", "O Recomp Save Sync é gratuito e feito por uma pessoa só. Se ele te ajuda, considere pagar um café para o desenvolvedor.", "Recomp Save Sync is free and made by one person. If it helps you, consider buying the developer a coffee.", "Recomp Save Sync es gratuito y está hecho por una sola persona. Si te ayuda, considera invitarle un café al desarrollador."),
    ("support.title", "Apoie o projeto", "Support the project", "Apoya el proyecto"),
    ("tray.open", "Abrir", "Open", "Abrir"),
    ("tray.quit", "Sair", "Quit", "Salir"),
    ("tray.sync_now", "Sincronizar agora", "Sync now", "Sincronizar ahora"),
    ("update.available", "Nova versão disponível: {version}", "New version available: {version}", "Nueva versión disponible: {version}"),
    ("update.checking", "A verificar atualizações…", "Checking for updates…", "Buscando actualizaciones…"),
    ("update.current", "Versão atual: {version}", "Current version: {version}", "Versión actual: {version}"),
    ("update.download_install", "Baixar e instalar", "Download and install", "Descargar e instalar"),
    ("update.downloaded", "Instalador guardado em {path} - a abrir…", "Installer saved to {path} - opening…", "Instalador guardado en {path} - abriendo…"),
    ("update.downloading", "A baixar {name}…", "Downloading {name}…", "Descargando {name}…"),
    ("update.failed", "Não consegui verificar atualizações: {error}", "Couldn't check for updates: {error}", "No se pudo comprobar si hay actualizaciones: {error}"),
    ("update.installer_open", "O instalador foi aberto - siga as instruções dele para atualizar. O app atual continua a correr até você fechar.", "The installer is open - follow its steps to update. The current app keeps running until you close it.", "El instalador se ha abierto - sigue sus instrucciones para actualizar. La app actual sigue ejecutándose hasta que la cierres."),
    ("update.later", "Depois", "Later", "Después"),
    ("update.notes", "Novidades:", "What's new:", "Novedades:"),
    ("update.title", "Atualizações", "Updates", "Actualizaciones"),
    ("update.up_to_date", "Você já tem a versão mais recente ({version}).", "You're already on the latest version ({version}).", "Ya tienes la versión más reciente ({version})."),
    ("wifi.any", "Wi-Fi: {ssid} · sync em qualquer rede", "Wi-Fi: {ssid} · sync on any network", "Wi-Fi: {ssid} · sincronización en cualquier red"),
    ("wifi.blocked", "Wi-Fi: {ssid} · fora da Wi-Fi permitida - sync em pausa", "Wi-Fi: {ssid} · outside the allowed Wi-Fi - sync paused", "Wi-Fi: {ssid} · fuera de la Wi-Fi permitida - sincronización en pausa"),
    ("wifi.body", "Fora da(s) rede(s) escolhida(s), a descoberta na rede, o sync manual e o sync diário ficam em pausa (o sync diário fica pendente e dispara quando o celular voltar à rede). Vazio = qualquer rede.", "Outside the chosen network(s), network discovery, manual sync and daily sync pause (daily sync stays pending and fires when the phone is back on the network). Empty = any network.", "Fuera de la(s) red(es) elegida(s), el descubrimiento en la red, la sincronización manual y la sincronización diaria quedan en pausa (la diaria queda pendiente y se ejecuta cuando el teléfono vuelva a la red). Vacío = cualquier red."),
    ("wifi.cancel", "Cancelar", "Cancel", "Cancelar"),
    ("wifi.current", "Wi-Fi atual: {ssid}", "Current Wi-Fi: {ssid}", "Wi-Fi actual: {ssid}"),
    ("wifi.current_unknown", "Wi-Fi atual: desconhecida (cabo, ou sem Wi-Fi)", "Current Wi-Fi: unknown (wired, or no Wi-Fi)", "Wi-Fi actual: desconocida (cable, o sin Wi-Fi)"),
    ("wifi.entry_label", "Redes permitidas (SSIDs separados por vírgula):", "Allowed networks (SSIDs, comma-separated):", "Redes permitidas (SSID, separadas por comas)"),
    ("wifi.heading", "Em que Wi-Fi o sync pode correr?", "On which Wi-Fi may sync run?", "¿En qué Wi-Fi puede ejecutarse la sincronización?"),
    ("wifi.ok", "Wi-Fi: {ssid} · rede permitida", "Wi-Fi: {ssid} · allowed network", "Wi-Fi: {ssid} · red permitida"),
    ("wifi.save", "Salvar", "Save", "Guardar"),
    ("wifi.title", "Wi-Fi permitida", "Allowed Wi-Fi", "Wi-Fi permitida"),
    ("wifi.unknown_allowed", "Wi-Fi: desconhecida (cabo?) · sync liberado", "Wi-Fi: unknown (wired?) · sync allowed", "Wi-Fi: desconocida (¿cable?) · sincronización permitida"),
    ("wifi.unknown_any", "Wi-Fi: desconhecida · sync em qualquer rede", "Wi-Fi: unknown · sync on any network", "Wi-Fi: desconocida · sincronización en cualquier red"),
    ("wifi.use_current", "Usar a Wi-Fi atual", "Use the current Wi-Fi", "Usar la red Wi-Fi actual"),
    ("nav.my_games", "Meus jogos", "My games", "Mis juegos"),
    ("nav.choose_game", "Escolher jogo", "Choose game", "Elegir juego"),
    ("nav.connection", "Ligação", "Connection", "Conexión"),
    ("nav.log", "Registro", "Log", "Registro"),
    ("nav.settings", "Ajustes", "Settings", "Ajustes"),
    ("app.subtitle_home", "Seus saves do PC para o celular, sem nuvem", "Your PC saves to your phone, no cloud", "Tus saves del PC al teléfono, sin nube"),
    ("conn.pc_connected", "PC conectado", "PC connected", "PC conectado"),
    ("theme.light", "Claro", "Light", "Claro"),
    ("theme.dark", "Escuro", "Dark", "Oscuro"),
    ("theme.oled", "OLED", "OLED", "OLED"),
    ("seal.up_to_date", "Em dia", "Up to date", "Al día"),
    ("seal.waiting", "Aguardando", "Waiting", "Esperando"),
    ("home.stat_last_sync", "Último sync", "Last sync", "Última sincronización"),
    ("home.last_sync_today", "hoje, {hour}", "today, {hour}", "hoy, {hour}"),
    ("home.last_sync_yesterday", "ontem, {hour}", "yesterday, {hour}", "ayer, {hour}"),
    ("home.last_sync_date", "{date}, {hour}", "{date}, {hour}", "{date}, {hour}"),
    ("home.stat_active_games", "Jogos ativos", "Active games", "Juegos activos"),
    ("home.stat_catalog", "Catálogo", "Catalog", "Catálogo"),
    ("home.stat_catalog_value", "{count} ports", "{count} ports", "{count} ports"),
    ("home.stat_catalog_note", "Ports de jogos recompilados", "Recompiled game ports", "Ports de juegos recompilados"),
    ("home.stat_backup", "Backup antes de gravar", "Backup before writing", "Copia antes de guardar"),
    ("home.stat_backup_value", "Sempre", "Always", "Siempre"),
    ("home.stat_backup_note", "Antes de sobrescrever qualquer save", "Before overwriting any save", "Antes de sobrescribir cualquier save"),
    ("home.note", "Rede local, sem nuvem, sem root. Nunca sincroniza com o jogo aberto.", "Local network, no cloud, no root. It never syncs while the game is open.", "Red local, sin nube, sin root. Nunca sincroniza con el juego abierto."),
    ("home.all_good", "Tudo em dia", "All up to date", "Todo al día"),
    ("home.all_good_body", "PC e celular com os mesmos saves.", "PC and phone with the same saves.", "PC y teléfono con los mismos saves."),
    ("home.recent_activity", "Atividade recente", "Recent activity", "Actividad reciente"),
    ("home.recent_empty", "Nenhuma sincronização ainda.", "No sync yet.", "Ninguna sincronización aún."),
    ("demo.exit", "Sair da demonstração", "Exit demo", "Salir de la demo"),
    ("demo.preview_note", "Prévia com dados de exemplo - o cartão real lê o Service.", "Preview with sample data - the real card reads the Service.", "Vista previa con datos de ejemplo - la tarjeta real lee el Service."),
    ("tray.failed", "A bandeja não foi criada. Fechar a janela fecha o app nesta sessão.", "The tray icon could not be created. Closing the window quits the app in this session.", "No se pudo crear el icono de la bandeja. Cerrar la ventana cierra la app en esta sesión."),
    ("update.retry", "Tentar de novo", "Try again", "Intentar de nuevo"),
    ("update.progress", "Baixando {percent}% ({done} de {total})", "Downloading {percent}% ({done} of {total})", "Descargando {percent}% ({done} de {total})"),
    ("update.size_mismatch", "O instalador baixado tem tamanho diferente do esperado. Tente de novo.", "The downloaded installer has a different size than expected. Try again.", "El instalador descargado tiene un tamaño distinto del esperado. Inténtalo de nuevo."),
    ("update.open_failed", "Não consegui abrir o instalador. Ele ficou guardado em {path}.", "Couldn't open the installer. It was saved to {path}.", "No se pudo abrir el instalador. Quedó guardado en {path}."),
    ("conn.pairing_title", "Pareamento", "Pairing", "Emparejamiento"),
    ("conn.pairing_body", "No celular, abra o Recomp Save Sync na mesma Wi-Fi e copie o token abaixo para a tela de ligação. Sem conta e sem nuvem: só a rede local.", "On your phone, open Recomp Save Sync on the same Wi-Fi and copy the token below into the connection screen. No account and no cloud: local network only.", "En el teléfono, abre Recomp Save Sync en la misma Wi-Fi y copia el token de abajo en la pantalla de conexión. Sin cuenta y sin nube: solo la red local."),
    ("conn.token", "Token: {token}", "Token: {token}", "Token: {token}"),
    ("home.sync_all", "Sincronizar todos", "Sync all", "Sincronizar todos"),
    ("log.empty", "(sem registros ainda)", "(no log entries yet)", "(aún no hay registros)"),
    ("backups.row", "{when}  ·  {count} arquivo(s)  ·  {size}", "{when}  ·  {count} file(s)  ·  {size}", "{when}  ·  {count} archivo(s)  ·  {size}"),
    ("state.game_open_wait", "O jogo está aberto - o sync espera ele fechar.", "The game is open - sync waits for it to close.", "El juego está abierto - la sincronización espera a que se cierre."),
    ("state.game_closed_sending", "Jogo fechado - a enviar o save...", "Game closed - sending the save...", "Juego cerrado - enviando el save..."),
    ("state.game_open_deferred", "Jogo aberto - sync adiado para quando fechar.", "Game open - sync deferred until it closes.", "Juego abierto - sincronización aplazada hasta que se cierre."),
    ("state.choose_initial_source", "Escolha de qual aparelho vem o save do primeiro sync.", "Choose which device the first sync save comes from.", "Elige de qué dispositivo viene el save de la primera sincronización."),
    ("state.waiting_pc_initial", "Aguardando o save do PC para o primeiro sync.", "Waiting for the PC save for the first sync.", "Esperando el save del PC para la primera sincronización."),
    ("state.waiting_phone_initial", "Aguardando o save do celular para o primeiro sync.", "Waiting for the phone save for the first sync.", "Esperando el save del teléfono para la primera sincronización."),
    ("msg.config_save_failed", "Não consegui gravar a configuração em {path} - verifique as permissões: {error}", "Couldn't save the settings to {path} - check permissions: {error}", "No se pudo guardar la configuración en {path} - comprueba los permisos: {error}"),
    ("msg.game_not_configured", "jogo não configurado", "game not configured", "juego no configurado"),
    ("msg.game_services_not_started", "serviços do jogo não arrancaram", "game services did not start", "los servicios del juego no arrancaron"),
    ("cli.usage_title", "Uso:", "Usage:", "Uso:"),
    ("cli.usage_ui", "recomp-sync                  abre a UI (GPUI)", "recomp-sync                  opens the UI (GPUI)", "recomp-sync                  abre la UI (GPUI)"),
    ("cli.usage_service", "recomp-sync --service        só o serviço, sem janela", "recomp-sync --service        service only, no window", "recomp-sync --service        solo el servicio, sin ventana"),
    ("cli.usage_tray", "recomp-sync --tray           UI escondida na bandeja", "recomp-sync --tray           UI hidden in the tray", "recomp-sync --tray           UI oculta en la bandeja"),
    ("cli.usage_demo", "recomp-sync --demo           UI com cartão de exemplo", "recomp-sync --demo           UI with a sample card", "recomp-sync --demo           UI con tarjeta de ejemplo"),
    ("cli.usage_sync_now", "recomp-sync --sync-now [jogo]  sync manual e sai", "recomp-sync --sync-now [game]  manual sync and exit", "recomp-sync --sync-now [juego]  sincronización manual y salir"),
    ("cli.usage_config", "recomp-sync --config <caminho> usa outra config.json", "recomp-sync --config <path> uses another config.json", "recomp-sync --config <ruta> usa otro config.json"),
    ("cli.usage_check_update", "recomp-sync --check-update   verifica se há versão nova", "recomp-sync --check-update   checks for a new version", "recomp-sync --check-update   comprueba si hay una versión nueva"),
    ("cli.usage_version", "recomp-sync --version        mostra a versão", "recomp-sync --version        shows the version", "recomp-sync --version        muestra la versión"),
    ("cli.config_needs_path", "--config precisa de um caminho", "--config needs a path", "--config necesita una ruta"),
    ("cli.unknown_arg", "argumento desconhecido: {arg}", "unknown argument: {arg}", "argumento desconocido: {arg}"),
    ("cli.update_available", "Atualização disponível: {version} ({tag}) - {url}", "Update available: {version} ({tag}) - {url}", "Actualización disponible: {version} ({tag}) - {url}"),
    ("cli.up_to_date", "Já está na versão mais recente ({version}).", "Already on the latest version ({version}).", "Ya estás en la versión más reciente ({version})."),
    ("cli.update_check_failed", "Não consegui verificar atualizações: {error}", "Couldn't check for updates: {error}", "No se pudo comprobar si hay actualizaciones: {error}"),
    ("cli.already_running", "[app] já há uma instância a correr - a sair.", "[app] an instance is already running - exiting.", "[app] ya hay una instancia en ejecución - saliendo."),
    ("cli.ui_open_failed", "[app] não consegui abrir a UI: {error} - a correr só o serviço.", "[app] couldn't open the UI: {error} - running the service only.", "[app] no se pudo abrir la UI: {error} - ejecutando solo el servicio."),
    ("cli.ui_windows_only", "[app] UI só no Windows - a correr só o serviço.", "[app] UI is Windows only - running the service only.", "[app] la UI es solo para Windows - ejecutando solo el servicio."),
    ("cli.running", "[app] recomp-sync {version} a correr - Ctrl-C para sair.", "[app] recomp-sync {version} running - Ctrl-C to exit.", "[app] recomp-sync {version} en ejecución - Ctrl-C para salir."),
    ("update.error_github_http", "GitHub respondeu HTTP {code}", "GitHub replied HTTP {code}", "GitHub respondió HTTP {code}"),
    ("update.error_no_connection", "sem ligação ao GitHub: {error}", "no connection to GitHub: {error}", "sin conexión con GitHub: {error}"),
    ("update.error_read_response", "não consegui ler a resposta do GitHub: {error}", "couldn't read the GitHub response: {error}", "no se pudo leer la respuesta de GitHub: {error}"),
    ("update.error_no_installer", "a versão {version} não traz instalador Windows (.exe)", "version {version} has no Windows installer (.exe)", "la versión {version} no trae instalador de Windows (.exe)"),
    ("update.error_create_download_folder", "não consegui criar a pasta de download: {error}", "couldn't create the download folder: {error}", "no se pudo crear la carpeta de descarga: {error}"),
    ("update.error_download_installer", "não consegui baixar o instalador: {error}", "couldn't download the installer: {error}", "no se pudo descargar el instalador: {error}"),
    ("update.error_write_installer", "não consegui escrever o instalador: {error}", "couldn't write the installer: {error}", "no se pudo escribir el instalador: {error}"),
    ("update.error_save_installer", "não consegui guardar o instalador: {error}", "couldn't save the installer: {error}", "no se pudo guardar el instalador: {error}"),
];

fn primary_from_locale_name(name: Option<&str>) -> Option<&'static str> {
    // `'pt_BR'` -> `'pt'`; `'en-US'` -> `'en'`; sem suporte -> `None`.
    let name = name?;
    let code = name.replace('-', "_").split('_').next()?.to_lowercase();
    match code.as_str() {
        "pt" => Some("pt"),
        "en" => Some("en"),
        "es" => Some("es"),
        _ => None,
    }
}

/// Idioma do sistema (`"pt"`, `"en"` ou `"es"`; resto -> português).
///
/// Port de `detect_system_language()`: o Python lê `locale.getlocale()`
/// e as variáveis de ambiente (LANGUAGE, LC_ALL, LC_MESSAGES, LANG).
/// Em Rust, sem o `locale` do Python, lêem-se as variáveis de ambiente
/// (que no Windows são preenchidas a partir do locale do sistema) e
/// cai-se para português. Ver pendente no README: deteção via API do
/// Windows (GetUserDefaultUILanguage) como refinamento futuro.
pub fn detect_system_language() -> &'static str {
    // No Windows, a língua da interface do sistema vem da API,
    // porque as variáveis de ambiente de locale costumam não
    // existir e o automático caía sempre para português.
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        match lang_id & 0x3ff {
            0x16 => return "pt",
            0x09 => return "en",
            0x0a => return "es",
            _ => {}
        }
    }
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(code) = primary_from_locale_name(Some(&val)) {
                return code;
            }
        }
    }
    DEFAULT_LANGUAGE
}

/// Normaliza o valor de config.json (`"language"`) para `"pt" | "en" | "es"`.
/// `"auto"` (ou vazio/em falta) = seguir o sistema; código conhecido =
/// ele próprio; qualquer outra coisa = português.
pub fn resolve_language(value: Option<&str>) -> &'static str {
    let value = match value {
        None => return detect_system_language(),
        Some(v) => v.trim().to_lowercase(),
    };
    if value.is_empty() || value == AUTO {
        return detect_system_language();
    }
    match value.as_str() {
        "pt" => "pt",
        "en" => "en",
        "es" => "es",
        _ => DEFAULT_LANGUAGE,
    }
}

/// `[(código, nome)]` na ordem de apresentação nas Configurações.
pub fn available_languages() -> Vec<(&'static str, &'static str)> {
    SUPPORTED_LANGUAGES.to_vec()
}

/// Tradutor: guarda a escolha (`"auto" | "pt" | "en" | "es"`) e resolve-a.
#[derive(Clone)]
pub struct Translator {
    /// Escolha guardada (tal como está na config).
    pub config_value: String,
    /// Língua efetiva (`"pt"`, `"en"` ou `"es"`).
    pub lang: &'static str,
}

impl Translator {
    pub fn new(config_value: Option<&str>) -> Self {
        let mut tr = Translator {
            config_value: config_value.unwrap_or(AUTO).to_string(),
            lang: DEFAULT_LANGUAGE,
        };
        tr.set_language(config_value);
        tr
    }

    /// Guarda a escolha e resolve-a. Valores desconhecidos caem para
    /// português, mas a escolha guardada é a que o utilizador fez.
    /// Devolve a língua efetiva.
    pub fn set_language(&mut self, value: Option<&str>) -> &'static str {
        self.config_value = value.unwrap_or(AUTO).to_string();
        self.lang = resolve_language(Some(&self.config_value));
        self.lang
    }

    /// Texto de `key` na língua efetiva, com substituição simples de
    /// `{nome}` (o Python usa `str.format(**kwargs)`; aqui os
    /// argumentos chegam como pares `("nome", "valor")`). Sem a chave,
    /// devolve a própria chave; sem o texto na língua, cai para o PT.
    pub fn t(&self, key: &str, args: &[(&str, &str)]) -> String {
        let entry = STRINGS.iter().find(|(k, _, _, _)| *k == key);
        let Some((_, pt, en, es)) = entry else {
            return key.to_string();
        };
        let text = match self.lang {
            "en" => *en,
            "es" => *es,
            _ => *pt,
        };
        let text = if text.is_empty() { *pt } else { text };
        let mut out = text.to_string();
        for (name, value) in args {
            out = out.replace(&format!("{{{name}}}"), value);
        }
        out
    }

    /// `t()` sem argumentos.
    pub fn tr(&self, key: &str) -> String {
        self.t(key, &[])
    }
}

/// Atalho: `Translator` já resolvido a partir do valor da config.
pub fn get_translator(config_value: Option<&str>) -> Translator {
    Translator::new(config_value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn chaves_unicas_e_tres_idiomas_completos() {
        let mut seen = HashSet::new();
        for (key, pt, en, es) in STRINGS {
            assert!(seen.insert(*key), "chave duplicada: {key}");
            assert!(!pt.is_empty() && !en.is_empty() && !es.is_empty(), "{key}");
            let placeholders = |text: &str| {
                let mut out: Vec<String> = text
                    .split('{')
                    .skip(1)
                    .filter_map(|part| part.split('}').next().map(str::to_string))
                    .collect();
                out.sort_unstable();
                out
            };
            assert_eq!(placeholders(pt), placeholders(en), "{key} pt/en");
            assert_eq!(placeholders(pt), placeholders(es), "{key} pt/es");
            assert!(
                !pt.contains('\u{2014}') && !en.contains('\u{2014}') && !es.contains('\u{2014}'),
                "{key} travessao"
            );
        }
        assert!(STRINGS.len() >= 270);
    }
}
