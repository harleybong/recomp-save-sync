package com.recompsavesync.sync

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import androidx.core.app.NotificationCompat
import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuShell
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit
import com.recompsavesync.ui.MainActivity

/** Serviço em primeiro plano — os 3 gatilhos de sync (correção do Harley,
 *  2026-12-05), para TODOS os jogos ativados. Regra de ouro: NUNCA
 *  sincronizar enquanto o jogo estiver aberto/rodando, e NUNCA
 *  sincronizar ao abrir o nosso app.
 *
 *  Gatilho 1 — jogo FECHOU (principal):
 *    Usa UsageStats (o usuário concede "Acesso de uso" uma vez). Quando
 *    um jogo sai do primeiro plano, espera 5 s (o jogo pode ainda estar
 *    escrevendo o save) e sincroniza esse jogo.
 *    Quando o jogo ABRE, NÃO faz nada — o save certo já está na pasta,
 *    porque a última sincronização aconteceu no fecho anterior ou
 *    quando os aparelhos se encontraram na rede.
 *
 *  Gatilho 2 — arquivo novo/alterado na pasta do save:
 *    A cada poll verifica a pasta de cada jogo ativado via Shizuku
 *    (`stat`: nome/tamanho/mtime). Se algo mudou e o jogo NÃO está em
 *    primeiro plano, espera a mudança ficar estável por 2 polls seguidos
 *    (~60 s, debounce — não copia um save no meio da escrita) e então
 *    sincroniza esse jogo.
 *
 *  Gatilho 3 — aparelhos se reconheceram na rede:
 *    Descoberta UDP na LAN, com backoff (1.0.1): a cada 5 min até
 *    encontrar o PC; sem PC, o intervalo dobra até 30 min; com o
 *    PC encontrado, volta a procurar só daqui a 30 min. Se o PC
 *    aparecer e nenhum jogo ativado estiver em primeiro plano,
 *    sincroniza todos os jogos ativados — é assim que o save mais
 *    novo chega antes de abrir o jogo. Se o sync diário das 06:00
 *    ficou pendente, este sync cobre-o (sem um segundo sync).
 *
 *  Modo "só o PC dispara" (1.1.3): com ele ligado, este serviço
 *  nem arranca (ver onCreate) — o sync fica por conta da visita
 *  periódica ao PC (DiscoveryWorker), no intervalo escolhido nas
 *  Configurações. É o modo de economia de bateria.
 *
 *  Hibernação por Wi-Fi (1.1.4): fora da Wi-Fi permitida o serviço
 *  não faz mais nada — nem UsageStats, nem leitura de saves via
 *  Shizuku, nem descoberta UDP. O poll passa a acordar só de 15 em
 *  15 min para ler o SSID (barato) e, quando a rede voltar a ser
 *  permitida, o checkAll seguinte corre completo: o fecho do jogo
 *  não se perde (foregroundByGame/snapshots ficam intactos durante
 *  a hibernação) e a mudança no save é apanhada pelo gatilho 2.
 *  O Shizuku só é ligado quando a Wi-Fi é permitida.
 *
 *  Correção (1.1.5): o portão de Wi-Fi NUNCA pode fechar o app.
 *  O serviço vive no mesmo processo da tela principal — um erro
 *  sem tratamento aqui (por exemplo, ao ler a rede) mata o
 *  processo inteiro e o app fecha ao abrir, sem o utilizador
 *  conseguir sequer chegar às Configurações para mudar as redes
 *  permitidas. Por isso o portão é fail-open: se a leitura da
 *  rede falhar, o monitoramento corre normal. E, hibernado, a
 *  notificação diz "Pausado" e abre o app ao tocar — a tela
 *  principal abre sempre, com ou sem Wi-Fi permitida.
 *
 *  Limitação conhecida: o UsageStats só registra o app em primeiro plano;
 *  se o Android matar este serviço, o sync automático para até o nosso
 *  app voltar a abrir. Nesse caso o botão manual "Sincronizar agora"
 *  continua funcionando (ele também recusa se o jogo estiver aberto).
 */
class GameMonitorService : Service() {

