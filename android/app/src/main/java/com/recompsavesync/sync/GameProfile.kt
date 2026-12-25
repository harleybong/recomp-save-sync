package com.recompsavesync.sync

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray
import org.json.JSONObject

/** Perfil de jogo — genérico desde o início (espelho de
 *  `profiles.py` da versão antiga em Python).
 *
 *  O app NÃO é só para o Wind Waker: serve para qualquer jogo recompilado
 *  com versão de PC e de Android e save compatível entre as duas. O Wind
 *  Waker HD Recomp é só o primeiro perfil pré-configurado; outros jogos
 *  são adicionados pelo usuário na UI. A lógica de sync é a mesma para
 *  todos — só muda o perfil.
 */
data class GameProfile(
    val gameId: String,
    val name: String,
    /** Caminho absoluto do save no Android (via Shizuku). */
    val androidSavePath: String,
    /** Pacote Android do jogo (para detectar abrir/fechar). */
    val androidPackage: String,
    /** Caminho do save dentro da pasta do jogo no PC. */
    val pcSaveRel: String,
    /** Processos do jogo no Windows (só informativo no Android). */
    val pcProcessNames: List<String> = emptyList(),
    /** Padrões glob dos arquivos a sincronizar ("*" = pasta inteira). */
    val include: List<String> = listOf("*"),
    /** Sync ativado para este jogo? */
    val enabled: Boolean = true,
    /** Nota informativa do perfil (ex.: "caminho do save a
     *  confirmar" nos jogos detetados sem caminho conhecido).
     *  Mostrada no cartão do jogo; não afeta o sync. */
    val note: String = "",
) {
    fun toJson(): JSONObject = JSONObject().apply {
        put("game_id", gameId)
        put("name", name)
        put("android_save_path", androidSavePath)
        put("android_package", androidPackage)
        put("pc_save_rel", pcSaveRel)
        put("pc_process_names", JSONArray(pcProcessNames))
        put("include", JSONArray(include))
        put("enabled", enabled)
        put("note", note)
    }

    companion object {
        fun fromJson(o: JSONObject): GameProfile = GameProfile(
            gameId = o.getString("game_id"),
            name = o.optString("name", o.getString("game_id")),
            androidSavePath = o.optString("android_save_path", ""),
            androidPackage = o.optString("android_package", ""),
            pcSaveRel = o.optString("pc_save_rel", ""),
            pcProcessNames = o.optJSONArray("pc_process_names")?.let { arr ->
                (0 until arr.length()).map { arr.getString(it) }
            } ?: emptyList(),
            include = o.optJSONArray("include")?.let { arr ->
                (0 until arr.length()).map { arr.getString(it) }
            }?.ifEmpty { listOf("*") } ?: listOf("*"),
            enabled = o.optBoolean("enabled", true),
            note = o.optString("note", ""),
        )
    }
}

/** Marcador interno da nota de save nao verificado; o texto
 *  visivel vem de strings nos tres idiomas. */
const val NOTE_SAVE_PATH_UNVERIFIED = "note:save_path_unverified"
private const val NOTE_SAVE_PATH_UNVERIFIED_OLD =
    "Save a confirmar: subdiretório exato dentro de files/ " +
        "ainda não verificado no aparelho. Não ativar sem confirmar."

/** Normaliza um caminho de save: tira espaços nas pontas e os
 *  espaços acidentais à volta das barras — copy/paste quebrado
 *  ("…/Android/ data/ org.wwhdrecomp.app/…") foi a causa real do
 *  primeiro sync falhar no Harley (2026-12-05): a pasta com
 *  espaços não existe, e o "Testar pasta" dizia "0 arquivo(s)".
 *  Nomes de pasta com espaços a meio ("My Games") não são
 *  tocados — só os espaços colados às barras. */
