package com.recompsavesync.sync

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.ui.MainActivity
import java.util.concurrent.TimeUnit

/** Descoberta periódica do PC (1.1.0) — rede de segurança do
 *  gatilho 3 do GameMonitorService.
 *
 *  O serviço em primeiro plano faz a descoberta em tempo real
 *  (5–30 min), mas se o processo morrer (crash, sistema a matar
 *  o app) e o serviço não voltar logo, a descoberta morre com
 *  ele. Este worker do WorkManager corre de 30 em 30 min mesmo
 *  sem o serviço — o WorkManager persiste o trabalho entre mortes
 *  do processo e reinícios do celular, e reagenda-o sozinho.
 *
 *  Faz o mesmo que a descoberta do serviço: broadcast UDP na LAN,
 *  guarda o IP do PC e sincroniza os jogos ativados (mais recente
 *  por mtime, com backup), sempre com o jogo fechado. Se o sync
 *  diário das 06:00 ficou pendente, este sync cobre-o (sem um
 *  segundo sync). Salta em silêncio se o PC não responder, se
 *  algum jogo estiver aberto, fora da Wi-Fi permitida, com a
 *  bateria baixa ou sem o Shizuku.
 *
 *  Limitação honesta: é um trabalho deferível — em Doze profundo
 *  o Android pode adiá-lo para a janela de manutenção seguinte.
 *  Por isso ele COMPLEMENTA o serviço (tempo real), não o
 *  substitui.
 */
class DiscoveryWorker(ctx: Context, params: WorkerParameters) :
    Worker(ctx, params) {

    override fun doWork(): Result {
        val appCtx = applicationContext
        val prefs = MainActivity.prefs(appCtx)
        val host = prefs.getString("pc_ip", "")?.trim() ?: ""
        val token = prefs.getString("token", "") ?: ""
        val games = GameProfiles.enabled(prefs)
        if (games.isEmpty()) return Result.success()
        if (!WifiGate.isAllowed(appCtx)) {
            LogStore.log("Descoberta periódica: fora da Wi-Fi permitida.")
            return Result.success()
        }
        if (BatteryGate.isBatteryLow(appCtx)) {
            LogStore.log("Descoberta periódica: bateria baixa — adiada.")
            return Result.success()
        }
        if (!ShizukuShell.isRunning() || !ShizukuShell.hasPermission()) {
            LogStore.log("Descoberta periódica: Shizuku sem permissão/rodando.")
            return Result.success()
        }
        if (anyGameForeground(appCtx, games)) {
            LogStore.log("Descoberta periódica: um jogo está aberto.")
            return Result.success()
        }
        val found = try {
            SyncClient.discover()
        } catch (_: Exception) {
            return Result.success()
        }
        if (found.isEmpty()) return Result.success()
        val foundHost = try {
            found[0].getString("host")
        } catch (_: Exception) {
            return Result.success()
        }
        prefs.edit().putString("pc_ip", foundHost).apply()
        val client = SyncClient(foundHost, 8765, token)
        if (client.pingCode() != 200) {
            LogStore.log("Descoberta periódica: PC $foundHost sem resposta.")
            return Result.success()
        }
        if (anyGameForeground(appCtx, games)) return Result.success()
        val hadPendingDaily = DailySyncScheduler.isDailyPending(appCtx)
        var started = false
        for (game in games) {
            if (InitialSync.localStatus(appCtx, game.gameId).state != InitialSync.DONE) {
                continue // sync inicial por fazer: espera a escolha
            }
            val lockToken = SyncInProgress.tryAcquire(game.gameId) ?: continue
            try {
                val engine = SyncEngine(game, client) { LogStore.log(it) }
                engine.sync()
                GameSyncState.setSynced(appCtx, game.gameId, engine.lastDirection)
                LogStore.log("Descoberta periódica: ${game.name} sincronizado.")
                started = true
            } catch (e: Exception) {
                GameSyncState.setStatus(appCtx, game.gameId, "error",
                    "Não foi possível sincronizar.")
                LogStore.log("Descoberta periódica: erro em ${game.name}: ${e.message}")
            } finally {
                SyncInProgress.release(game.gameId, lockToken)
            }
        }
        if (hadPendingDaily && started) {
            DailySyncScheduler.clearDailyPending(appCtx)
            LogStore.log("Sync diário perdido recuperado pela descoberta periódica.")
        }
        return Result.success()
    }

    /** Algum jogo ativado em primeiro plano AGORA? Mesma leitura de
     *  eventos do UsageStats do DailySyncWorker (ver
     *  ForegroundCheck) — nunca sincronizar com o jogo aberto. */
    private fun anyGameForeground(ctx: Context, games: List<GameProfile>): Boolean =
        ForegroundCheck.anyForeground(ctx, games.map { it.androidPackage }.toSet())
}

/** Agenda a descoberta periódica (trabalho único, de 30 em 30 min).
 *  Só corre com rede sem medição (Wi-Fi) e sem bateria baixa. */
object DiscoveryScheduler {
    const val UNIQUE_NAME = "discovery-30min"
    const val INTERVAL_MINUTES = 30L

    fun schedule(ctx: Context) {
        try {
            val request = PeriodicWorkRequestBuilder<DiscoveryWorker>(
                INTERVAL_MINUTES, TimeUnit.MINUTES,
            )
                .setConstraints(
                    Constraints.Builder()
                        .setRequiredNetworkType(NetworkType.UNMETERED)
                        .setRequiresBatteryNotLow(true)
                        .build(),
                )
                .addTag("discovery")
                .build()
            WorkManager.getInstance(ctx).enqueueUniquePeriodicWork(
                UNIQUE_NAME, ExistingPeriodicWorkPolicy.KEEP, request)
        } catch (e: Exception) {
            LogStore.log("Não consegui agendar a descoberta periódica: ${e.message}")
        }
    }

    fun cancel(ctx: Context) {
        try {
            WorkManager.getInstance(ctx).cancelUniqueWork(UNIQUE_NAME)
        } catch (_: Exception) {
        }
    }

    /** Agenda se houver jogos ativados (chamado ao abrir o app e
     *  no boot); sem jogos, não há nada para descobrir. */
    fun ensureScheduled(ctx: Context) {
        try {
            if (GameProfiles.enabled(MainActivity.prefs(ctx)).isEmpty()) {
                cancel(ctx)
            } else {
                schedule(ctx)
            }
        } catch (_: Exception) {
        }
    }
}