    private val handler = Handler(Looper.getMainLooper())
    // Poll fora da thread principal (otimizacao 15): uma thread so,
    // estado por jogo serializado nela; disparo de sync mantem as
    // travas atuais.
    private val pollExecutor: ScheduledExecutorService =
        Executors.newSingleThreadScheduledExecutor { r ->
            Thread(r, "recomp-poll").apply { isDaemon = true }
        }
    private var lastSyncMs = 0L
    private var lastDiscoverySyncMs = 0L
    /** Backoff da descoberta (1.0.1): intervalo atual entre
     *  broadcasts UDP — começa nos 5 min, dobra sem PC e fica nos
     *  30 min com o PC encontrado. Escrito na thread de descoberta,
     *  lido na thread principal. */
    @Volatile
    private var discoveryIntervalMs = DISCOVERY_MS
    /** Backoff do poll (1.0.1): polls seguidos sem nada acontecer. */
    private var quietPolls = 0
    /** O último poll viu atividade (jogo aberto/fechou, save a
     *  mudar, sync disparado)? Sem atividade, o intervalo dobra. */
    private var checkActive = false
    /** Transição do portão de Wi-Fi já registada? (uma linha ao
     *  bloquear e uma ao retomar, não uma por poll.) */
    private var wifiBlockedLogged = false
    /** Hibernação por Wi-Fi (1.1.4): fora da Wi-Fi permitida o
     *  poll só lê o SSID — sem UsageStats, Shizuku ou rede. */
    private var wifiHibernate = false
    /** Shizuku já ligado nesta vida do serviço? (1.1.4: a ligação
     *  é adiada até a Wi-Fi ser permitida.) */
    private var shizukuBound = false
    /** Notificação de "Pausado" já mostrada? (1.1.5: só se
     *  atualiza a notificação na transição, não a cada poll.) */
    private var wifiPausedNotified = false

    /** Estado por jogo: estava em primeiro plano? snapshot? mudança desde? */
    private val foregroundByGame = mutableMapOf<String, Boolean>()
    private val snapshotByGame = mutableMapOf<String, Map<String, Pair<Long, Long>>>()
    private val changedSinceByGame = mutableMapOf<String, Long?>()
    /** Última tentativa de envio automático do sync inicial (por jogo):
     *  o auto-envio não corre a cada poll de 30 s — no máximo de 2 em 2 min. */
    private val lastAutoInitialMs = mutableMapOf<String, Long>()
    /** Última leitura do marcador do servidor para jogos por escolher. */
    private val lastMarkerRefreshMs = mutableMapOf<String, Long>()

    private val poll = object : Runnable {
        override fun run() {
            try {
                checkAll()
            } catch (_: Exception) {
            }
            // Backoff do poll (1.0.1): quando nada acontece — nenhum
            // jogo aberto, nenhum save a mudar, nenhum sync a correr
            // — o intervalo dobra (30 s → 60 s → 120 s, teto) para
            // poupar bateria e chamadas ao Shizuku. Qualquer
            // atividade repõe os 30 s. Teto de 120 s: a janela de
            // eventos do UsageStats é de 5 min, por isso o fecho do
            // jogo continua a ser detetado no poll seguinte.
            // Hibernação por Wi-Fi (1.1.4): fora da rede permitida
            // o poll só acorda de 15 em 15 min para ler o SSID —
            // sem UsageStats, Shizuku ou broadcast. Quando a rede
            // voltar, o checkAll seguinte corre completo.
            val delay = if (wifiHibernate) {
                quietPolls = 0
                WIFI_BLOCKED_POLL_MS
            } else if (checkActive) {
                quietPolls = 0
                POLL_MS
            } else {
                quietPolls++
                minOf(POLL_MS * (1L shl minOf(quietPolls, 2)), MAX_POLL_MS)
            }
            pollExecutor.schedule(this, delay, TimeUnit.MILLISECONDS)
        }
    }

