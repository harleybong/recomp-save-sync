package com.recompsavesync.sync

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.ui.MainActivity
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.concurrent.TimeUnit

/** Sync diário das 06:00 (1.0, 2026-12-05).
 *
 *  Porquê WorkManager e não AlarmManager: o sync diário é um trabalho
 *  deferível (não precisa de ser às 06:00 em ponto — basta ser de
 *  manhã, antes de o Harley jogar) e tem de sobreviver ao Doze, ao
 *  modo de poupança de bateria e a reinícios sem código extra. O
 *  WorkManager já faz tudo isso: agenda com conhecimento do Doze,
 *  persiste o trabalho entre reinícios e reagenda sozinho. Um
 *  AlarmManager exato (`setExactAndAllowWhileIdle`) precisava da
 *  permissão SCHEDULE_EXACT_ALARM — que o utilizador pode revogar
 *  nas definições no Android 14+ — e de um recetor BOOT_COMPLETED
 *  para voltar a agendar depois de reiniciar. Contrapartida honesta:
 *  a hora é uma janela, não um alarme exato — em Doze profundo o
 *  Android pode adiar a execução para a janela de manutenção
 *  seguinte; para um sync de backup diário isso é aceitável.
 *
 *  A hora usa o fuso horário local do aparelho (America/Sao_Paulo
 *  no telefone do Harley): o atraso inicial é calculado até às
 *  próximas 06:00 locais e o pedido repete-se de 24 em 24 h.
 *
 *  Comportamento: corre um sync normal (mais recente por mtime,
 *  backup antes de sobrescrever) para cada jogo ativado com o sync
 *  inicial feito. Salta EM SILÊNCIO (só uma linha no Registro, sem
 *  Toast nem notificação) se o PC não responder, se algum jogo
 *  estiver aberto, ou se o Shizuku não estiver a correr/com
 *  permissão — é um sync de conveniência, não um erro.
 */
