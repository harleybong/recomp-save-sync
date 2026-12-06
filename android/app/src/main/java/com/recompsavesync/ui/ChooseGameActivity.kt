package com.recompsavesync.ui

import android.content.Context
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.recompsavesync.R
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.RecompDatabase
import com.recompsavesync.sync.RecompaCatalog
import java.util.Locale

/** Escolher jogo (1.1.0) — catálogo online do Recompa com busca e
 *  selo verificado/não verificado.
 *
 *  O catálogo vem de https://recompa.app/index.json (com fallbacks),
 *  com cache local e fallback para a base embutida de 22 jogos.
 *  O Recompa NÃO registra pastas de save: um jogo do catálogo entra
 *  sempre DESATIVADO, com a nota "caminho do save a confirmar", e
 *  abre a tela de edição para o caminho ser confirmado antes de
 *  qualquer sync. Jogos não verificados mostram o aviso antes.
 */
class ChooseGameActivity : AppCompatActivity() {

    private lateinit var adapter: CatalogAdapter
    private var allPorts: List<RecompaCatalog.Port> = emptyList()

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_choose_game)

        val rv = findViewById<RecyclerView>(R.id.rvGames)
        rv.layoutManager = LinearLayoutManager(this)
        adapter = CatalogAdapter { port -> onPortChosen(port) }
        rv.adapter = adapter

        findViewById<EditText>(R.id.etSearch).addTextChangedListener(
            object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    adapter.filter(s?.toString() ?: "")
                }
            })

        findViewById<Button>(R.id.btnRefresh).setOnClickListener {
            loadCatalog(forceRefresh = true)
        }
        loadCatalog(forceRefresh = false)
    }

    private fun loadCatalog(forceRefresh: Boolean) {
        findViewById<TextView>(R.id.tvStatus).text = getString(R.string.choose_loading)
        Thread {
            val loaded = RecompaCatalog.load(this, forceRefresh)
            runOnUiThread {
                allPorts = loaded.ports
                adapter.setPorts(loaded.ports)
                val count = getString(R.string.choose_count, loaded.ports.size)
                findViewById<TextView>(R.id.tvStatus).text = count
                val source = when (loaded.source) {
                    RecompaCatalog.Source.NETWORK -> getString(R.string.choose_source_network)
                    RecompaCatalog.Source.CACHE -> getString(R.string.choose_source_cache)
                    RecompaCatalog.Source.EMBEDDED -> getString(R.string.choose_source_embedded)
                }
                findViewById<TextView>(R.id.tvSource).text =
                    if (loaded.generatedAt != null) "$source · ${loaded.generatedAt}"
                    else source
                if (loaded.ports.isEmpty()) {
                    Toast.makeText(this, R.string.choose_empty, Toast.LENGTH_LONG).show()
                }
            }
        }.start()
    }

    private fun onPortChosen(port: RecompaCatalog.Port) {
        // Já configurado (pelo id local ou pelo pacote)? Abre a edição.
        val games = GameProfiles.load(MainActivity.prefs(this))
        val existing = games.firstOrNull {
            (port.localGameId != null && it.gameId == port.localGameId) ||
                (port.androidPackage != null && it.androidPackage == port.androidPackage)
        }
        if (existing != null) {
            startActivity(
                android.content.Intent(this, AddGameActivity::class.java)
                    .putExtra(MainActivity.EXTRA_GAME_ID, existing.gameId))
            return
        }
        if (port.verified) {
            addAndEdit(port)
            return
        }
        // Não verificado: avisar que os caminhos precisam de ser
        // confirmados antes de sincronizar.
        LogStore.log("${port.name}: compatibilidade do save não "
            + "verificada — a pedir confirmação antes de adicionar.")
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.choose_unverified_title)
            .setMessage(getString(R.string.choose_unverified_message, port.name))
            .setPositiveButton(R.string.choose_unverified_confirm) { _, _ ->
                addAndEdit(port)
            }
            .setNegativeButton(R.string.btn_cancel, null)
            .show()
    }

    /** Cria o perfil DESATIVADO (sem caminho de save) e abre a
     *  edição para o caminho ser confirmado. */
    private fun addAndEdit(port: RecompaCatalog.Port) {
        val profile = RecompaCatalog.toGameProfile(port)
        val prefs = MainActivity.prefs(this)
        val games = GameProfiles.load(prefs)
        if (games.none { it.gameId == profile.gameId }) {
            GameProfiles.save(prefs, games + profile)
            LogStore.log("Jogo adicionado do catálogo (a confirmar): ${port.name}")
        }
        startActivity(
            android.content.Intent(this, AddGameActivity::class.java)
                .putExtra(MainActivity.EXTRA_GAME_ID, profile.gameId))
    }

    private inner class CatalogAdapter(
        private val onClick: (RecompaCatalog.Port) -> Unit,
    ) : RecyclerView.Adapter<CatalogAdapter.Holder>() {

        private var shown: List<RecompaCatalog.Port> = emptyList()
        private var full: List<RecompaCatalog.Port> = emptyList()

        fun setPorts(ports: List<RecompaCatalog.Port>) {
            full = ports
            shown = ports
            notifyDataSetChanged()
        }

        /** Busca por nome, jogo, id ou pacote — sem acentos e sem
         *  distinguir maiúsculas/minúsculas. */
        fun filter(query: String) {
            val q = normalize(query.trim())
            shown = if (q.isBlank()) full else full.filter { port ->
                normalize(port.name).contains(q) ||
                    normalize(port.game).contains(q) ||
                    normalize(port.id).contains(q) ||
                    normalize(port.androidPackage ?: "").contains(q)
            }
            notifyDataSetChanged()
            findViewById<TextView>(R.id.tvStatus).text =
                getString(R.string.choose_count, shown.size)
        }

        private fun normalize(s: String): String {
            val noAccents = java.text.Normalizer.normalize(s, java.text.Normalizer.Form.NFD)
                .replace(Regex("\\p{Mn}+"), "")
            return noAccents.lowercase(Locale.US)
        }

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val view = LayoutInflater.from(parent.context)
                .inflate(R.layout.item_catalog_game, parent, false)
            return Holder(view)
        }

        override fun onBindViewHolder(holder: Holder, position: Int) {
            holder.bind(shown[position])
        }

        override fun getItemCount(): Int = shown.size

        inner class Holder(view: View) : RecyclerView.ViewHolder(view) {
            private val tvName = view.findViewById<TextView>(R.id.tvName)
            private val tvDetail = view.findViewById<TextView>(R.id.tvDetail)
            private val tvInstalled = view.findViewById<TextView>(R.id.tvInstalled)
            private val tvVerified = view.findViewById<TextView>(R.id.tvVerified)

            fun bind(port: RecompaCatalog.Port) {
                tvName.text = port.name
                val detail = StringBuilder()
                if (port.game != port.name) detail.append(port.game)
                if (port.androidPackage != null) {
                    if (detail.isNotEmpty()) detail.append(" · ")
                    detail.append(port.androidPackage)
                }
                if (port.repo != null) {
                    if (detail.isNotEmpty()) detail.append("\n")
                    detail.append(port.repo)
                }
                tvDetail.text = detail.toString()
                val installed = port.androidPackage?.let {
                    RecompDatabase.isInstalled(this@ChooseGameActivity, it)
                } == true
                tvInstalled.visibility = if (installed) View.VISIBLE else View.GONE
                if (port.verified) {
                    tvVerified.text = getString(R.string.choose_verified)
                    tvVerified.setTextColor(
                        ContextCompat.getColor(this@ChooseGameActivity, R.color.ok))
                } else {
                    tvVerified.text = getString(R.string.choose_unverified)
                    tvVerified.setTextColor(
                        ContextCompat.getColor(this@ChooseGameActivity, R.color.warn))
                }
                itemView.setOnClickListener { onClick(port) }
            }
        }
    }
}