    override fun onCreate() {
        super.onCreate()
        // Modo "só o PC dispara" (1.1.3): o monitoramento contínuo
        // está desligado — o sync corre na visita periódica ao PC
        // (DiscoveryWorker). Se o serviço arrancar na mesma (abertura
        // do app, boot), para-se logo, sem ligar o poll nem a
        // notificação — é isto que poupa a bateria.
        // Correção (1.1.6): NUNCA parar antes do startForeground().
        // Um serviço arrancado por startForegroundService() TEM de
        // chamar startForeground() — parar antes dá
        // ForegroundServiceDidNotStartInTimeException e mata o app
        // inteiro (mesmo processo da tela). Foi o crash da 1.1.3/
        // 1.1.4 com o modo só-PC ligado (ver crash-log 07/12
        // 14:41:57). Por isso a notificação liga-se primeiro e só
        // depois se para. A MainActivity e o BootReceiver também já
        // nem arrancam o serviço com o modo ligado. O modo só manual
        // (1.1.9) segue a mesma regra.
        if (DiscoveryScheduler.isPcTriggerMode(this) ||
            DiscoveryScheduler.isManualOnlyMode(this)) {
            try {
                createChannel()
                startForeground(NOTIF_ID,
                    notification(if (DiscoveryScheduler.isManualOnlyMode(this))
                        LocaleHelper.wrap(this).getString(R.string.notif_manual_only)
                    else LocaleHelper.wrap(this).getString(R.string.notif_pc_triggers)))
            } catch (_: Exception) {
            }
            stopSelf()
            return
        }
        // Se o foreground service não arrancar (Android 14+/One UI
        // pode recusar, ou a notificação falhar), o serviço morre
        // sozinho em vez de derrubar o processo inteiro do app —
        // na 0.1.0, um erro aqui matava o app antes da UI aparecer.
        try {
            createChannel()
            startForeground(NOTIF_ID, notification(LocaleHelper.wrap(this).getString(R.string.notif_watching)))
        } catch (e: Exception) {
            try {
                LogStore.log("Serviço em 2º plano falhou ao iniciar: ${e.message}")
            } catch (_: Exception) {
            }
            stopSelf()
            return
        }
        // Hibernação por Wi-Fi (1.1.4, correção 1.1.5): fora da rede
        // permitida o Shizuku nem é ligado — a ligação fica para o
        // primeiro checkAll com Wi-Fi permitida (ver checkAll).
        // Isto NUNCA pode derrubar o serviço (e com ele o app
        // inteiro, no mesmo processo): qualquer erro na leitura da
        // rede abre o portão (fail-open) e o monitoramento corre
        // normal, para o utilizador conseguir sempre abrir o app
        // e mudar as redes permitidas nas Configurações.
        try {
            if (wifiAllowed()) {
                try {
                    ShizukuShell.bindAsync() // liga o UserService cedo
                    shizukuBound = true
                } catch (_: Exception) {
                }
            } else {
                wifiHibernate = true
                LogStore.log("Fora da Wi-Fi permitida — monitoramento "
                    + "hibernado (só verifica a rede de 15 em 15 min).")
                updatePausedNotification()
            }
        } catch (_: Exception) {
            wifiHibernate = false
            try {
                ShizukuShell.bindAsync()
                shizukuBound = true
            } catch (_: Exception) {
            }
        }
        // Migração 0.1.6 (ver MainActivity.onCreate): o serviço
        // também pode ser o primeiro a correr depois da atualização.
        try {
            GameProfiles.migrateWrongAndroidPaths(MainActivity.prefs(this))
        } catch (_: Exception) {
        }
        // O bind do Shizuku regista cada passo no Registro (ver
        // ShizukuShell.logger) — tal como na MainActivity.
        ShizukuShell.logger = { LogStore.log(it) }
        pollExecutor.execute(poll)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        pollExecutor.shutdownNow()
        handler.removeCallbacks(poll)
        ShizukuShell.shutdown()
        super.onDestroy()
    }

