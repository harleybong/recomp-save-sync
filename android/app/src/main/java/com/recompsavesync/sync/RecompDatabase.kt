package com.recompsavesync.sync

import android.content.Context
import android.content.pm.PackageManager
import org.json.JSONArray
import org.json.JSONObject

/** Base de dados de jogos recompilados (`assets/recomps.json`).
 *
 *  Lista recolhida em 2026-12-05 em quiverlauncher.com e
 *  recomphaven.com. SÓ o Wind Waker HD Recomp está verificado
 *  (pacote e caminho do save confirmados pelo Harley no S25+);
 *  todos os outros têm pacote/caminho a null e `verified=false`.
 *  NÃO inventar nomes de pacote nem caminhos de save: um valor
 *  errado aqui criava um jogo que sincroniza a pasta errada.
 *
 *  Compatibilidade do save (`save_compatibility`): "compatible"
 *  só para o Wind Waker — verificado no primeiro sync
 *  telefone→PC (2026-12-05), mesmos arquivos cking/cking_pic_*
 *  em files/save/user (Android) e data/save/user (PC). Os outros
 *  são "unknown": nem o Quiver nem o RecompHaven dizem nada sobre
 *  compatibilidade do formato do save entre PC e Android, por isso
 *  não se afirma compatibilidade nenhuma — um jogo "unknown" entra
 *  desativado e só sincroniza depois de o utilizador confirmar o
 *  formato (ver MainActivity.confirmUnknownCompatibility).
 */
object RecompDatabase {

    const val COMPAT_COMPATIBLE = "compatible"
    const val COMPAT_PARTIAL = "partial"
    const val COMPAT_UNKNOWN = "unknown"

    data class Entry(
        val id: String,
        val name: String,
        val androidPackage: String?,
        val androidSavePath: String?,
        val pcSaveRel: String?,
        val pcProcessNames: List<String>,
        val source: String,
        val url: String,
        val verified: Boolean,
        val note: String?,
        val saveCompatibility: String,
        val compatibilityNote: String?,
    ) {
        /** Caminho do save conhecido e verificado? */
        val hasKnownSavePath: Boolean
            get() = !androidSavePath.isNullOrBlank()
        val isCompatible: Boolean get() = saveCompatibility == COMPAT_COMPATIBLE
        val isUnknownCompatibility: Boolean get() = saveCompatibility == COMPAT_UNKNOWN
    }

    private var cached: List<Entry>? = null

    /** Lê o JSON dos assets (uma vez por processo; sem rede). */
    @Synchronized
    fun load(ctx: Context): List<Entry> {
        cached?.let { return it }
        val list = try {
            val text = ctx.assets.open("recomps.json").bufferedReader().use { it.readText() }
            val root = JSONObject(text)
            val arr: JSONArray = root.getJSONArray("recomps")
            (0 until arr.length()).map { parse(arr.getJSONObject(it)) }
        } catch (_: Exception) {
            emptyList()
        }
        cached = list
        return list
    }

    private fun parse(o: JSONObject): Entry = Entry(
        id = o.getString("id"),
        name = o.getString("name"),
        androidPackage = o.optString("android_package").takeIf { it.isNotBlank() },
        androidSavePath = o.optString("android_save_path").takeIf { it.isNotBlank() },
        pcSaveRel = o.optString("pc_save_rel").takeIf { it.isNotBlank() },
        pcProcessNames = o.optJSONArray("pc_process_names")?.let { arr ->
            (0 until arr.length()).map { arr.getString(it) }
        } ?: emptyList(),
        source = o.optString("source", ""),
        url = o.optString("url", ""),
        verified = o.optBoolean("verified", false),
        note = o.optString("note").takeIf { it.isNotBlank() },
        saveCompatibility = o.optString("save_compatibility", COMPAT_UNKNOWN)
            .takeIf { it == COMPAT_COMPATIBLE || it == COMPAT_PARTIAL }
            ?: COMPAT_UNKNOWN,
        compatibilityNote = o.optString("compatibility_note").takeIf { it.isNotBlank() },
    )

    fun byId(ctx: Context, id: String): Entry? =
        load(ctx).firstOrNull { it.id == id }

    fun byPackage(ctx: Context, pkg: String): Entry? =
        load(ctx).firstOrNull { it.androidPackage == pkg }

    /** O pacote está instalado neste aparelho? (nunca lança exceção.) */
    fun isInstalled(ctx: Context, pkg: String): Boolean = try {
        ctx.packageManager.getPackageInfo(pkg, 0)
        true
    } catch (_: PackageManager.NameNotFoundException) {
        false
    } catch (_: Exception) {
        false
    }

    /** Converte uma entrada com caminho conhecido num GameProfile
     *  pronto a guardar (o sync inicial continua a pedir a origem,
     *  como qualquer jogo novo). */
    fun toGameProfile(entry: Entry, enabled: Boolean): GameProfile = GameProfile(
        gameId = entry.id,
        name = entry.name,
        androidSavePath = entry.androidSavePath ?: "",
        androidPackage = entry.androidPackage ?: "",
        pcSaveRel = entry.pcSaveRel ?: "",
        pcProcessNames = entry.pcProcessNames,
        include = listOf("*"),
        enabled = enabled,
        note = if (!entry.hasKnownSavePath) "caminho do save a confirmar" else "",
    )
}