class DailySyncWorker(ctx: Context, params: WorkerParameters) :
    Worker(ctx, params) {

    override fun doWork(): Result {
        val prefs = MainActivity.prefs(applicationContext)
        if (!prefs.getBoolean(DailySyncScheduler.KEY_ENABLED, true)) {
            LogStore.log("Sync diário: desligado nas definições — nada a fazer.")
            return Result.success()
        }
        val host = prefs.getString("pc_ip", "")?.trim() ?: ""
        val token = prefs.getString("token", "") ?: ""
        if (host.isBlank()) {
            LogStore.log("Sync diário adiado: PC não configurado.")
            return Result.success()
        }
        val games = GameProfiles.enabled(prefs)
        if (games.isEmpty()) {
            LogStore.log("Sync diário adiado: nenhum jogo ativado.")
            return Result.success()
        }
        if (anyGameForeground(games)) {
            LogStore.log("Sync diário adiado: um jogo está aberto.")
            DailySyncScheduler.markDailyPending(applicationContext)
            return Result.success()
        }
        // (1.0.1) Fora da Wi-Fi permitida: adia em silêncio e deixa
        // o sync diário pendente — corre sozinho quando o PC for
        // descoberto na rede (ver GameMonitorService).
        if (!WifiGate.isAllowed(applicationContext)) {
            LogStore.log("Sync diário adiado: fora da Wi-Fi permitida.")
            DailySyncScheduler.markDailyPending(applicationContext)
            return Result.success()
        }
        if (!ShizukuShell.isRunning() || !ShizukuShell.hasPermission()) {
            LogStore.log("Sync diário adiado: Shizuku sem permissão/rodando.")
            DailySyncScheduler.markDailyPending(applicationContext)
            return Result.success()
        }
        // (1.0.1) Bateria baixa (e sem carregar): não gastar os
        // últimos 15% num sync de conveniência — fica pendente para
        // a próxima descoberta do PC. A constraint do WorkManager
        // (ver schedule) já adia o trabalho nestes casos; esta é a
        // segunda camada, caso o worker arranque na mesma.
        if (BatteryGate.isBatteryLow(applicationContext)) {
            LogStore.log("Sync diário adiado: bateria baixa "
                + "(${BatteryGate.batteryPercent(applicationContext)}%).")
            DailySyncScheduler.markDailyPending(applicationContext)
            return Result.success()
        }
        val client = SyncClient(host, 8765, token)
        if (client.pingCode() != 200) {
            LogStore.log("Sync diário adiado: PC sem resposta.")
            DailySyncScheduler.markDailyPending(applicationContext)
            return Result.success()
        }
        var synced = 0
        var skipped = 0
        for (game in games) {
            // Sync inicial por fazer: o sync diário não decide a
            // origem sozinho — espera pela escolha do utilizador.
            if (InitialSync.localStatus(applicationContext, game.gameId).state
                != InitialSync.DONE
            ) {
                LogStore.log("Sync diário: ${game.name} sem sync inicial — "
                    + "a aguardar a escolha da origem.")
                skipped++
                continue
            }
            val lockToken = SyncInProgress.tryAcquire(game.gameId)
            if (lockToken == null) {
                LogStore.log("Sync diário: ${game.name} já tem um sync "
                    + "em curso — adiado.")
                skipped++
                continue
            }
            try {
                val engine = SyncEngine(game, client) { LogStore.log(it) }
                engine.sync()
                GameSyncState.setSynced(
                    applicationContext, game.gameId, engine.lastDirection)
                LogStore.log("Sync diário: ${game.name} sincronizado.")
                synced++
            } catch (e: Exception) {
                GameSyncState.setStatus(applicationContext, game.gameId,
                    "error", "Não foi possível sincronizar.")
                LogStore.log("Sync diário: erro em ${game.name}: ${e.message}")
            } finally {
                SyncInProgress.release(game.gameId, lockToken)
            }
        }
        val now = System.currentTimeMillis()
        // (1.0.1) Se nada sincronizou (tudo adiado), o sync diário
        // fica pendente para a próxima descoberta do PC; se ao menos
        // um jogo sincronizou, o dia está coberto e a pendência limpa.
        if (synced > 0) DailySyncScheduler.clearDailyPending(applicationContext)
        else DailySyncScheduler.markDailyPending(applicationContext)
        prefs.edit().putLong(DailySyncScheduler.KEY_LAST_DAILY_SYNC, now).apply()
        val whenText = SimpleDateFormat("dd/MM/yyyy HH:mm", Locale.getDefault())
            .format(Date(now))
        LogStore.log("Último sync diário: $whenText "
            + "($synced jogo(s) sincronizado(s), $skipped adiado(s)).")
        return Result.success()
    }

    /** Algum jogo ativado em primeiro plano AGORA? Mesma leitura de
     *  eventos do UsageStats que a MainActivity/GameMonitorService
     *  usam (MOVE_TO_FOREGROUND/MOVE_TO_BACKGROUND nos últimos
     *  5 min) — nunca sincronizar com o jogo aberto. */
    private fun anyGameForeground(games: List<GameProfile>): Boolean {
        return try {
            val pkgs = games.map { it.androidPackage }.toSet()
            val usm = applicationContext.getSystemService(
                Context.USAGE_STATS_SERVICE) as UsageStatsManager
            val now = System.currentTimeMillis()
            val events = usm.queryEvents(now - 5 * 60_000, now) ?: return false
            val ev = UsageEvents.Event()
            val foreground = mutableSetOf<String>()
            while (events.hasNextEvent()) {
                events.getNextEvent(ev)
                if (ev.packageName !in pkgs) continue
                when (ev.eventType) {
                    UsageEvents.Event.MOVE_TO_FOREGROUND,
                    UsageEvents.Event.ACTIVITY_RESUMED ->
                        foreground.add(ev.packageName)
                    UsageEvents.Event.MOVE_TO_BACKGROUND,
                    UsageEvents.Event.ACTIVITY_STOPPED ->
                        foreground.remove(ev.packageName)
                }
            }
            foreground.isNotEmpty()
        } catch (_: Exception) {
            false
        }
    }
}

