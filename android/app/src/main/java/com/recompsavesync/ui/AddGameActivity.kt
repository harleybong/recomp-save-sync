package com.recompsavesync.ui

import android.content.Context
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.sync.GameProfile
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.RecompaCatalog
import com.recompsavesync.sync.normalizeSavePath
import java.util.Locale

/** Adicionar/editar um jogo - secções Jogo / Android / PC.
 *  Sem EXTRA_GAME_ID = adicionar; com ele = editar esse jogo. */
class AddGameActivity : BaseActivity() {
    override val navDest: NavDest = NavDest.GAMES
    override val navSecondary: Boolean = true

    private var existing: GameProfile? = null
    private val folderStack = mutableListOf<String>()
    private var folderDialog: androidx.appcompat.app.AlertDialog? = null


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
                Toast.makeText(this, R.string.toast_path_spaces_removed,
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
                // em 0.1.5 as duas davam "Pasta OK: 0 arquivo(s)" -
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

        findViewById<Button>(R.id.btnBrowseFolder).setOnClickListener {
            val start = normalizeSavePath(etAndroidPath.text.toString())
                .ifBlank { "/storage/emulated/0/Android/data" }
            folderStack.clear()
            showFolderBrowser(start, etAndroidPath)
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
            // save a confirmar" - ao guardar com o caminho preenchido,
            // o caminho fica confirmado: o jogo é ativado e a nota sai.
            // Antes, o guardar preservava desativado + nota, por isso
            // "Salvar" não fazia nada de visível: o jogo continuava
            // invisível (e a home nem o mostrava - ver MainActivity).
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

    /** Seletor de pasta via Shizuku: voltar sobe uma pasta por vez
     *  ate a raiz da pilha, depois fecha e devolve o formulario. */
    private fun showFolderBrowser(path: String, target: EditText) {
        Thread {
            val dirs = try {
                ShizukuShell.listDirs(path).sorted()
            } catch (_: Exception) {
                emptyList()
            }
            runOnUiThread {
                val items = mutableListOf<String>()
                if (folderStack.isNotEmpty()) items += getString(R.string.folder_up)
                if (dirs.isEmpty()) items += getString(R.string.folder_empty)
                items += dirs
                folderDialog?.dismiss()
                folderDialog = androidx.appcompat.app.AlertDialog.Builder(this)
                    .setTitle(path)
                    .setItems(items.toTypedArray()) { _, which ->
                        val chosen = items[which]
                        when {
                            chosen == getString(R.string.folder_up) -> {
                                val parent = folderStack.removeAt(folderStack.lastIndex)
                                showFolderBrowser(parent, target)
                            }
                            chosen == getString(R.string.folder_empty) ->
                                showFolderBrowser(path, target)
                            else -> {
                                folderStack += path
                                showFolderBrowser("$path/$chosen", target)
                            }
                        }
                    }
                    .setPositiveButton(R.string.folder_pick_here) { _, _ ->
                        target.setText(path)
                        folderStack.clear()
                    }
                    .setNegativeButton(R.string.btn_cancel) { _, _ ->
                        folderStack.clear()
                    }
                    .setOnKeyListener { _, keyCode, event ->
                        if (keyCode == android.view.KeyEvent.KEYCODE_BACK &&
                            event.action == android.view.KeyEvent.ACTION_UP) {
                            if (folderStack.isNotEmpty()) {
                                val parent = folderStack.removeAt(folderStack.lastIndex)
                                showFolderBrowser(parent, target)
                            } else {
                                folderDialog?.dismiss()
                            }
                            true
                        } else false
                    }
                    .show()
            }
        }.start()
    }

    override fun onBackCustom(): Boolean {
        if (folderDialog?.isShowing == true) {
            if (folderStack.isNotEmpty()) {
                val parent = folderStack.removeAt(folderStack.lastIndex)
                showFolderBrowser(parent, findViewById(R.id.etAndroidPath))
            } else {
                folderDialog?.dismiss()
            }
            return true
        }
        return false
    }
}
