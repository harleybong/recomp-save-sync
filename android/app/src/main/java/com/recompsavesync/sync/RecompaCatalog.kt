package com.recompsavesync.sync

import android.content.Context
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/** Catálogo de jogos recompilados do Recompa (1.1.0).
 *
 *  Fonte: o `index.json` que o próprio launcher Recompa
 *  (https://github.com/kalasyan/recompa, launcher Android GPL-3.0)
 *  baixa — ver `Servers.CATALOG` dele. A lista é tentada por
 *  ordem; a última cópia boa fica em cache no aparelho para a
 *  tela abrir sem ligação; sem rede nem cache, cai para a base
 *  embutida (`assets/recomps.json`, 22 jogos).
 *
 *  IMPORTANTE: o Recompa NÃO registra pastas de save nem
 *  executáveis de PC — o `index.json` só tem id, nome, jogo,
 *  plataforma original e, por fork, repositório, pacote Android e
 *  release. NADA de caminho de save é inventado aqui: a camada de
 *  save verificado continua a ser a nossa (ver `verified` e
 *  `localGameId` abaixo — só o Wind Waker está verificado; o
 *  BOTW está marcado como não verificado). Um jogo do catálogo
 *  entra sempre DESATIVADO, com a nota "caminho do save a
 *  confirmar", até o caminho ser confirmado no aparelho.
 */
object RecompaCatalog {

    /** Nota dos jogos do catálogo sem caminho de save confirmado —
     *  o jogo entra desativado e só sincroniza depois de o caminho
     *  ser confirmado na tela de edição (ver AddGameActivity). */
    const val NOTE_PATH_TO_CONFIRM = "caminho do save a confirmar"

    /** URLs do catálogo, por ordem — as mesmas do Recompa
     *  (`core/.../core/net/Servers.kt`, CATALOG). */
    val URLS = listOf(
        "https://recompa.app/index.json",
        "https://files.recompa.app/index.json",
        "https://recompa-web.recompa.workers.dev/files/index.json",
    )

    /** O cache vale 24 h sem voltar à rede (a tela pode forçar). */
    private const val CACHE_MAX_AGE_MS = 24L * 60 * 60 * 1000

    enum class Source { NETWORK, CACHE, EMBEDDED }

    data class Port(
        val id: String,
        val name: String,
        val game: String,
        val androidPackage: String?,
        val repo: String?,
        /** Capa do jogo (SteamGridDB, via `art.cover` do
         *  index.json) — usada nos cartões da home (1.1.7). Pode
         *  ser nula: nem todo port tem arte, e a base embutida
         *  não tem capa — aí o cartão mostra a inicial do jogo. */
        val coverUrl: String?,
        /** Save verificado na NOSSA camada (não no Recompa). */
        val verified: Boolean,
        /** Id do jogo na nossa base (`recomps.json` / perfis), se
         *  houver correspondência pelo pacote Android. */
        val localGameId: String?,
    )

    data class Loaded(val ports: List<Port>, val source: Source, val generatedAt: String?)

    /** Camada de save verificado — correspondência pelo pacote
     *  Android. Só o Wind Waker tem pacote + caminho do save
     *  confirmados no aparelho (2026-12-05); o BOTW tem pacote
     *  conhecido mas o subdiretório do save ainda NÃO foi
     *  confirmado — por isso `verified=false`. */
    private fun verifiedLayer(pkg: String?): Pair<Boolean, String?> = when (pkg) {
        "org.wwhdrecomp.app" -> true to "windwaker-hd"
        "com.botwrecomp.android" -> false to "breath-of-the-wild"
        else -> false to null
    }

    private fun cacheFile(ctx: Context) =
        File(File(ctx.filesDir, "catalog"), "index.json")

    /** Carrega o catálogo: rede (salvo o cache), cache, ou a base
     *  embutida. `forceRefresh` ignora a idade do cache. Nunca
     *  lança exceção — no pior caso devolve a base embutida. */
    fun load(ctx: Context, forceRefresh: Boolean = false): Loaded {
        val cache = cacheFile(ctx)
        val cacheFresh = cache.exists() &&
            System.currentTimeMillis() - cache.lastModified() < CACHE_MAX_AGE_MS
        if (!forceRefresh && cacheFresh) {
            parse(cache.readText())?.let { return it.copy(source = Source.CACHE) }
        }
        try {
            val text = downloadAny()
            if (text != null) {
                try {
                    cache.parentFile?.mkdirs()
                    cache.writeText(text)
                } catch (_: Exception) {
                }
                parse(text)?.let { return it.copy(source = Source.NETWORK) }
            }
        } catch (_: Exception) {
        }
        if (cache.exists()) {
            try {
                parse(cache.readText())?.let { return it.copy(source = Source.CACHE) }
            } catch (_: Exception) {
            }
        }
        return Loaded(embedded(ctx), Source.EMBEDDED, null)
    }

