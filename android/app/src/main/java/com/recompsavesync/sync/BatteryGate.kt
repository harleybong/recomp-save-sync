package com.recompsavesync.sync

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager

/** Bateria baixa (1.0.1): o sync diário das 06:00 não corre com
 *  a bateria baixa — é um sync de conveniência, não vale gastar
 *  os últimos 15% nele. A carregar, o nível baixo não impede o
 *  sync. Complementa a constraint `setRequiresBatteryNotLow` do
 *  WorkManager (que adia o trabalho todo quando a bateria está
 *  baixa); esta verificação é a segunda camada, dentro do worker.
 */
object BatteryGate {
    /** Nível (%) abaixo do qual a bateria conta como baixa. */
    const val LOW_PERCENT = 15

    /** Nível atual da bateria (0–100) ou -1 se não se conseguir ler. */
    fun batteryPercent(ctx: Context): Int {
        return try {
            val intent = ctx.registerReceiver(
                null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
            val level = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
            val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, -1) ?: -1
            if (level < 0 || scale <= 0) -1 else (level * 100 / scale)
        } catch (_: Exception) {
            -1
        }
    }

    fun isCharging(ctx: Context): Boolean {
        return try {
            val intent = ctx.registerReceiver(
                null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
            val plugged = intent?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0
            plugged != 0
        } catch (_: Exception) {
            false
        }
    }

    /** Bateria baixa E sem carregar. Nível ilegível (-1) não
     *  bloqueia: sem saber o nível, deixa-se o sync correr. */
    fun isBatteryLow(ctx: Context): Boolean {
        val pct = batteryPercent(ctx)
        return pct in 0..LOW_PERCENT && !isCharging(ctx)
    }
}
