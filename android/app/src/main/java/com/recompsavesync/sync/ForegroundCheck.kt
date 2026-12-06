package com.recompsavesync.sync

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context

/** Leitura única de "quem está em primeiro plano AGORA" (1.1.0,
 *  leveza: antes esta lógica estava copiada em três sítios —
 *  MainActivity.isGameForeground, GameMonitorService.foregroundPackage
 *  e DailySyncWorker.anyGameForeground — com o mesmo loop de eventos
 *  do UsageStats).
 *
 *  Lê os eventos MOVE_TO_FOREGROUND / MOVE_TO_BACKGROUND (e
 *  ACTIVITY_RESUMED / ACTIVITY_STOPPED) dos últimos 5 min e devolve
 *  os pacotes cujo ÚLTIMO evento foi "em primeiro plano". Um pacote
 *  sem eventos na janela não está em primeiro plano. Nunca lança
 *  exceção. Com `only`, só esses pacotes são seguidos (menos trabalho
 *  quando só interessam os jogos).
 */
object ForegroundCheck {

    private const val WINDOW_MS = 5 * 60_000L

    fun foregroundPackages(ctx: Context, only: Set<String>? = null): Set<String> {
        return try {
            val usm = ctx.getSystemService(Context.USAGE_STATS_SERVICE)
                as UsageStatsManager
            val now = System.currentTimeMillis()
            val events = usm.queryEvents(now - WINDOW_MS, now) ?: return emptySet()
            val ev = UsageEvents.Event()
            val foreground = LinkedHashSet<String>()
            while (events.hasNextEvent()) {
                events.getNextEvent(ev)
                val pkg = ev.packageName
                if (only != null && pkg !in only) continue
                when (ev.eventType) {
                    UsageEvents.Event.MOVE_TO_FOREGROUND,
                    UsageEvents.Event.ACTIVITY_RESUMED -> foreground.add(pkg)
                    UsageEvents.Event.MOVE_TO_BACKGROUND,
                    UsageEvents.Event.ACTIVITY_STOPPED -> foreground.remove(pkg)
                }
            }
            foreground
        } catch (_: Exception) {
            emptySet()
        }
    }

    /** Este pacote está em primeiro plano AGORA? */
    fun isForeground(ctx: Context, pkg: String): Boolean =
        pkg in foregroundPackages(ctx, setOf(pkg))

    /** Algum destes pacotes está em primeiro plano AGORA? */
    fun anyForeground(ctx: Context, pkgs: Set<String>): Boolean =
        foregroundPackages(ctx, pkgs).isNotEmpty()
}