    private fun downloadAny(): String? {
        var lastError: Exception? = null
        for (url in URLS) {
            try {
                val c = URL(url).openConnection() as HttpURLConnection
                c.requestMethod = "GET"
                c.connectTimeout = 15_000
                c.readTimeout = 60_000
                c.setRequestProperty(
                    "User-Agent", "Recomp-Save-Sync/${buildVersion()} (Android)")
                c.setRequestProperty("Accept", "application/json")
                if (c.responseCode != 200) {
                    c.disconnect()
                    continue
                }
                val text = c.inputStream.bufferedReader().use { it.readText() }
                c.disconnect()
                if (text.isNotBlank()) return text
            } catch (e: Exception) {
                lastError = e
            }
        }
        lastError?.let { LogStore.log("Catálogo Recompa: sem rede (${it.message}).") }
        return null
    }

    /** Versão do app sem depender de BuildConfig aqui (o
     *  RecompaCatalog não conhece o pacote do BuildConfig). */
    private fun buildVersion(): String = try {
        com.recompsavesync.BuildConfig.VERSION_NAME
    } catch (_: Exception) {
        "?"
    }

    /** Extrai só os campos que interessam do `index.json`:
     *  id, nome, jogo e, do primeiro fork, pacote e repositório.
     *  O arquivo tem ~9 MB / 800+ ports — o parse corre sempre
     *  numa thread em segundo plano (a tela é que o chama). */
    fun parse(text: String): Loaded? {
        return try {
            val root = JSONObject(text)
            val generatedAt = root.optString("generated_at").takeIf { it.isNotBlank() }
            val arr = root.getJSONArray("ports")
            val ports = (0 until arr.length()).mapNotNull { i ->
                val o = arr.getJSONObject(i)
                val id = o.optString("id").takeIf { it.isNotBlank() } ?: return@mapNotNull null
                val name = o.optString("name").takeIf { it.isNotBlank() } ?: id
                val game = o.optString("game").takeIf { it.isNotBlank() } ?: name
                var pkg: String? = null
                var repo: String? = null
                val forks = o.optJSONArray("forks")
                if (forks != null && forks.length() > 0) {
                    val fork = forks.getJSONObject(0)
                    pkg = fork.optString("package").takeIf { it.isNotBlank() }
                    repo = fork.optString("repo").takeIf { it.isNotBlank() }
                }
                val (verified, localGameId) = verifiedLayer(pkg)
                val art = o.optJSONObject("art")
                val coverUrl = art?.optString("cover")
                    ?.takeIf { it.isNotBlank() }
                Port(id, name, game, pkg, repo, coverUrl, verified, localGameId)
            }
            Loaded(ports, Source.NETWORK, generatedAt)
        } catch (_: Exception) {
            null
        }
    }

    /** Base embutida como fallback (os 22 jogos de
     *  `assets/recomps.json`), no mesmo formato. */
    private fun embedded(ctx: Context): List<Port> =
        RecompDatabase.load(ctx).map { entry ->
            val (verified, localGameId) = verifiedLayer(entry.androidPackage)
            Port(
                id = entry.id,
                name = entry.name,
                game = entry.name,
                androidPackage = entry.androidPackage,
                repo = entry.url.takeIf { it.isNotBlank() },
                coverUrl = null,
                verified = verified || entry.verified,
                localGameId = localGameId ?: entry.id,
            )
        }

    /** Perfil novo a partir de um jogo do catálogo: sempre
     *  DESATIVADO e sem caminho de save — o utilizador confirma o
     *  caminho na tela de edição antes de qualquer sync. */
    fun toGameProfile(port: Port): GameProfile = GameProfile(
        gameId = port.localGameId ?: "recompa-${port.id}",
        name = port.name,
        androidSavePath = "",
        androidPackage = port.androidPackage ?: "",
        pcSaveRel = "",
        pcProcessNames = emptyList(),
        include = listOf("*"),
        enabled = false,
        note = NOTE_PATH_TO_CONFIRM,
    )
}
