package com.recompsavesync.ui

import android.content.Context
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.sync.GameProfile
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.RecompaCatalog
import com.recompsavesync.sync.normalizeSavePath
import java.util.Locale

/** Adicionar/editar um jogo — secções Jogo / Android / PC.
 *  Sem EXTRA_GAME_ID = adicionar; com ele = editar esse jogo. */
class AddGameActivity : AppCompatActivity() {

    private var existing: GameProfile? = null

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_add_game)

        val gameId = intent.getStringExtra(MainActivity.EXTRA_GAME_ID)
        val games = GameProfiles.load(MainActivity.prefs(this))
        existing = games.firstOrNull { it.gameId == gameId }

        val etName = findViewById<EditText>(R.id.etName)
        val etAndroidPath = findViewById<EditText>(R.id.etAndroidPath)
        val etPackage = findViewById<EditText>(R.id.etPackage)
        val etPcRel = findViewById<EditText>(R.id.etPcRel)
        val etPcProc = findViewById<EditText>(R.id.etPcProc)
        val etInclude = findViewById<EditText>(R.id.etInclude)

        existing?.let { g ->
            findViewById<TextView>(R.id.tvTitle).text = getString(R.string.edit_game_title)
            etName.setText(g.name)
            etAndroidPath.setText(g.androidSavePath)
            etPackage.setText(g.androidPackage)
            etPcRel.setText(g.pcSaveRel)
            etPcProc.setText(g.pcProcessNames.joinToString(", "))
            etInclude.setText(g.include.joinToString(", "))
        } ?: run {
            etPcRel.setText("data/save/user")
            etInclude.setText("*")
        }

        findViewById<Button>(R.id.btnTestFolder).setOnClickListener {
            val rawPath = etAndroidPath.text.toString()
            // Normaliza antes de testar: um caminho colado com
            // espaços ("…/Android/ data/…") testa a pasta errada.
            // Se havia espaços, avisa e corrige o campo.
            val path = normalizeSavePath(rawPath)
            if (path != rawPath.trim()) {
                etAndroidPath.setText(path)
                Toast.makeText(this,
                    "Espaços a mais no caminho removidos.",
                    Toast.LENGTH_LONG).show()
                LogStore.log("Caminho do save corrigido (espaços "
                    + "removidos): $path")
            }
            if (path.isBlank()) {
                Toast.makeText(this, R.string.folder_fail, Toast.LENGTH_LONG).show()
                return@setOnClickListener
            }
            Thread {
                // Distinguir "pasta não existe" de "pasta vazia":
                // em 0.1.5 as duas davam "Pasta OK: 0 arquivo(s)" —
                // foi assim que o caminho errado
                // ".../files/data/save/user" (não existe no port
                // Android) passou por válido.
                val result: Pair<Boolean, Int>? = try {
                    if (!ShizukuShell.folderExists(path)) {
                        Pair(false, -1)
                    } else {
                        Pair(true, ShizukuShell.listFiles(path).size)
                    }
                } catch (_: Exception) {
                    null
                }
                runOnUiThread {
                    when {
                        result == null -> Toast.makeText(this,
                            R.string.folder_fail, Toast.LENGTH_LONG).show()
                        !result.first -> Toast.makeText(this,
                            getString(R.string.folder_missing, path),
                            Toast.LENGTH_LONG).show()
                        else -> Toast.makeText(this,
                            getString(R.string.folder_ok, result.second),
                            Toast.LENGTH_LONG).show()
                    }
                }
            }.start()
        }

        findViewById<Button>(R.id.btnCancel).setOnClickListener { finish() }
        findViewById<Button>(R.id.btnSave).setOnClickListener {
            val name = etName.text.toString().trim()
            if (name.isBlank()) {
                Toast.makeText(this, R.string.need_name, Toast.LENGTH_LONG).show()
                return@setOnClickListener
            }
            val id = existing?.gameId ?: name.lowercase(Locale.US)
                .replace(Regex("[^a-z0-9]+"), "-").trim('-')
            val savedPath = etAndroidPath.text.toString().trim()
            // Confirmar o caminho do save (1.1.1, correção): um jogo
            // vindo do catálogo entra desativado com a nota "caminho do
            // save a confirmar" — ao guardar com o caminho preenchido,
            // o caminho fica confirmado: o jogo é ativado e a nota sai.
            // Antes, o guardar preservava desativado + nota, por isso
            // "Salvar" não fazia nada de visível: o jogo continuava
            // invisível (e a home nem o mostrava — ver MainActivity).
            val pathConfirmed = existing?.note ==
                RecompaCatalog.NOTE_PATH_TO_CONFIRM && savedPath.isNotBlank()
            val profile = GameProfile(
                gameId = id,
                name = name,
                androidSavePath = savedPath,
                androidPackage = etPackage.text.toString().trim(),
                pcSaveRel = etPcRel.text.toString().trim(),
                pcProcessNames = etPcProc.text.toString().split(",")
                    .map { it.trim() }.filter { it.isNotEmpty() },
                include = etInclude.text.toString().split(",")
                    .map { it.trim() }.filter { it.isNotEmpty() }.ifEmpty { listOf("*") },
                enabled = if (pathConfirmed) true else (existing?.enabled ?: true),
                // A nota de deteção ("caminho do save a confirmar")
                // sai quando o caminho é confirmado (ver acima).
                note = if (pathConfirmed) "" else (existing?.note ?: ""),
            )
            val prefs = MainActivity.prefs(this)
            val list = if (existing == null) games + profile
            else games.map { if (it.gameId == existing!!.gameId) profile else it }
            GameProfiles.save(prefs, list)
            LogStore.log("Jogo salvo: ${profile.name}")
            Toast.makeText(this,
                getString(R.string.game_saved, profile.name),
                Toast.LENGTH_LONG).show()
            finish()
        }
    }
}
