package com.recompsavesync.sync

import android.content.Context
import com.recompsavesync.ui.MainActivity

/** Sync inicial — escolha da origem do primeiro sync (2026-12-05).
 *
 *  Pedido do Harley: escolher, inicialmente, de qual aparelho vem o
 *  save — PC (Windows) ou celular (Android) — em vez de o primeiro
 *  sync decidir sozinho pelo mtime mais recente.
 *
 *  Estados por jogo: "pending" (ainda não escolheu), "awaiting"
 *  (escolheu a origem, à espera que o lado de origem execute) ou
 *  "done" (sync inicial feito). Depois de "done", os syncs voltam à
 *  regra normal (mais recente por mtime vence).
 *
 *  A escolha vive em dois sítios: nas SharedPreferences deste app e
 *  num marcador no store do PC (`store/.initial/<jogo>.json`, via
 *  GET/POST /api/initial), que é a fonte de verdade entre os dois
 *  aparelhos — escolher num lado dispensa escolher no outro. Jogos
 *  que já sincronizaram alguma vez (lastSync > 0) são "done".
 *
 *  Segurança: o lado não escolhido leva backup com timestamp antes
 *  de ser substituído, como em qualquer sync. Nada é apagado sem backup.
 */
object InitialSync {

    const val PENDING = "pending"
    const val AWAITING = "awaiting"
    const val DONE = "done"

    const val SOURCE_PC = "pc"
    const val SOURCE_ANDROID = "android"

    data class State(val state: String, val source: String?)

    private fun key(gameId: String, field: String) = "initial_${gameId}_$field"

    /** Estado guardado só neste aparelho (sem rede). */
    fun localStatus(ctx: Context, gameId: String): State {
        val p = MainActivity.prefs(ctx)
        if (p.getLong("state_${gameId}_last", 0L) > 0L ||
            p.getBoolean(key(gameId, "done"), false)
        ) {
            return State(DONE, p.getString(key(gameId, "source"), null))
        }
        val source = p.getString(key(gameId, "source"), null)
        return if (source == SOURCE_PC || source == SOURCE_ANDROID) {
            State(AWAITING, source)
        } else {
            State(PENDING, null)
        }
    }

    /** Estado efetivo: o marcador do servidor ganha ao local — se o PC
     *  já escolheu/fez o sync inicial, este lado segue a escolha sem
     *  voltar a perguntar. Devolve null se não houver PC configurado
     *  ou o servidor não responder (nesse caso vale o estado local). */
    fun refreshFromServer(ctx: Context, gameId: String): State? {
        val host = MainActivity.prefs(ctx).getString("pc_ip", "")?.trim() ?: ""
        if (host.isBlank()) return null
        val token = MainActivity.prefs(ctx).getString("token", "") ?: ""
        return try {
            val client = SyncClient(host, 8765, token)
            val remote = client.initialStatus(gameId) ?: return null
            val done = remote.optBoolean("done", false)
            val source = remote.optString("source", null)
                .takeIf { it == SOURCE_PC || it == SOURCE_ANDROID }
            if (done && source != null) {
                markDone(ctx, gameId, source)
                State(DONE, source)
            } else if (source != null) {
                choose(ctx, gameId, source)
                State(AWAITING, source)
            } else {
                null
            }
        } catch (_: Exception) {
            null
        }
    }

    /** Guarda a escolha (ainda por executar). */
    fun choose(ctx: Context, gameId: String, source: String) {
        MainActivity.prefs(ctx).edit()
            .putString(key(gameId, "source"), source)
            .putBoolean(key(gameId, "done"), false)
            .apply()
    }

    /** Marca o sync inicial como feito (com a origem escolhida). */
    fun markDone(ctx: Context, gameId: String, source: String) {
        MainActivity.prefs(ctx).edit()
            .putString(key(gameId, "source"), source)
            .putBoolean(key(gameId, "done"), true)
            .apply()
    }

    /** Apaga a escolha (refazer o sync inicial). Não apaga saves. */
    fun reset(ctx: Context, gameId: String) {
        MainActivity.prefs(ctx).edit()
            .remove(key(gameId, "source"))
            .remove(key(gameId, "done"))
            .apply()
    }

    /** Publica a escolha / conclusão no marcador do servidor (PC).
     *  Sem PC configurado ou sem resposta, não faz nada (a escolha
     *  local continua válida). */
    fun publishToServer(ctx: Context, gameId: String, done: Boolean, source: String?) {
        val host = MainActivity.prefs(ctx).getString("pc_ip", "")?.trim() ?: ""
        if (host.isBlank()) return
        val token = MainActivity.prefs(ctx).getString("token", "") ?: ""
        try {
            SyncClient(host, 8765, token).setInitial(gameId, done, source)
        } catch (_: Exception) {
        }
    }
}