    private fun createChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                CHANNEL, "Save Sync", NotificationManager.IMPORTANCE_LOW,
            )
            getSystemService(NotificationManager::class.java)
                ?.createNotificationChannel(ch)
        }
    }

    private fun notification(text: String): Notification {
        // (1.1.5) Tocar na notificação abre sempre o app — mesmo
        // hibernado, o utilizador chega às Configurações para mudar
        // as redes permitidas.
        val openApp = try {
            PendingIntent.getActivity(
                this, 0,
                Intent(this, MainActivity::class.java),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        } catch (_: Exception) {
            null
        }
        val builder = NotificationCompat.Builder(this, CHANNEL)
            .setContentTitle(LocaleHelper.wrap(this).getString(R.string.notif_title))
            .setContentText(text)
            .setSmallIcon(android.R.drawable.ic_menu_save)
            .setOngoing(true)
        if (openApp != null) builder.setContentIntent(openApp)
        return builder.build()
    }

    /** Notificação de "Pausado" (1.1.5): só na transição para
     *  hibernado — tocar abre o app. Nunca lança exceção. */
    private fun updatePausedNotification() {
        if (wifiPausedNotified) return
        wifiPausedNotified = true
        try {
            getSystemService(NotificationManager::class.java)
                ?.notify(NOTIF_ID,
                    notification(LocaleHelper.wrap(this).getString(R.string.notif_paused_wifi)))
        } catch (_: Exception) {
        }
    }

    /** Volta a notificação normal ao retomar a Wi-Fi (1.1.5). */
    private fun updateResumedNotification() {
        if (!wifiPausedNotified) return
        wifiPausedNotified = false
        try {
            getSystemService(NotificationManager::class.java)
                ?.notify(NOTIF_ID, notification(LocaleHelper.wrap(this).getString(R.string.notif_watching)))
        } catch (_: Exception) {
        }
    }

    private fun games(): List<GameProfile> =
        GameProfiles.enabled(MainActivity.prefs(this))

    private fun foregroundPackage(only: Set<String>? = null): String? {
        // Pacote em primeiro plano AGORA: último evento
        // MOVE_TO_FOREGROUND / MOVE_TO_BACKGROUND nos últimos 5 min.
        // (Antes: maior lastTimeUsed em 60 s — o jogo continuava
        // "em primeiro plano" até 60 s depois de fechado, e o sync
        // ficava adiado sem motivo. Ver MainActivity.isGameForeground.)
        // Leveza (1.1.0): lógica partilhada em ForegroundCheck.
        return ForegroundCheck.foregroundPackages(this, only).firstOrNull()
    }

    /** Wi-Fi permitida? Regista a transição (uma linha ao bloquear
     *  e uma ao retomar), não uma linha a cada poll. UNKNOWN (não se
     *  conseguiu ler a rede) bloqueia como fora da rede permitida. */
    private fun wifiAllowed(): Boolean {
        val status = WifiGate.status(this)
        val allowed = status == WifiGate.Status.ALLOWED
        if (!allowed && !wifiBlockedLogged) {
            wifiBlockedLogged = true
            LogStore.log(
                if (status == WifiGate.Status.NOT_ALLOWED)
                    "Fora da Wi-Fi permitida — sync automático e "
                    + "descoberta pausados."
                else
                    "Não foi possível ler a rede Wi-Fi (falta a "
                    + "permissão de localização?) — sync automático "
                    + "pausado.",
            )
        } else if (allowed && wifiBlockedLogged) {
            wifiBlockedLogged = false
            LogStore.log("Wi-Fi permitida — sync automático retomado.")
        }
        return allowed
    }

    private fun checkAll() {
        checkActive = false
        // Hibernação por Wi-Fi (1.1.4): fora da Wi-Fi permitida
        // não se faz NADA — nem UsageStats, nem leitura de saves
        // via Shizuku, nem descoberta. Só o SSID é lido (em
        // wifiAllowed) e o poll volta daqui a 15 min. O estado por
        // jogo fica intacto, por isso nada se perde: ao voltar a
        // rede, o fecho do jogo e a mudança no save são apanhados
        // nos gatilhos 1 e 2 do checkAll seguinte.
        // (1.1.5) Fail-open: se a leitura da rede falhar, o portão
        // abre-se em vez de hibernar para sempre — o portão nunca
        // pode fechar o app nem impedir as Configurações.
        val wifiOk = try { wifiAllowed() } catch (_: Exception) { true }
        if (!wifiOk) {
            wifiHibernate = true
            updatePausedNotification()
            return
        }
        wifiHibernate = false
        updateResumedNotification()
        if (!shizukuBound) {
            try {
                ShizukuShell.bindAsync()
                shizukuBound = true
            } catch (_: Exception) {
            }
        }
        val enabled = games()
        if (enabled.isEmpty()) return
        val now = System.currentTimeMillis()
        val top = try {
            foregroundPackage(enabled.map { it.androidPackage }.toSet())
        } catch (_: Exception) { null }
        // stat em lote (otimizacao 14): um comando para todos os
        // jogos que vao passar pelo gatilho de arquivo alterado.
        val batchSnapshots: Map<String, List<Triple<String, Long, Long>>> =
            if (ShizukuShell.isRunning() && ShizukuShell.hasPermission()) {
                try {
                    ShizukuShell.listFilesBatch(
                        enabled.map { it.androidSavePath }.filter { it.isNotBlank() })
                } catch (_: Exception) { emptyMap() }
            } else emptyMap()

        for (game in enabled) {
            // Sync inicial por fazer: os gatilhos automáticos não
            // sincronizam este jogo — esperam a escolha da origem.
            // (Só o estado local aqui: a rede é lida no triggerSync,
            // que já corre numa thread, e na MainActivity ao abrir.)
            // Exceção: a escolha pode ter sido feita no PC — o
            // marcador do servidor é lido (numa thread, no máximo
            // de 1 em 1 min) para este lado aprender a escolha sem
            // o utilizador abrir o app. Fora da Wi-Fi permitida nem
            // essa leitura sai (é tráfego de rede).
            val initial = InitialSync.localStatus(this, game.gameId)
            if (initial.state == InitialSync.PENDING) {
                if (now - (lastMarkerRefreshMs[game.gameId] ?: 0L) > 60_000L
                    && wifiOk
                ) {
                    lastMarkerRefreshMs[game.gameId] = now
                    Thread {
                        try {
                            val remote = InitialSync.refreshFromServer(
                                this, game.gameId)
                            if (remote?.state == InitialSync.AWAITING &&
                                remote.source == InitialSync.SOURCE_ANDROID
                            ) {
                                triggerSync(game,
                                    "sync inicial — origem celular")
                            }
                        } catch (_: Exception) {
                        }
                    }.start()
                }
                continue
            }
            // Origem celular: este lado TEM de enviar o save — não
            // espera pelo fecho do jogo nem pela descoberta na rede
            // (que só corre de 5 em 5 min). O envio arranca sozinho
            // no primeiro poll, com o jogo fechado e o Shizuku ativo.
            if (initial.state == InitialSync.AWAITING &&
                initial.source == InitialSync.SOURCE_ANDROID &&
                now - (lastAutoInitialMs[game.gameId] ?: 0L) > 120_000L
            ) {
                // Fora da Wi-Fi permitida, nem o envio inicial sai
                // (o triggerSync também recusa, mas sem esta guarda
                // o Registro dizia "a enviar" sem enviar nada).
                if (!wifiOk) continue
                // Trava partilhada (0.1.6): se o sync manual já está
                // a correr, o serviço não arranca outro por cima nem
                // repõe o estado "syncing".
                if (SyncInProgress.isRunning(game.gameId)) continue
                lastAutoInitialMs[game.gameId] = now
                checkActive = true
                LogStore.log("${game.name}: origem celular — a enviar "
                    + "o save automaticamente (sync inicial).")
                triggerSync(game, "sync inicial — origem celular")
                continue
            }
            val isForeground = top == game.androidPackage
            val wasForeground = foregroundByGame[game.gameId] == true
            if (isForeground) {
                checkActive = true
                foregroundByGame[game.gameId] = true
                changedSinceByGame[game.gameId] = null // jogo aberto: sem sync
            } else if (wasForeground) {
                // Gatilho 1 — jogo FECHOU.
                checkActive = true
                foregroundByGame[game.gameId] = false
                pollExecutor.schedule({ triggerSync(game, "jogo fechou") }, 5, TimeUnit.SECONDS)
            } else if (!isForeground) {
                // Gatilho 2 — arquivo novo/alterado na pasta do save.
                checkSaveChanged(game, now, batchSnapshots[game.androidSavePath])
            }
        }

        // Gatilho 3 — descoberta na rede, com backoff (1.0.1): sem
        // broadcast contínuo. PC encontrado → volta a procurar só
        // daqui a 30 min (o IP já está guardado); sem PC, o
        // intervalo dobra (5 → 10 → 20 → 30 min, teto). Fora da
        // Wi-Fi permitida nem o broadcast sai.
        if (now - lastDiscoverySyncMs > discoveryIntervalMs) {
            lastDiscoverySyncMs = now
            if (!wifiOk) return
            checkActive = true
            Thread {
                try {
                    val found = SyncClient.discover()
                    if (found.isEmpty()) {
                        discoveryIntervalMs =
                            minOf(discoveryIntervalMs * 2, MAX_DISCOVERY_MS)
                        return@Thread
                    }
                    discoveryIntervalMs = MAX_DISCOVERY_MS
                    val topNow = try { foregroundPackage() } catch (_: Exception) { null }
                    if (enabled.any { it.androidPackage == topNow }) return@Thread
                    val host = found[0].getString("host")
                    MainActivity.prefs(this).edit().putString("pc_ip", host).apply()
                    // Sync diário perdido (1.0.1): se as 06:00
                    // passaram sem sync, este sync normal de
                    // descoberta É a recuperação — não há um segundo
                    // sync; a pendência só limpa se ao menos um
                    // sync arrancar de facto.
                    val hadPendingDaily = DailySyncScheduler.isDailyPending(this)
                    var started = false
                    // Leveza (1.1.0): reutiliza a lista já lida no
                    // checkAll — antes lia-se tudo de novo das
                    // SharedPreferences (parse do JSON) dentro da thread.
                    for (game in enabled) {
                        if (triggerSync(game, "PC descoberto na rede ($host)")) {
                            started = true
                        }
                    }
                    if (hadPendingDaily && started) {
                        DailySyncScheduler.clearDailyPending(this)
                        LogStore.log("Sync diário perdido recuperado: "
                            + "PC descoberto na rede — o sync desta "
                            + "descoberta cobre o das 06:00 (save mais "
                            + "recente, com backup).")
                    }
                } catch (_: Exception) {
                }
            }.start()
        }
    }

    private fun checkSaveChanged(
        game: GameProfile, now: Long,
        batch: List<Triple<String, Long, Long>>? = null,
    ) {
        // Sync inicial por fazer (ou à espera do PC): não vigiar
        // mudanças para sincronizar — o primeiro sync tem origem
        // escolhida e é feito pelo triggerSync, não por aqui.
        val initial = InitialSync.localStatus(this, game.gameId)
        if (initial.state != InitialSync.DONE &&
            initial.source != InitialSync.SOURCE_ANDROID
        ) return
        if (!ShizukuShell.isRunning() || !ShizukuShell.hasPermission()) return
        val snapshot = try {
            (batch ?: ShizukuShell.listFiles(game.androidSavePath))
                .associate { it.first to (it.second to it.third) }
        } catch (_: Exception) {
            return
        }
        val last = snapshotByGame[game.gameId]
        if (last == null) {
            snapshotByGame[game.gameId] = snapshot
            return
        }
        if (snapshot != last) {
            // Mudou de novo: recomeça o debounce (não copia arquivo
            // que ainda está sendo escrito).
            checkActive = true
            snapshotByGame[game.gameId] = snapshot
            changedSinceByGame[game.gameId] = now
            return
        }
        // Snapshot igual ao do poll anterior: arquivo parou de mudar.
        val since = changedSinceByGame[game.gameId] ?: return
        if (now - since >= SAVE_DEBOUNCE_MS) {
            changedSinceByGame[game.gameId] = null
            checkActive = true
            triggerSync(game, "arquivo novo/alterado no save")
        }
    }

    /** Sincroniza um jogo, mas NUNCA com ele (ou outro jogo) em primeiro plano.
     *
     *  Trava partilhada (0.1.6, ver SyncInProgress): se o sync manual
     *  já está a correr, este método volta sem tocar no estado — em
     *  0.1.5 os early-returns daqui repunham "syncing" para "never" /
     *  "open" / "error" ENQUANTO o manual corria, e o toque seguinte
     *  recomeçava o sync do zero, em loop.
     *
     *  Devolve true se o sync arrancou de facto (a thread começou);
     *  false se foi recusado — a descoberta usa isto para saber se
     *  o sync diário pendente foi mesmo recuperado. */
    fun triggerSync(game: GameProfile, why: String): Boolean {
        // Wi-Fi permitida (1.0.1): fora da rede permitida, nenhum
        // sync automático — nem ao fechar o jogo, nem por mudança
        // no save, nem por descoberta. É o ponto único de bloqueio:
        // os gatilhos continuam a detetar (fecho, mudança no save)
        // e disparam de novo quando a rede voltar a ser permitida.
        if (!wifiAllowed()) return false
        val prefs = MainActivity.prefs(this)
        val host = prefs.getString("pc_ip", "")?.takeIf { it.isNotBlank() } ?: return false
        val token = prefs.getString("token", "") ?: ""
        if (SyncInProgress.isRunning(game.gameId)) {
            LogStore.log("${game.name}: sync automático adiado — "
                + "já há um sync deste jogo em curso ($why).")
            return false
        }
        val lockToken = SyncInProgress.tryAcquire(game.gameId) ?: return false
        lastSyncMs = System.currentTimeMillis()
        GameSyncState.setStatus(this, game.gameId, "syncing")
        Thread {
            // Leveza (1.1.0): a lista de jogos é lida uma vez aqui —
            // antes cada verificação de "jogo em primeiro plano"
            // relia as SharedPreferences e voltava a fazer parse do
            // JSON dos perfis.
            val allGames = games()
            try {
                // Sync inicial: a escolha pode ter sido feita no PC —
                // o marcador do servidor é lido aqui (numa thread).
                val initial = InitialSync.refreshFromServer(this, game.gameId)
                    ?: InitialSync.localStatus(this, game.gameId)
                if (initial.state == InitialSync.PENDING) {
                    GameSyncState.setStatus(this, game.gameId, "never",
                        messageCode = "choose_initial")
                    LogStore.log("${game.name}: sync automático adiado — "
                        + "falta escolher a origem do primeiro sync.")
                    return@Thread
                }
                if (initial.state == InitialSync.AWAITING &&
                    initial.source == InitialSync.SOURCE_PC
                ) {
                    // A origem é o PC: este lado espera o PC fazer o
                    // primeiro sync (o marcador fica "done" depois).
                    GameSyncState.setStatus(this, game.gameId, "never",
                        messageCode = "awaiting_pc")
                    return@Thread
                }
                val top = try {
                    foregroundPackage(allGames.map { it.androidPackage }.toSet())
                } catch (_: Exception) { null }
                if (allGames.any { it.androidPackage == top }) {
                    GameSyncState.setStatus(this, game.gameId, "open",
                        messageCode = "game_open")
                    return@Thread
                }
                val client = SyncClient(host, 8765, token)
                if (!client.ping()) {
                    GameSyncState.setStatus(this, game.gameId, "error",
                        messageCode = "pc_no_answer")
                    return@Thread
                }
                val top2 = try { foregroundPackage() } catch (_: Exception) { null }
                if (allGames.any { it.androidPackage == top2 }) {
                    GameSyncState.setStatus(this, game.gameId, "open",
                        messageCode = "game_open")
                    return@Thread
                }
                val engine = SyncEngine(game, client, GameSyncState.load(this, game.gameId).lastSync / 1000) { LogStore.log(it) }
                if (initial.state == InitialSync.AWAITING &&
                    initial.source == InitialSync.SOURCE_ANDROID
                ) {
                    // Sync inicial forçado, origem celular.
                    engine.syncForced(InitialSync.SOURCE_ANDROID)
                    InitialSync.markDone(this, game.gameId, InitialSync.SOURCE_ANDROID)
                    Thread {
                        InitialSync.publishToServer(this, game.gameId, true,
                            InitialSync.SOURCE_ANDROID)
                    }.start()
                } else {
                    engine.sync()
                }
                GameSyncState.setSynced(this, game.gameId, engine.lastDirection)
                LogStore.log("${game.name}: sync automático ($why) concluído.")
                try {
                    val nm = getSystemService(NotificationManager::class.java)
                    nm?.notify(NOTIF_ID, notification(LocaleHelper.wrap(this).getString(R.string.notif_game_synced, game.name)))
                } catch (_: Exception) {
                }
            } catch (e: SyncEngine.ConflictException) {
                GameSyncState.setStatus(this, game.gameId, "conflict")
                LogStore.log("${game.name}: conflito no sync automatico, aguardando escolha.")
            } catch (e: Exception) {
                GameSyncState.setStatus(this, game.gameId, "error",
                    messageCode = "sync_failed")
                LogStore.log("${game.name}: erro no sync automático: ${e.message}")
            } finally {
                // Sem isto a trava ficava presa para sempre se o sync
                // falhasse a meio — e nenhum sync seguinte arrancava.
                SyncInProgress.release(game.gameId, lockToken)
            }
        }.start()
        return true
    }

    companion object {
        const val CHANNEL = "recomp-save-sync"
        const val NOTIF_ID = 1
        const val POLL_MS = 30_000L
        const val DISCOVERY_MS = 5 * 60_000L
        /** Teto do backoff do poll (1.0.1): 120 s — ver o Runnable. */
        const val MAX_POLL_MS = 120_000L
        /** Teto do backoff da descoberta (1.0.1): 30 min. */
        const val MAX_DISCOVERY_MS = 30 * 60_000L
        /** Arquivo tem de ficar sem mudar por 2 polls (~60 s). */
        const val SAVE_DEBOUNCE_MS = 60_000L
        /** Intervalo do poll em hibernação por Wi-Fi (1.1.4):
         *  fora da rede permitida, só se lê o SSID de 15 em 15 min. */
        const val WIFI_BLOCKED_POLL_MS = 15 * 60_000L
    }
}
