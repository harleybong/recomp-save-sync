package com.recompsavesync.sync

import android.content.Context
import com.recompsavesync.BuildConfig
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/** Atualização automática do app (1.1.0).
 *
 *  Verifica as releases do próprio repositório
 *  (harleybong/recomp-save-sync) pela API pública do GitHub — sem
 *  credencial — e compara a tag com a versão instalada
 *  (BuildConfig.VERSION_NAME). Se houver versão nova, o app oferece
 *  baixar o APK da release e abre o instalador do sistema: sem
 *  root NÃO há instalação silenciosa — o Android pede sempre a
 *  confirmação do utilizador na tela.
 *
 *  A verificação manual vive em Configurações ("Verificar
 *  atualizações"); a tela principal verifica sozinha no máximo uma
 *  vez por dia e mostra um aviso quando há versão nova.
 */
object UpdateChecker {

    private const val LATEST_URL =
        "https://api.github.com/repos/harleybong/recomp-save-sync/releases/latest"
    private const val PREF_LAST_CHECK = "last_update_check"

    data class Release(
        val tag: String,
        val version: String,
        val apkUrl: String?,
        val apkSize: Long,
        val htmlUrl: String,
        val notes: String?,
    )

    /** Última release publicada, ou null (sem rede, sem releases
     *  publicadas ainda, ou erro). Nunca lança exceção. */
    fun latest(): Release? {
        return try {
            val c = URL(LATEST_URL).openConnection() as HttpURLConnection
            c.requestMethod = "GET"
            c.connectTimeout = 15_000
            c.readTimeout = 15_000
            c.setRequestProperty("Accept", "application/vnd.github+json")
            c.setRequestProperty(
                "User-Agent", "Recomp-Save-Sync/${BuildConfig.VERSION_NAME} (Android)")
            if (c.responseCode != 200) {
                c.disconnect()
                return null
            }
            val body = c.inputStream.bufferedReader().use { it.readText() }
            c.disconnect()
            val root = JSONObject(body)
            val tag = root.optString("tag_name").takeIf { it.isNotBlank() } ?: return null
            var apkUrl: String? = null
            var apkSize = 0L
            val assets = root.optJSONArray("assets")
            if (assets != null) {
                for (i in 0 until assets.length()) {
                    val a = assets.getJSONObject(i)
                    if (a.optString("name").endsWith(".apk", ignoreCase = true)) {
                        apkUrl = a.optString("browser_download_url")
                            .takeIf { it.isNotBlank() }
                        apkSize = a.optLong("size", 0L)
                        break
                    }
                }
            }
            Release(
                tag = tag,
                version = tag.trimStart('v', 'V'),
                apkUrl = apkUrl,
                apkSize = apkSize,
                htmlUrl = root.optString("html_url", ""),
                notes = root.optString("body").takeIf { it.isNotBlank() },
            )
        } catch (_: Exception) {
            null
        }
    }

    /** A versão `latest` é mais recente que a instalada?
     *  Compara segmento a segmento ("1.10" > "1.9"); sufixos
     *  como "-beta" contam como anteriores à versão final. */
    fun isNewer(current: String, latest: String): Boolean {
        val cur = current.trim().trimStart('v', 'V')
        val lat = latest.trim().trimStart('v', 'V')
        if (cur == lat) return false
        val curParts = cur.split("-", limit = 2)
        val latParts = lat.split("-", limit = 2)
        val cmp = compareNumeric(curParts[0], latParts[0])
        if (cmp != 0) return cmp < 0
        // Mesma versão base: final > pré-lançamento.
        return curParts.size > 1 && latParts.size == 1
    }

    private fun compareNumeric(a: String, b: String): Int {
        val ap = a.split(".").map { it.toIntOrNull() ?: 0 }
        val bp = b.split(".").map { it.toIntOrNull() ?: 0 }
        val n = maxOf(ap.size, bp.size)
        for (i in 0 until n) {
            val d = (ap.getOrElse(i) { 0 }) - (bp.getOrElse(i) { 0 })
            if (d != 0) return d
        }
        return 0
    }

    /** Baixa o APK da release para o cache. Devolve o arquivo ou
     *  null. Corre numa thread em segundo plano. */
    fun downloadApk(
        ctx: Context, release: Release,
        onProgress: (Int) -> Unit = {},
    ): File? {
        val url = release.apkUrl ?: return null
        return try {
            val c = URL(url).openConnection() as HttpURLConnection
            c.requestMethod = "GET"
            c.connectTimeout = 15_000
            c.readTimeout = 120_000
            c.setRequestProperty(
                "User-Agent", "Recomp-Save-Sync/${BuildConfig.VERSION_NAME} (Android)")
            if (c.responseCode != 200) {
                c.disconnect()
                return null
            }
            val dir = File(ctx.cacheDir, "update").apply { mkdirs() }
            val out = File(dir, "recomp-save-sync-${release.tag}.apk")
            val total = if (release.apkSize > 0) release.apkSize
                else c.contentLengthLong
            var done = 0L
            var lastPct = -1
            c.inputStream.use { input ->
                out.outputStream().use { output ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        output.write(buf, 0, n)
                        done += n
                        if (total > 0) {
                            val pct = (done * 100 / total).toInt()
                            if (pct != lastPct) {
                                lastPct = pct
                                onProgress(pct)
                            }
                        }
                    }
                }
            }
            c.disconnect()
            // Tamanho conferido: download cortado nao abre instalador.
            if (out.length() > 0 &&
                (release.apkSize <= 0 || out.length() == release.apkSize)) out else null
        } catch (_: Exception) {
            null
        }
    }

    /** Já se verificou hoje? (a verificação automática da tela
     *  principal corre no máximo uma vez por dia). */
    fun checkedToday(ctx: Context): Boolean {
        val last = com.recompsavesync.ui.MainActivity.prefs(ctx)
            .getLong(PREF_LAST_CHECK, 0L)
        if (last <= 0L) return false
        val now = System.currentTimeMillis()
        return now - last < 24L * 60 * 60 * 1000
    }

    fun markChecked(ctx: Context) {
        com.recompsavesync.ui.MainActivity.prefs(ctx).edit()
            .putLong(PREF_LAST_CHECK, System.currentTimeMillis()).apply()
    }
}