/** Agenda/cancela o sync diário (trabalho periódico único). */
object DailySyncScheduler {
    const val KEY_ENABLED = "daily_sync_enabled"
    const val KEY_LAST_DAILY_SYNC = "last_daily_sync"
    /** Sync diário perdido (1.0.1): as 06:00 passaram sem sync
     *  (PC/celular desligados, fora da Wi-Fi permitida, bateria
     *  baixa, jogo aberto). Fica pendente e o sync corre sozinho na
     *  próxima descoberta bem-sucedida do PC (ver
     *  GameMonitorService) — com a regra normal (save mais recente,
     *  backup antes de sobrescrever) e sem duplicar o sync normal
     *  de descoberta: a recuperação É esse sync, não um segundo. */
    const val KEY_DAILY_PENDING = "daily_pending"
    const val KEY_DAILY_PENDING_DATE = "daily_pending_date"
    const val UNIQUE_NAME = "daily-sync-0600"
    const val DAILY_HOUR = 6

    fun isDailyPending(ctx: Context): Boolean =
        MainActivity.prefs(ctx).getBoolean(KEY_DAILY_PENDING, false)

    fun markDailyPending(ctx: Context) {
        val today = SimpleDateFormat("yyyy-MM-dd", Locale.getDefault())
            .format(Date())
        MainActivity.prefs(ctx).edit()
            .putBoolean(KEY_DAILY_PENDING, true)
            .putString(KEY_DAILY_PENDING_DATE, today)
            .apply()
        LogStore.log("Sync diário das 06:00 perdido — fica pendente e "
            + "corre sozinho quando o PC for descoberto na rede.")
    }

    fun clearDailyPending(ctx: Context) {
        MainActivity.prefs(ctx).edit()
            .putBoolean(KEY_DAILY_PENDING, false)
            .remove(KEY_DAILY_PENDING_DATE)
            .apply()
    }

    fun isEnabled(ctx: Context): Boolean =
        MainActivity.prefs(ctx).getBoolean(KEY_ENABLED, true)

    fun setEnabled(ctx: Context, enabled: Boolean) {
        MainActivity.prefs(ctx).edit().putBoolean(KEY_ENABLED, enabled).apply()
        if (enabled) schedule(ctx) else cancel(ctx)
        LogStore.log(if (enabled) "Sync diário às 06:00 ativado."
        else "Sync diário às 06:00 desativado.")
    }

    /** Agenda o trabalho para as próximas 06:00 locais e repete de
     *  24 em 24 h. UPDATE: se já existir um trabalho com o mesmo
     *  nome, substitui-o (evita duplicar ao reabrir o app). */
    fun schedule(ctx: Context) {
        try {
            val now = Calendar.getInstance()
            val next = Calendar.getInstance().apply {
                set(Calendar.HOUR_OF_DAY, DAILY_HOUR)
                set(Calendar.MINUTE, 0)
                set(Calendar.SECOND, 0)
                set(Calendar.MILLISECOND, 0)
                if (!after(now)) add(Calendar.DAY_OF_YEAR, 1)
            }
            val delayMs = next.timeInMillis - now.timeInMillis
            val request = PeriodicWorkRequestBuilder<DailySyncWorker>(
                1, TimeUnit.DAYS,
            )
                .setInitialDelay(delayMs, TimeUnit.MILLISECONDS)
                // (1.0.1) Não correr o sync diário com a bateria
                // baixa: o WorkManager adia o trabalho até a bateria
                // recuperar (e o worker marca o dia como pendente).
                .setConstraints(
                    Constraints.Builder()
                        .setRequiresBatteryNotLow(true)
                        .build(),
                )
                .addTag("daily-sync")
                .build()
            WorkManager.getInstance(ctx).enqueueUniquePeriodicWork(
                UNIQUE_NAME, ExistingPeriodicWorkPolicy.UPDATE, request)
            LogStore.log("Sync diário agendado para as 06:00.")
        } catch (e: Exception) {
            LogStore.log("Não consegui agendar o sync diário: ${e.message}")
        }
    }

    fun cancel(ctx: Context) {
        try {
            WorkManager.getInstance(ctx).cancelUniqueWork(UNIQUE_NAME)
        } catch (_: Exception) {
        }
    }

    /** Agenda se ativado (chamado ao abrir o app). */
    fun ensureScheduled(ctx: Context) {
        if (isEnabled(ctx)) schedule(ctx) else cancel(ctx)
    }
}
