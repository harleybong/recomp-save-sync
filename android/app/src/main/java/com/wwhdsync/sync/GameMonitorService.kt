package com.wwhdsync.sync

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import androidx.core.app.NotificationCompat
import com.wwhdsync.shizuku.ShizukuShell
import com.wwhdsync.ui.MainActivity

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
 *    A cada 5 min faz descoberta UDP na LAN. Se o PC aparecer e nenhum
 *    jogo ativado estiver em primeiro plano, sincroniza todos os jogos
 *    ativados — é assim que o save mais novo chega antes de abrir o jogo.
 *
 *  Limitação conhecida: o UsageStats só registra o app em primeiro plano;
 *  se o Android matar este serviço, o sync automático para até o nosso
 *  app voltar a abrir. Nesse caso o botão manual "Sincronizar agora"
 *  continua funcionando (ele também recusa se o jogo estiver aberto).
 */
class GameMonitorService : Service() {

    private val handler = Handler(Looper.getMainLooper())
    private var lastSyncMs = 0L
    private var lastDiscoverySyncMs = 0L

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
            handler.postDelayed(this, POLL_MS)
        }
    }

    override fun onCreate() {
        super.onCreate()
        // Se o foreground service não arrancar (Android 14+/One UI
        // pode recusar, ou a notificação falhar), o serviço morre
        // sozinho em vez de derrubar o processo inteiro do app —
        // na 0.1.0, um erro aqui matava o app antes da UI aparecer.
        try {
            createChannel()
            startForeground(NOTIF_ID, notification("Vigiando seus jogos…"))
        } catch (e: Exception) {
            try {
                LogStore.log("Serviço em 2º plano falhou ao iniciar: ${e.message}")
            } catch (_: Exception) {
            }
            stopSelf()
            return
        }
        try {
            ShizukuShell.bindAsync() // liga o UserService cedo
        } catch (_: Exception) {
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
        handler.post(poll)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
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

    private fun notification(text: String): Notification =
        NotificationCompat.Builder(this, CHANNEL)
            .setContentTitle("Save Sync — Jogos Recompilados")
            .setContentText(text)
            .setSmallIcon(android.R.drawable.ic_menu_save)
            .setOngoing(true)
            .build()

    private fun games(): List<GameProfile> =
        GameProfiles.enabled(MainActivity.prefs(this))

    private fun foregroundPackage(): String? {
        // Pacote em primeiro plano AGORA: último evento
        // MOVE_TO_FOREGROUND / MOVE_TO_BACKGROUND nos últimos 5 min.
        // (Antes: maior lastTimeUsed em 60 s — o jogo continuava
        // "em primeiro plano" até 60 s depois de fechado, e o sync
        // ficava adiado sem motivo. Ver MainActivity.isGameForeground.)
        return try {
            val usm = getSystemService(Context.USAGE_STATS_SERVICE) as UsageStatsManager
            val now = System.currentTimeMillis()
            val events = usm.queryEvents(now - 5 * 60_000, now) ?: return null
            val ev = android.app.usage.UsageEvents.Event()
            val foreground = mutableSetOf<String>()
            while (events.hasNextEvent()) {
                events.getNextEvent(ev)
                when (ev.eventType) {
                    android.app.usage.UsageEvents.Event.MOVE_TO_FOREGROUND,
                    android.app.usage.UsageEvents.Event.ACTIVITY_RESUMED ->
                        foreground.add(ev.packageName)
                    android.app.usage.UsageEvents.Event.MOVE_TO_BACKGROUND,
                    android.app.usage.UsageEvents.Event.ACTIVITY_STOPPED ->
                        foreground.remove(ev.packageName)
                }
            }
            foreground.firstOrNull()
        } catch (_: Exception) {
            null
        }
    }

    private fun checkAll() {
        val enabled = games()
        if (enabled.isEmpty()) return
        val now = System.currentTimeMillis()
        val top = try { foregroundPackage() } catch (_: Exception) { null }

        for (game in enabled) {
            // Sync inicial por fazer: os gatilhos automáticos não
            // sincronizam este jogo — esperam a escolha da origem.
            // (Só o estado local aqui: a rede é lida no triggerSync,
            // que já corre numa thread, e na MainActivity ao abrir.)
            // Exceção: a escolha pode ter sido feita no PC — o
            // marcador do servidor é lido (numa thread, no máximo
            // de 1 em 1 min) para este lado aprender a escolha sem
            // o utilizador abrir o app.
            val initial = InitialSync.localStatus(this, game.gameId)
            if (initial.state == InitialSync.PENDING) {
                if (now - (lastMarkerRefreshMs[game.gameId] ?: 0L) > 60_000L) {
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
                // Trava partilhada (0.1.6): se o sync manual já está
                // a correr, o serviço não arranca outro por cima nem
                // repõe o estado "syncing".
                if (SyncInProgress.isRunning(game.gameId)) continue
                lastAutoInitialMs[game.gameId] = now
                LogStore.log("${game.name}: origem celular — a enviar "
                    + "o save automaticamente (sync inicial).")
                triggerSync(game, "sync inicial — origem celular")
                continue
            }
            val isForeground = top == game.androidPackage
            val wasForeground = foregroundByGame[game.gameId] == true
            if (isForeground) {
                foregroundByGame[game.gameId] = true
                changedSinceByGame[game.gameId] = null // jogo aberto: sem sync
            } else if (wasForeground) {
                // Gatilho 1 — jogo FECHOU.
                foregroundByGame[game.gameId] = false
                handler.postDelayed({ triggerSync(game, "jogo fechou") }, 5_000)
            } else if (!isForeground) {
                // Gatilho 2 — arquivo novo/alterado na pasta do save.
                checkSaveChanged(game, now)
            }
        }

        // Gatilho 3 — descoberta na rede a cada 5 min.
        if (now - lastDiscoverySyncMs > DISCOVERY_MS) {
            lastDiscoverySyncMs = now
            Thread {
                try {
                    val found = SyncClient.discover()
                    if (found.isEmpty()) return@Thread
                    val topNow = try { foregroundPackage() } catch (_: Exception) { null }
                    if (enabled.any { it.androidPackage == topNow }) return@Thread
                    val host = found[0].getString("host")
                    MainActivity.prefs(this).edit().putString("pc_ip", host).apply()
                    for (game in games()) {
                        triggerSync(game, "PC descoberto na rede ($host)")
                    }
                } catch (_: Exception) {
                }
            }.start()
        }
    }

    private fun checkSaveChanged(game: GameProfile, now: Long) {
        // Sync inicial por fazer (ou à espera do PC): não vigiar
        // mudanças para sincronizar — o primeiro sync tem origem
        // escolhida e é feito pelo triggerSync, não por aqui.
        val initial = InitialSync.localStatus(this, game.gameId)
        if (initial.state != InitialSync.DONE &&
            initial.source != InitialSync.SOURCE_ANDROID
        ) return
        if (!ShizukuShell.isRunning() || !ShizukuShell.hasPermission()) return
        val snapshot = try {
            ShizukuShell.listFiles(game.androidSavePath)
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
            snapshotByGame[game.gameId] = snapshot
            changedSinceByGame[game.gameId] = now
            return
        }
        // Snapshot igual ao do poll anterior: arquivo parou de mudar.
        val since = changedSinceByGame[game.gameId] ?: return
        if (now - since >= SAVE_DEBOUNCE_MS) {
            changedSinceByGame[game.gameId] = null
            triggerSync(game, "arquivo novo/alterado no save")
        }
    }

    /** Sincroniza um jogo, mas NUNCA com ele (ou outro jogo) em primeiro plano.
     *
     *  Trava partilhada (0.1.6, ver SyncInProgress): se o sync manual
     *  já está a correr, este método volta sem tocar no estado — em
     *  0.1.5 os early-returns daqui repunham "syncing" para "never" /
     *  "open" / "error" ENQUANTO o manual corria, e o toque seguinte
     *  recomeçava o sync do zero, em loop. */
    fun triggerSync(game: GameProfile, why: String) {
        val prefs = MainActivity.prefs(this)
        val host = prefs.getString("pc_ip", "")?.takeIf { it.isNotBlank() } ?: return
        val token = prefs.getString("token", "") ?: ""
        if (SyncInProgress.isRunning(game.gameId)) {
            LogStore.log("${game.name}: sync automático adiado — "
                + "já há um sync deste jogo em curso ($why).")
            return
        }
        val lockToken = SyncInProgress.tryAcquire(game.gameId) ?: return
        lastSyncMs = System.currentTimeMillis()
        GameSyncState.setStatus(this, game.gameId, "syncing")
        Thread {
            try {
                // Sync inicial: a escolha pode ter sido feita no PC —
                // o marcador do servidor é lido aqui (numa thread).
                val initial = InitialSync.refreshFromServer(this, game.gameId)
                    ?: InitialSync.localStatus(this, game.gameId)
                if (initial.state == InitialSync.PENDING) {
                    GameSyncState.setStatus(this, game.gameId, "never",
                        "Escolha a origem do primeiro sync.")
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
                        "Aguardando o PC fazer o primeiro sync.")
                    return@Thread
                }
                val top = try { foregroundPackage() } catch (_: Exception) { null }
                if (games().any { it.androidPackage == top }) {
                    GameSyncState.setStatus(this, game.gameId, "open",
                        "O jogo está aberto — o sync espera ele fechar.")
                    return@Thread
                }
                val client = SyncClient(host, 8765, token)
                if (!client.ping()) {
                    GameSyncState.setStatus(this, game.gameId, "error",
                        "PC sem resposta.")
                    return@Thread
                }
                val top2 = try { foregroundPackage() } catch (_: Exception) { null }
                if (games().any { it.androidPackage == top2 }) {
                    GameSyncState.setStatus(this, game.gameId, "open",
                        "O jogo está aberto — o sync espera ele fechar.")
                    return@Thread
                }
                val engine = SyncEngine(game, client) { LogStore.log(it) }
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
                    nm?.notify(NOTIF_ID, notification("${game.name} sincronizado."))
                } catch (_: Exception) {
                }
            } catch (e: Exception) {
                GameSyncState.setStatus(this, game.gameId, "error",
                    "Não foi possível sincronizar.")
                LogStore.log("${game.name}: erro no sync automático: ${e.message}")
            } finally {
                // Sem isto a trava ficava presa para sempre se o sync
                // falhasse a meio — e nenhum sync seguinte arrancava.
                SyncInProgress.release(game.gameId, lockToken)
            }
        }.start()
    }

    companion object {
        const val CHANNEL = "recomp-save-sync"
        const val NOTIF_ID = 1
        const val POLL_MS = 30_000L
        const val DISCOVERY_MS = 5 * 60_000L
        /** Arquivo tem de ficar sem mudar por 2 polls (~60 s). */
        const val SAVE_DEBOUNCE_MS = 60_000L
    }
}
