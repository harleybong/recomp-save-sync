package com.recompsavesync.sync

import android.content.Context
import android.content.SharedPreferences
import com.recompsavesync.R
import com.recompsavesync.ui.MainActivity
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

/** Trava de "sync em curso" por jogo — partilhada entre o sync manual
 *  (MainActivity) e o automático (GameMonitorService).
 *
 *  Porquê: em 0.1.5 o botão manual e o serviço corriam syncs em
 *  paralelo, e o serviço repunha o estado "syncing" para "never" /
 *  "open" / "error" nos seus early-returns ENQUANTO o sync manual
 *  ainda corria — por isso o toque seguinte não via "já em curso"
 *  e recomeçava tudo do zero, em loop. A trava é um token por jogo:
 *  quem a tem é o único sync a correr; quem não a tem nem toca no
 *  estado. A etapa atual (`step`) serve ao watchdog de 60 s para
 *  dizer ONDE o sync ficou pendurado.
 */
object SyncInProgress {
    private val tokens = ConcurrentHashMap<String, Long>()
    private val steps = ConcurrentHashMap<String, String>()
    private val nextToken = AtomicLong(1L)

    /** Tenta ficar com a trava; devolve o token ou null (já em curso). */
    fun tryAcquire(gameId: String): Long? {
        val token = nextToken.getAndIncrement()
        return if (tokens.putIfAbsent(gameId, token) == null) token else null
    }

    fun isRunning(gameId: String): Boolean = tokens.containsKey(gameId)

    /** Só liberta se o token for o atual (um watchdog que expirou a
     *  trava não pode libertar o sync seguinte). */
    fun release(gameId: String, token: Long): Boolean =
        tokens.remove(gameId, token)

    fun setStep(gameId: String, step: String) {
        steps[gameId] = step
    }

    fun step(gameId: String): String = steps[gameId] ?: ""
}

/** Estado de sync por jogo, para os cartões da UI — espelho de
 *  o `app.py` da versão antiga em Python (App.game_state). Persistido em SharedPreferences
 *  para sobreviver ao fechar o app; atualizado pelo sync manual
 *  (MainActivity) e pelo sync automático (GameMonitorService).
 *
 *  status: never | pending | syncing | synced | open | error | disabled
 *  lastSync: epoch ms (0 = nunca) · direction: PC | Celular | ambos | iguais
 */
object GameSyncState {

    data class State(
        val status: String = "never",
        val lastSync: Long = 0L,
        val direction: String? = null,
        val message: String = "",
        /** Codigo de estado traduzido na exibicao (3.0); mensagem
         *  antiga em portugues continua como reserva. */
        val messageCode: String = "",
    )

    private fun key(gameId: String, field: String) = "state_${gameId}_$field"

    fun load(ctx: Context, gameId: String): State {
        val p = MainActivity.prefs(ctx)
        return State(
            status = p.getString(key(gameId, "status"), "never") ?: "never",
            lastSync = p.getLong(key(gameId, "last"), 0L),
            direction = p.getString(key(gameId, "direction"), null),
            message = p.getString(key(gameId, "message"), "") ?: "",
            messageCode = p.getString(key(gameId, "message_code"), "") ?: "",
        )
    }

    fun save(ctx: Context, gameId: String, state: State) {
        MainActivity.prefs(ctx).edit()
            .putString(key(gameId, "status"), state.status)
            .putLong(key(gameId, "last"), state.lastSync)
            .putString(key(gameId, "direction"), state.direction)
            .putString(key(gameId, "message"), state.message)
            .putString(key(gameId, "message_code"), state.messageCode)
            .apply()
    }

    fun update(ctx: Context, gameId: String, patch: State.() -> State) {
        save(ctx, gameId, patch(load(ctx, gameId)))
    }

    fun setStatus(
        ctx: Context, gameId: String, status: String,
        message: String = "", messageCode: String = "",
    ) {
        update(ctx, gameId) {
            copy(status = status, message = message, messageCode = messageCode)
        }
    }

    fun setSynced(ctx: Context, gameId: String, direction: String?) {
        update(ctx, gameId) {
            copy(status = "synced", lastSync = System.currentTimeMillis(),
                direction = direction, message = "", messageCode = "")
        }
    }

    /** Repõe os estados "syncing" órfãos (1.1.0, recuperação):
     *  se o processo morreu a meio de um sync (crash, sistema a
     *  matar o app), o estado persistido fica em "syncing" para
     *  sempre — mas nenhum sync pode estar a correr num processo
     *  acabado de arrancar (a trava SyncInProgress é só em memória
     *  e nasce vazia). Sem isto o cartão mostrava "A sincronizar…"
     *  eternamente até ao próximo sync. Chamado ao abrir o app. */
    fun resetStaleSyncing(ctx: Context, gameIds: List<String>) {
        for (gameId in gameIds) {
            if (load(ctx, gameId).status == "syncing") {
                setStatus(ctx, gameId, "pending")
            }
        }
    }

    /** "Hoje, 14:32" / "Ontem, 21:05" / "05/12, 14:32" — igual ao Windows. */
    fun formatLastSync(ctx: Context, lastSync: Long): String {
        if (lastSync <= 0L) return ""
        val cal = Calendar.getInstance()
        val today = cal.get(Calendar.DAY_OF_YEAR)
        val thisYear = cal.get(Calendar.YEAR)
        cal.timeInMillis = lastSync
        val hour = SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(lastSync))
        val day = cal.get(Calendar.DAY_OF_YEAR)
        val year = cal.get(Calendar.YEAR)
        val localized = LocaleHelper.wrap(ctx)
        return when {
            day == today && year == thisYear ->
                localized.getString(R.string.date_today, hour)
            day == today - 1 && year == thisYear ->
                localized.getString(R.string.date_yesterday, hour)
            else -> SimpleDateFormat("dd/MM, HH:mm", Locale.getDefault()).format(Date(lastSync))
        }
    }

    fun formatLastSync(lastSync: Long): String {
        if (lastSync <= 0L) return ""
        val cal = Calendar.getInstance()
        val today = cal.get(Calendar.DAY_OF_YEAR)
        val thisYear = cal.get(Calendar.YEAR)
        cal.timeInMillis = lastSync
        val hour = SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(lastSync))
        val day = cal.get(Calendar.DAY_OF_YEAR)
        val year = cal.get(Calendar.YEAR)
        return when {
            day == today && year == thisYear -> "Hoje, $hour"
            day == today - 1 && year == thisYear -> "Ontem, $hour"
            else -> SimpleDateFormat("dd/MM, HH:mm", Locale.getDefault()).format(Date(lastSync))
        }
    }
}