fun normalizeSavePath(path: String): String {
    var p = path.trim()
    p = p.replace(Regex("\\s*/\\s*"), "/")
    p = p.replace(Regex("/{2,}"), "/")
    return p
}
val DEFAULT_GAMES = listOf(
    GameProfile(
        gameId = "windwaker-hd",
        name = "The Legend of Zelda: The Wind Waker HD Recomp",
        androidSavePath = "/storage/emulated/0/Android/data/org.wwhdrecomp.app" +
            "/files/save/user",
        // CORREÇÃO (2026-12-05, 0.1.6): o caminho antigo era
        // ".../files/data/save/user" — copiado do PC, onde o save
        // fica em data/save/user. No port Android do GreenNaugahyde
        // NÃO há o segmento "data/": o save real está em
        // ".../files/save/user" (confirmado pelo Harley: 41 arquivos
        // — cking, cking_pic_order0…, cking_playlog — vistos no
        // Explorer via USB; "Testar pasta" no caminho errado dizia
        // "Pasta OK: 0 arquivo(s)"). Com o caminho errado, o
        // listFiles devolvia lista vazia e o sync inicial "enviava"
        // 0 arquivos — por isso nada chegava ao PC.
        androidPackage = "org.wwhdrecomp.app",
        pcSaveRel = "data/save/user",
        pcProcessNames = listOf("Wind Waker HD.exe", "WindWakerHD.exe", "wind-waker-hd.exe", "wwhd.exe"),
        include = listOf("*"),
    ),
    GameProfile(
        gameId = "breath-of-the-wild",
        name = "The Legend of Zelda: Breath of the Wild (Savage Wind Recomp)",
        // PC: Savage Wind Recomp — savagewind.exe, saves em "save/"
        // ao lado do exe. Android: BOTWRecompAndroid.
        // ATENÇÃO: o subdiretório exato do save dentro de files/
        // ainda NÃO foi confirmado no aparelho — o perfil nasce
        // DESATIVADO. Não ative sem confirmar o subdiretório:
        // sincronizar files/ inteiro copiaria os dados do jogo
        // (~16 GB). Jogo na versão 1.9.0 nos dois lados;
        // compatibilidade do save PC <-> Android ainda não testada.
        androidSavePath = "/storage/emulated/0/Android/data/com.botwrecomp.android" +
            "/files",
        androidPackage = "com.botwrecomp.android",
        pcSaveRel = "save",
        pcProcessNames = listOf("savagewind.exe"),
        include = listOf("*"),
        enabled = false,
        note = NOTE_SAVE_PATH_UNVERIFIED,
    ),
)

/** Perfis persistidos (SharedPreferences "games", JSON). */
object GameProfiles {
    private const val KEY = "games_json"

    /** Caminho errado do Wind Waker nas versões ≤ 0.1.5 (o port
     *  Android não tem o segmento "data/" — ver DEFAULT_GAMES). */
    private const val WRONG_ANDROID_SEGMENT = "/files/data/save/user"
    private const val FIXED_ANDROID_SEGMENT = "/files/save/user"

    /** Migração na atualização: instalações antigas já guardaram o
     *  caminho errado nas SharedPreferences, e o DEFAULT_GAMES
     *  corrigido não as toca (load() devolve o guardado). Reescreve
     *  o caminho e devolve os nomes migrados (para registar no
     *  Registro); sem nada para migrar, devolve lista vazia.
     *  Corrige também os espaços acidentais de copy/paste à volta
     *  das barras ("…/Android/ data/ org…") — foi a causa real do
     *  primeiro sync falhar no Harley (2026-12-05). */
    fun migrateWrongAndroidPaths(prefs: SharedPreferences): List<String> {
        val list = load(prefs)
        val migrated = mutableListOf<String>()
        val fixed = list.map { g ->
            val clean = normalizeSavePath(g.androidSavePath)
                .replace(WRONG_ANDROID_SEGMENT, FIXED_ANDROID_SEGMENT)
            if (clean != g.androidSavePath) {
                migrated += g.name
                g.copy(androidSavePath = clean)
            } else g
        }
        if (migrated.isNotEmpty()) save(prefs, fixed)
        return migrated
    }

    // Cache de perfis (otimizacao 16): chave e o JSON bruto guardado;
    // qualquer gravacao muda o texto e invalida sozinha.
    @Volatile private var cachedRaw: String? = null
    @Volatile private var cachedList: List<GameProfile>? = null

    fun load(prefs: SharedPreferences): List<GameProfile> {
        val raw = prefs.getString(KEY, null) ?: return DEFAULT_GAMES
        cachedList?.takeIf { cachedRaw == raw }?.let { return it }
        val parsed = try {
            val arr = JSONArray(raw)
            val list = (0 until arr.length()).map {
                val g = GameProfile.fromJson(arr.getJSONObject(it))
                if (g.note == NOTE_SAVE_PATH_UNVERIFIED_OLD) {
                    g.copy(note = NOTE_SAVE_PATH_UNVERIFIED)
                } else g
            }
            if (list.isEmpty()) DEFAULT_GAMES else list
        } catch (_: Exception) {
            DEFAULT_GAMES
        }
        cachedRaw = raw
        cachedList = parsed
        return parsed
    }

    fun save(prefs: SharedPreferences, games: List<GameProfile>) {
        // Normaliza os caminhos ao guardar (ver save() acima): um
        // caminho colado com espaços é guardado já limpo.
        val clean = games.map { g ->
            val p = normalizeSavePath(g.androidSavePath)
            if (p != g.androidSavePath) g.copy(androidSavePath = p) else g
        }
        val arr = JSONArray()
        clean.forEach { arr.put(it.toJson()) }
        val raw = arr.toString()
        prefs.edit().putString(KEY, raw).apply()
        cachedRaw = raw
        cachedList = clean
    }

    fun enabled(prefs: SharedPreferences): List<GameProfile> =
        load(prefs).filter { it.enabled }

    fun byId(prefs: SharedPreferences, gameId: String): GameProfile? =
        load(prefs).firstOrNull { it.gameId == gameId }
}
