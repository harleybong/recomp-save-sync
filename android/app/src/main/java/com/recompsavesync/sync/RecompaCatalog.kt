package com.recompsavesync.sync

import android.content.Context
import android.util.JsonReader
import android.util.JsonToken
import org.json.JSONObject
import java.io.Reader
import java.io.StringReader
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.text.Normalizer
import java.util.Locale
import java.util.Properties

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
    ) {
        /** Texto de busca pronto, sem acentos e em minusculas:
         *  nome, jogo, id e pacote. Calculado uma vez no
         *  carregamento, em segundo plano, para cada tecla nao
         *  normalizar os cerca de 818 ports de novo. */
        val searchText: String = normalizeSearch(
            name + "\n" + game + "\n" + id + "\n" + (androidPackage ?: ""))
    }

    data class Loaded(val ports: List<Port>, val source: Source, val generatedAt: String?)

    private val ACCENTS = Regex("\\p{Mn}+")

    /** Normalizacao da busca, com a regex de acentos compilada
     *  uma so vez. Mesma regra de sempre: sem acentos e sem
     *  distinguir maiusculas de minusculas. */
    fun normalizeSearch(text: String): String =
        Normalizer.normalize(text, Normalizer.Form.NFD)
            .replace(ACCENTS, "")
            .lowercase(Locale.US)

    /** Copia do catalogo em memoria, com a marca do arquivo de
     *  cache de onde veio. Reabrir a tela nao relê nem reparseia
     *  os cerca de 9 MB se o cache nao mudou. */
    @Volatile private var memoryCache: Loaded? = null
    @Volatile private var memoryCacheStamp: String? = null

    private fun stampOf(file: File): String =
        if (file.exists()) "${file.lastModified()}:${file.length()}" else "sem-cache"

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

    private fun validatorsFile(ctx: Context) =
        File(File(ctx.filesDir, "catalog"), "index.validators.properties")

    /** Escrita atomica: temporario na mesma pasta e rename por
     *  cima, para um corte a meio nunca deixar o cache truncado. */
    private fun writeAtomic(file: File, text: String) {
        file.parentFile?.mkdirs()
        val tmp = File(file.parentFile, file.name + ".tmp")
        tmp.writeText(text)
        if (!tmp.renameTo(file)) {
            file.writeText(text)
            tmp.delete()
        }
    }

    /** Carrega o catálogo: rede (salvo o cache), cache, ou a base
     *  embutida. `forceRefresh` ignora a idade do cache, mas
     *  continua a pedir de forma condicional quando ha
     *  validadores guardados. Nunca lança exceção: no pior caso
     *  devolve a base embutida. */
    fun load(ctx: Context, forceRefresh: Boolean = false): Loaded {
        val cache = cacheFile(ctx)
        val cacheFresh = cache.exists() &&
            System.currentTimeMillis() - cache.lastModified() < CACHE_MAX_AGE_MS
        if (!forceRefresh && cacheFresh) {
            memoryCache?.takeIf { memoryCacheStamp == stampOf(cache) }?.let { return it }
            cache.bufferedReader().use { parse(it) }?.let {
                val loaded = it.copy(source = Source.CACHE)
                memoryCache = loaded
                memoryCacheStamp = stampOf(cache)
                return loaded
            }
        }
        try {
            when (val result = downloadAny(ctx, conditional = cache.exists())) {
                is Download.Fresh -> {
                    result.file.bufferedReader().use { parse(it) }?.let {
                        try {
                            cache.parentFile?.mkdirs()
                            if (!result.file.renameTo(cache)) {
                                result.file.copyTo(cache, overwrite = true)
                                result.file.delete()
                            }
                            writeAtomic(validatorsFile(ctx), result.validators)
                        } catch (_: Exception) {
                        }
                        val loaded = it.copy(source = Source.NETWORK)
                        memoryCache = loaded
                        memoryCacheStamp = stampOf(cache)
                        return loaded
                    }
                }
                Download.NotModified -> {
                    // O catalogo nao mudou: reaproveita o cache sem
                    // baixar os cerca de 9 MB e renova a idade dele.
                    memoryCache?.takeIf { memoryCacheStamp == stampOf(cache) }?.let {
                        cache.setLastModified(System.currentTimeMillis())
                        memoryCacheStamp = stampOf(cache)
                        return it
                    }
                    if (cache.exists()) {
                        cache.bufferedReader().use { parse(it) }?.let {
                            cache.setLastModified(System.currentTimeMillis())
                            val loaded = it.copy(source = Source.CACHE)
                            memoryCache = loaded
                            memoryCacheStamp = stampOf(cache)
                            return loaded
                        }
                    }
                }
                Download.Failed -> Unit
            }
        } catch (_: Exception) {
        }
        if (cache.exists()) {
            try {
                memoryCache?.takeIf { memoryCacheStamp == stampOf(cache) }?.let { return it }
                cache.bufferedReader().use { parse(it) }?.let {
                    val loaded = it.copy(source = Source.CACHE)
                    memoryCache = loaded
                    memoryCacheStamp = stampOf(cache)
                    return loaded
                }
            } catch (_: Exception) {
            }
        }
        return Loaded(embedded(ctx), Source.EMBEDDED, null)
    }

    private sealed class Download {
        data class Fresh(val file: File, val validators: String) : Download()
        object NotModified : Download()
        object Failed : Download()
    }

    private fun downloadAny(ctx: Context, conditional: Boolean): Download {
        var lastError: Exception? = null
        val saved = Properties()
        try {
            val file = validatorsFile(ctx)
            if (file.exists()) file.inputStream().use { saved.load(it) }
        } catch (_: Exception) {
        }
        for (url in URLS) {
            try {
                val c = URL(url).openConnection() as HttpURLConnection
                c.requestMethod = "GET"
                c.connectTimeout = 15_000
                c.readTimeout = 60_000
                c.useCaches = false
                c.setRequestProperty(
                    "User-Agent", "Recomp-Save-Sync/${buildVersion()} (Android)")
                c.setRequestProperty("Accept", "application/json")
                if (conditional && saved.getProperty("url") == url) {
                    saved.getProperty("etag")?.let { c.setRequestProperty("If-None-Match", it) }
                    saved.getProperty("lastModified")?.let {
                        c.setRequestProperty("If-Modified-Since", it)
                    }
                }
                if (c.responseCode == HttpURLConnection.HTTP_NOT_MODIFIED) {
                    c.disconnect()
                    return Download.NotModified
                }
                if (c.responseCode != 200) {
                    c.disconnect()
                    continue
                }
                val props = Properties()
                props.setProperty("url", url)
                c.getHeaderField("ETag")?.let { props.setProperty("etag", it) }
                c.getHeaderField("Last-Modified")?.let { props.setProperty("lastModified", it) }
                val dir = File(ctx.filesDir, "catalog").apply { mkdirs() }
                val tmp = File(dir, "index.json.download")
                c.inputStream.use { input ->
                    tmp.outputStream().use { output -> input.copyTo(output) }
                }
                c.disconnect()
                if (tmp.length() > 0) {
                    val out = java.io.StringWriter()
                    props.store(out, null)
                    return Download.Fresh(tmp, out.toString())
                }
                tmp.delete()
            } catch (e: Exception) {
                lastError = e
            }
        }
        lastError?.let { LogStore.log("Catálogo Recompa: sem rede (${it.message}).") }
        return Download.Failed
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
    fun parse(text: String): Loaded? = parse(StringReader(text))

    /** Parse em fluxo com JsonReader (otimizacao 22): extrai so os
     *  campos usados, sem montar a arvore dos cerca de 9 MB. Campo
     *  ausente, nulo ou fora de ordem trata igual ao parse antigo. */
    fun parse(reader: Reader): Loaded? {
        return try {
            val jr = JsonReader(reader)
            var generatedAt: String? = null
            var ports: List<Port>? = null
            jr.beginObject()
            while (jr.hasNext()) {
                when (jr.nextName()) {
                    "generated_at" -> generatedAt = nextStringOrNull(jr)
                        ?.takeIf { it.isNotBlank() }
                    "ports" -> ports = parsePorts(jr)
                    else -> jr.skipValue()
                }
            }
            jr.endObject()
            val list = ports ?: return null
            Loaded(list, Source.NETWORK, generatedAt)
        } catch (_: Exception) {
            null
        }
    }

    private fun nextStringOrNull(jr: JsonReader): String? =
        if (jr.peek() == JsonToken.NULL) {
            jr.nextNull(); null
        } else {
            try { jr.nextString() } catch (_: Exception) { jr.skipValue(); null }
        }

    private fun parsePorts(jr: JsonReader): List<Port> {
        val ports = mutableListOf<Port>()
        if (jr.peek() == JsonToken.NULL) {
            jr.nextNull(); return ports
        }
        jr.beginArray()
        while (jr.hasNext()) {
            parsePort(jr)?.let { ports += it }
        }
        jr.endArray()
        return ports
    }

    private fun parsePort(jr: JsonReader): Port? {
        var id: String? = null
        var name: String? = null
        var game: String? = null
        var pkg: String? = null
        var repo: String? = null
        var cover: String? = null
        jr.beginObject()
        while (jr.hasNext()) {
            when (jr.nextName()) {
                "id" -> id = nextStringOrNull(jr)
                "name" -> name = nextStringOrNull(jr)
                "game" -> game = nextStringOrNull(jr)
                "forks" -> {
                    val first = parseFirstFork(jr)
                    pkg = first?.first
                    repo = first?.second
                }
                "art" -> cover = parseArtCover(jr)
                else -> jr.skipValue()
            }
        }
        jr.endObject()
        val pid = id?.takeIf { it.isNotBlank() } ?: return null
        val pname = name?.takeIf { it.isNotBlank() } ?: pid
        val pgame = game?.takeIf { it.isNotBlank() } ?: pname
        val (verified, localGameId) = verifiedLayer(pkg)
        return Port(pid, pname, pgame, pkg, repo,
            cover?.takeIf { it.isNotBlank() }, verified, localGameId)
    }

    private fun parseFirstFork(jr: JsonReader): Pair<String?, String?>? {
        if (jr.peek() == JsonToken.NULL) {
            jr.nextNull(); return null
        }
        var result: Pair<String?, String?>? = null
        jr.beginArray()
        var first = true
        while (jr.hasNext()) {
            if (first) {
                var pkg: String? = null
                var repo: String? = null
                jr.beginObject()
                while (jr.hasNext()) {
                    when (jr.nextName()) {
                        "package" -> pkg = nextStringOrNull(jr)?.takeIf { it.isNotBlank() }
                        "repo" -> repo = nextStringOrNull(jr)?.takeIf { it.isNotBlank() }
                        else -> jr.skipValue()
                    }
                }
                jr.endObject()
                result = pkg to repo
                first = false
            } else {
                jr.skipValue()
            }
        }
        jr.endArray()
        return result
    }

    private fun parseArtCover(jr: JsonReader): String? {
        if (jr.peek() == JsonToken.NULL) {
            jr.nextNull(); return null
        }
        var cover: String? = null
        jr.beginObject()
        while (jr.hasNext()) {
            if (jr.nextName() == "cover") cover = nextStringOrNull(jr)
            else jr.skipValue()
        }
        jr.endObject()
        return cover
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

    private fun coverIndexFile(ctx: Context) =
        File(File(ctx.filesDir, "catalog"), "covers.json")

    /** Indice enxuto de capas (otimizacao 23): pacote para URL, com
     *  a mesma validade de 24 h do cache. Com indice fresco a home
     *  nao parseia o catalogo inteiro; sem indice ou vencido, cai
     *  no carregamento atual e regrava o indice. */
    fun covers(ctx: Context): Map<String, String> {
        val index = coverIndexFile(ctx)
        if (index.exists() &&
            System.currentTimeMillis() - index.lastModified() < CACHE_MAX_AGE_MS) {
            try {
                val o = JSONObject(index.readText())
                val map = mutableMapOf<String, String>()
                val keys = o.keys()
                while (keys.hasNext()) {
                    val k = keys.next()
                    o.optString(k).takeIf { it.isNotBlank() }?.let { map[k] = it }
                }
                if (map.isNotEmpty()) return map
            } catch (_: Exception) {
            }
        }
        val map = load(ctx).ports.mapNotNull { port ->
            val pkg = port.androidPackage?.takeIf { it.isNotBlank() }
            val url = port.coverUrl?.takeIf { it.isNotBlank() }
            if (pkg != null && url != null) pkg to url else null
        }.toMap()
        if (map.isNotEmpty()) {
            try {
                writeAtomic(index, JSONObject(map).toString())
            } catch (_: Exception) {
            }
        }
        return map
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
