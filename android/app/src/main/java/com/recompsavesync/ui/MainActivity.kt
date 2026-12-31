package com.recompsavesync.ui

import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.GridLayout
import android.widget.ScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.TextView
import android.widget.Toast
import androidx.core.content.ContextCompat
import androidx.core.graphics.ColorUtils
import coil.load
import coil.request.CachePolicy
import coil.size.Dimension
import coil.size.Precision
import coil.size.Scale
import coil.transform.RoundedCornersTransformation
import com.recompsavesync.BuildConfig
import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.sync.CrashLog
import com.recompsavesync.sync.DailySyncScheduler
import com.recompsavesync.sync.DiscoveryScheduler
import com.recompsavesync.sync.ForegroundCheck
import com.recompsavesync.sync.GameMonitorService
import com.recompsavesync.sync.GameProfile
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.GameSyncState
import com.recompsavesync.sync.InitialSync
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.NOTE_SAVE_PATH_UNVERIFIED
import com.recompsavesync.sync.ThemeHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.RecompDatabase
import com.recompsavesync.sync.RecompaCatalog
import com.recompsavesync.sync.SyncClient
import com.recompsavesync.sync.SyncEngine
import com.recompsavesync.sync.SyncInProgress
import com.recompsavesync.sync.UpdateChecker
import com.recompsavesync.sync.WifiGate
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import rikka.shizuku.Shizuku

/** Tela principal - cartões por jogo, sem log técnico aqui.
 *
 *  Só o essencial em cada cartão: nome, estado, último sync e o botão
 *  "Sincronizar agora". O resto (ligação, backups, registro, adicionar
 *  jogo) vive em telas secundárias. Mesma identidade visual do Windows
 *  (cores em res/values/colors.xml, tema claro/escuro automático).
 *
 *  IMPORTANTE: ao abrir este app NÃO se sincroniza nada. O sync acontece
 *  (1) ao fechar o jogo, (2) quando um arquivo muda na pasta do save e
 *  fica estável, e (3) quando o PC é descoberto na rede - sempre com o
 *  jogo fechado.
 */
class MainActivity : BaseActivity() {
    override val navDest: NavDest = NavDest.HOME

    companion object {
        const val SHIZUKU_REQ = 1001
        const val EXTRA_GAME_ID = "game_id"
        const val EXTRA_OPEN_SYNC_SHEET = "open_sync_sheet"
        const val EXTRA_SCROLL_GAMES = "scroll_games"
        const val EXTRA_SHORTCUT_DEST = "shortcut_dest"
        fun prefs(ctx: Context): SharedPreferences =
            ctx.getSharedPreferences("recomp-save-sync", Context.MODE_PRIVATE)
    }

    private lateinit var gamesContainer: GridLayout

    /** Capas dos jogos (1.1.7): pacote Android -> URL da capa
     *  (`art.cover` do Recompa). Carregado em 2º plano por
     *  ensureCovers(); vazio até chegar - o cartão mostra a
     *  inicial do jogo nesse caso. */
    private var coverByPackage: Map<String, String> = emptyMap()
    private var coversLoading = false

    /** Carrega o catálogo em 2º plano e redesenha a home quando
     *  as capas chegarem. Nunca bloqueia a abertura: sem rede, o
     *  catálogo em cache ou embutido não tem capa e os cartões
     *  ficam com a inicial. */
    private fun ensureCovers() {
        if (coverByPackage.isNotEmpty() || coversLoading) return
        coversLoading = true
        Thread {
            val map = try {
                RecompaCatalog.covers(this)
            } catch (_: Exception) {
                emptyMap()
            }
            runOnUiThread {
                coversLoading = false
                if (map.isNotEmpty()) {
                    coverByPackage = map
                    renderGames()
                }
            }
        }.start()
    }
    private lateinit var tvPcPill: TextView
    private lateinit var tvShizukuWarn: TextView
    private lateinit var tvWifi: TextView
    private lateinit var tvUpdateBanner: TextView
    private lateinit var tvStatLastSync: TextView
    private lateinit var tvStatGames: TextView
    private lateinit var tvStatCatalog: TextView
    private lateinit var btnSyncNow: Button
    private lateinit var btnSyncHome: Button
    private lateinit var homeSection: View
    private lateinit var gamesSection: View
    private lateinit var recentContainer: LinearLayout
    private lateinit var tvHomeStateIcon: TextView
    private lateinit var tvHomeStateTitle: TextView
    private lateinit var tvHomeStateSub: TextView
    private lateinit var tvPc: TextView
    private lateinit var tvShizuku: TextView
    private lateinit var dotPc: View
    private lateinit var dotShizuku: View

    /** Cartao selecionado (contorno no acento): o botao grande
     *  sincroniza este jogo. Toque num cartao seleciona. */
    private var selectedGameId: String? = null
    private var catalogCount: Int = 0

    private var games: List<GameProfile> = emptyList()

    // Verificação de atualização já disparada nesta sessão (1.1.0):
    // a tela principal verifica no máximo uma vez por dia (ver
    // UpdateChecker.checkedToday) e uma vez por sessão.
    private var updateCheckStarted = false

    // Sync inicial automático já tentado nesta sessão (por jogo): o
    // auto-envio ao abrir só acontece uma vez - se falhar, o botão
    // manual continua a funcionar e o serviço tenta de novo. Limpo
    // quando o sync inicial fica feito ou a escolha é apagada.
    private val autoInitialStarted = mutableSetOf<String>()

    private val permListener =
        Shizuku.OnRequestPermissionResultListener { _, grantResult ->
            runOnUiThread {
                if (grantResult == PackageManager.PERMISSION_GRANTED) {
                    LogStore.log("Permissão do Shizuku concedida.")
                    refreshConnection()
                } else {
                    Toast.makeText(this, R.string.toast_shizuku_denied, Toast.LENGTH_LONG).show()
                }
            }
        }


    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        // Recuperação (1.1.0): estados "syncing" órfãos de um
        // processo morto a meio do sync voltam a "pending" - ver
        // GameSyncState.resetStaleSyncing.
        try {
            val configured = GameProfiles.load(prefs(this))
            GameSyncState.resetStaleSyncing(
                this, configured.map { it.gameId })
        } catch (_: Exception) {
        }
        // Migração 0.1.6: instalações antigas guardaram o caminho
        // errado do save (".../files/data/save/user"); reescreve
        // para ".../files/save/user" sem o Harley ter de redigitar.
        try {
            GameProfiles.migrateWrongAndroidPaths(prefs(this)).forEach { name ->
                LogStore.log("$name: caminho do save corrigido para "
                    + "…/files/save/user (o caminho antigo não existe "
                    + "no port Android).")
            }
        } catch (_: Exception) {
        }
        gamesContainer = findViewById(R.id.gamesContainer)
        tvPcPill = findViewById(R.id.tvPcPill)
        tvShizukuWarn = findViewById(R.id.tvShizukuWarn)
        tvWifi = findViewById(R.id.tvWifi)
        tvUpdateBanner = findViewById(R.id.tvUpdateBanner)
        tvStatLastSync = findViewById(R.id.tvStatLastSync)
        tvStatGames = findViewById(R.id.tvStatGames)
        tvStatCatalog = findViewById(R.id.tvStatCatalog)
        btnSyncNow = findViewById(R.id.btnSyncNow)
        btnSyncHome = findViewById(R.id.btnSyncHome)
        homeSection = findViewById(R.id.homeSection)
        gamesSection = findViewById(R.id.gamesSection)
        recentContainer = findViewById(R.id.recentContainer)
        tvHomeStateIcon = findViewById(R.id.tvHomeStateIcon)
        tvHomeStateTitle = findViewById(R.id.tvHomeStateTitle)
        tvHomeStateSub = findViewById(R.id.tvHomeStateSub)
        tvPc = findViewById(R.id.tvPc)
        tvShizuku = findViewById(R.id.tvShizuku)
        dotPc = findViewById(R.id.dotPc)
        dotShizuku = findViewById(R.id.dotShizuku)
        findViewById<View>(R.id.cardConnection).setOnClickListener {
            startActivity(Intent(this, ConnectionActivity::class.java))
        }
        // Cartoes de estado: 2 por linha no celular, 4 no tablet.
        findViewById<GridLayout>(R.id.stateGrid).columnCount =
            if (isTabletWidth()) 4 else 2
        bindThemePills()
        tvPcPill.setOnClickListener {
            startActivity(Intent(this, ConnectionActivity::class.java))
        }
        val onSyncButton = View.OnClickListener {
            val game = games.firstOrNull { it.gameId == selectedGameId }
            if (game != null) {
                LogStore.log("Botao Sincronizar agora tocado (${game.name}).")
                syncNow(game)
            } else {
                openSyncSheet()
            }
        }
        btnSyncNow.setOnClickListener(onSyncButton)
        btnSyncHome.setOnClickListener(onSyncButton)
        // Agenda o sync diário se ativado (1.0) - o WorkManager
        // persiste o trabalho entre reinícios, por isso basta
        // garantir o agendamento a cada abertura do app.
        DailySyncScheduler.ensureScheduled(this)
        // Descoberta periódica (1.1.0, recuperação): rede de
        // segurança do serviço - ver DiscoveryWorker.
        DiscoveryScheduler.ensureScheduled(this)

        // Capas dos jogos (1.1.7): carrega o catálogo em 2º plano
        // e redesenha quando as capas chegarem.
        ensureCovers()
        // Aviso de atualização (1.1.0): abre as Configurações,
        // onde está o download.
        tvUpdateBanner.setOnClickListener {
            startActivity(Intent(this, SettingsActivity::class.java))
        }

        try {
            Shizuku.addRequestPermissionResultListener(permListener)
        } catch (e: Exception) {
            LogStore.log("Não consegui registrar o ouvinte do Shizuku: ${e.message}")
        }
        // O bind do Shizuku regista cada passo no Registro: em 0.1.5
        // o UserService podia não ligar e o sync ficava pendurado
        // sem uma linha a dizer onde (ver ShizukuShell.logger).
        ShizukuShell.logger = { LogStore.log(it) }
        // O bind do Shizuku nunca pode derrubar a abertura do app:
        // sem Shizuku rodando (ou sem permissão) ele só não liga e a
        // tela mostra "Shizuku não está rodando".
        try {
            ShizukuShell.bindAsync()
        } catch (e: Exception) {
            LogStore.log("Shizuku: não consegui ligar (${e.message}).")
        }
        // O serviço em 2º plano (sync automático) só arranca DEPOIS
        // que a tela já apareceu, e com try/catch: na 0.1.0 ele era
        // iniciado direto no onCreate, e se o Android recusasse o
        // foreground service (ForegroundServiceStartNotAllowedException
        // no Android 14+/One UI, ou startForeground falhando), o
        // processo inteiro morria antes de qualquer UI aparecer -
        // exatamente o crash "fechou logo ao abrir". Se o serviço
        // falhar agora, o app abre do mesmo jeito e o sync manual
        // continua funcionando; o motivo fica no Registro.
        savedInstanceState?.getInt("scroll_y", 0)?.takeIf { it > 0 }?.let { y ->
            findViewById<ScrollView>(R.id.scrollHome)?.post {
                findViewById<ScrollView>(R.id.scrollHome)?.scrollTo(0, y)
            }
        }
        handleShortcutIntent(intent)
        Handler(Looper.getMainLooper()).postDelayed({ startMonitorService() }, 800)
        // Ao abrir este app NÃO se sincroniza nada (ver comentário da classe).
    }

    /** Arranca o serviço de monitoramento - sem nunca derrubar o app.
     *  Correção (1.1.6): com o modo "só o PC dispara" ligado, o
     *  serviço nem é arrancado - arrancá-lo para ele se parar logo
     *  dá ForegroundServiceDidNotStartInTimeException e fecha o app
     *  (crash 07/12 14:41:57). A visita periódica ao PC
     *  (DiscoveryWorker) continua a fazer o sync. O modo só manual
     *  (1.1.9) segue a mesma regra: nada em 2º plano. */
    private fun startMonitorService() {
        if (DiscoveryScheduler.isPcTriggerMode(this) ||
            DiscoveryScheduler.isManualOnlyMode(this)) return
        try {
            ContextCompat.startForegroundService(
                this, Intent(this, GameMonitorService::class.java))
        } catch (e: Exception) {
            LogStore.log(
                "Serviço em 2º plano não iniciou (${e.javaClass.simpleName}: " +
                    "${e.message}). O sync manual continua funcionando; " +
                    "o sync automático volta quando reabrir o app.")
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleShortcutIntent(intent)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt("scroll_y",
            findViewById<ScrollView>(R.id.scrollHome)?.scrollY ?: 0)
    }

    override fun onNavReselect() {
        findViewById<ScrollView>(R.id.scrollHome)?.smoothScrollTo(0, 0)
    }

    /** Inicio e Meus jogos sao secoes da mesma tela: a home nao
     *  mostra jogos, os cartoes vivem so em Meus jogos. A aba
     *  destacada acompanha (ver BaseActivity.navActive). */
    fun showSection(dest: NavDest) {
        navActiveOverride = dest
        val gamesVisible = dest == NavDest.GAMES
        homeSection.visibility = if (gamesVisible) View.GONE else View.VISIBLE
        gamesSection.visibility = if (gamesVisible) View.VISIBLE else View.GONE
        AppNav.rebind(this)
        findViewById<ScrollView>(R.id.scrollHome)?.scrollTo(0, 0)
    }

    override fun onBackCustom(): Boolean {
        if (gamesSection.visibility == View.VISIBLE) {
            showSection(NavDest.HOME)
            return true
        }
        return false
    }

    private fun dpPx(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    /** Pilulas Claro, Escuro e OLED da previa: a ativa ganha fundo
     *  suave e contorno no acento; tocar troca e recria a tela. */
    private fun bindThemePills() {
        val pills = listOf(
            R.id.pillThemeLight to ThemeHelper.THEME_LIGHT,
            R.id.pillThemeDark to ThemeHelper.THEME_DARK,
            R.id.pillThemeOled to ThemeHelper.THEME_OLED,
        )
        val current = ThemeHelper.current(this)
        for ((id, mode) in pills) {
            val pill = findViewById<TextView>(id)
            val active = mode == current
            pill.setBackgroundResource(
                if (active) R.drawable.theme_pill_active
                else R.drawable.theme_pill_inactive)
            pill.setTextColor(color(
                if (active) R.attr.appAccent else R.attr.appSecondary))
            pill.isSelected = active
            pill.setOnClickListener {
                if (mode != ThemeHelper.current(this)) {
                    ThemeHelper.set(this, mode)
                    LogStore.log("Tema alterado para: $mode")
                    recreate()
                }
            }
        }
    }

    /** Atalho por funcao: valida o estado, nunca sincroniza sozinho. */
    private fun handleShortcutIntent(intent: Intent?) {
        if (intent == null) return
        if (intent.getBooleanExtra(EXTRA_SCROLL_GAMES, false)) {
            intent.removeExtra(EXTRA_SCROLL_GAMES)
            findViewById<ScrollView>(R.id.scrollHome)?.post {
                showSection(NavDest.GAMES)
            }
            return
        }
        if (intent.getBooleanExtra(EXTRA_OPEN_SYNC_SHEET, false)) {
            intent.removeExtra(EXTRA_OPEN_SYNC_SHEET)
            findViewById<ScrollView>(R.id.scrollHome)?.post { openSyncSheet() }
            return
        }
        when (intent.getStringExtra(EXTRA_SHORTCUT_DEST)) {
            "sync" -> {
                intent.removeExtra(EXTRA_SHORTCUT_DEST)
                val state = NavContext.read(this)
                when {
                    !state.paired -> {
                        Toast.makeText(this, R.string.shortcut_warn_pair,
                            Toast.LENGTH_LONG).show()
                        startActivity(Intent(this, ConnectionActivity::class.java))
                    }
                    state.gameRunning -> Toast.makeText(this,
                        R.string.shortcut_warn_open, Toast.LENGTH_LONG).show()
                    else -> findViewById<ScrollView>(R.id.scrollHome)
                        ?.post { openSyncSheet() }
                }
            }
            "pair" -> {
                intent.removeExtra(EXTRA_SHORTCUT_DEST)
                startActivity(Intent(this, ConnectionActivity::class.java))
            }
            "history" -> {
                intent.removeExtra(EXTRA_SHORTCUT_DEST)
                startActivity(Intent(this, LogActivity::class.java))
            }
            "games" -> intent.removeExtra(EXTRA_SHORTCUT_DEST)
        }
    }

    /** Escolha do jogo a sincronizar quando nenhum cartao esta
     *  selecionado: tocar num jogo chama o mesmo syncNow dele. */
    fun openSyncSheet() {
        val foreground = ForegroundCheck.foregroundPackages(
            this, games.map { it.androidPackage }.toSet())
        val eligible = mutableListOf<GameProfile>()
        val reasons = mutableListOf<String>()
        for (game in games) {
            val reason = when {
                !isInstalledOnDevice(game) -> R.string.sync_reason_not_installed
                !game.enabled -> R.string.sync_reason_disabled
                game.androidPackage in foreground -> R.string.sync_reason_open
                SyncInProgress.isRunning(game.gameId) -> R.string.sync_reason_syncing
                else -> null
            }
            if (reason == null) eligible += game
            else reasons += "${game.name}: ${getString(reason)}"
        }
        val builder = androidx.appcompat.app.AlertDialog.Builder(this)
        if (eligible.isEmpty()) {
            builder.setMessage(
                (listOf(getString(R.string.sync_sheet_empty)) + reasons)
                    .joinToString("\n"))
                .setPositiveButton(android.R.string.ok, null)
        } else {
            builder.setItems(eligible.map { it.name }.toTypedArray()) { _, which ->
                syncNow(eligible[which])
            }.setNegativeButton(R.string.btn_cancel, null)
        }
        builder.showWithClose(R.string.select_save)
    }

    override fun onResume() {
        super.onResume()
        // Se a abertura anterior terminou em crash, o motivo já está
        // guardado em arquivo - mostra na tela Registro (sem travar
        // esta tela se algo aqui falhar).
        try {
            CrashLog.lastCrash()?.let { crash ->
                LogStore.log("Último fechamento com erro (ver Registro):")
                LogStore.log(crash.lineSequence().firstOrNull() ?: getString(R.string.error_unknown))
            }
        } catch (_: Exception) {
        }
        try {
            games = GameProfiles.load(prefs(this))
            // Deteção automática (1.0): jogos de recomp instalados
            // entram sozinhos na lista (ver autoDetectGames).
            autoDetectGames()
            refreshConnection()
            renderGames()
            // A deteção completa de instalado (pasta via Shizuku) corre
            // em 2º plano e redesenha a home quando chega - sem ela, um
            // jogo que sincroniza podia ficar escondido (1.1.1).
            refreshInstalledCache()
            // Atualização (1.1.0): verifica no máximo uma vez por dia.
            checkForUpdates()
            // Se o PC já escolheu/fez o sync inicial, este lado segue
            // a escolha sem voltar a perguntar (marcador do servidor).
            // Correção (2026-12-05, botão "morto"): antes, a tela era
            // redesenhada SEMPRE que o marcador existia - mesmo sem
            // nada ter mudado - e o redesenho destrói e recria o
            // cartão por baixo do dedo do utilizador, engolindo o
            // toque. Agora só se redesenha se o estado efetivo mudou.
            // E se a origem for este celular, o envio do save arranca
            // sozinho (uma vez), em vez de esperar que o utilizador
            // descubra o botão certo.
            Thread {
                var changed = false
                val toAutoSend = mutableListOf<GameProfile>()
                for (game in games) {
                    val before = InitialSync.localStatus(this, game.gameId)
                    val server = InitialSync.refreshFromServer(this, game.gameId)
                    val after = InitialSync.localStatus(this, game.gameId)
                    if (server != null && after != before) changed = true
                    if (after.state == InitialSync.AWAITING &&
                        after.source == InitialSync.SOURCE_ANDROID &&
                        autoInitialStarted.add(game.gameId)
                    ) {
                        toAutoSend += game
                    }
                }
                if (changed || toAutoSend.isNotEmpty()) {
                    runOnUiThread {
                        if (changed) renderGames()
                        for (game in toAutoSend) {
                            LogStore.log(
                                "${game.name}: origem celular - a enviar "
                                + "o save automaticamente.")
                            runInitialSync(game, InitialSync.SOURCE_ANDROID,
                                auto = true)
                        }
                    }
                }
            }.start()
        } catch (e: Exception) {
            LogStore.log("Erro ao abrir a tela principal: ${e.message}")
            Toast.makeText(this,
                getString(R.string.toast_open_failed,
                    e.message ?: getString(R.string.error_unknown)),
                Toast.LENGTH_LONG).show()
        }
    }

    override fun onDestroy() {
        try {
            Shizuku.removeRequestPermissionResultListener(permListener)
        } catch (_: Exception) {
        }
        super.onDestroy()
    }

    // -- ligação --------------------------------------------------------
    /** Pilula do cabecalho: PC conectado ou nao, toque abre a tela
     *  de ligacao. O Shizuku so aparece como aviso quando falta,
     *  para a home ficar identica a previa no estado normal. */
    private fun refreshConnection() {
        val pcIp = prefs(this).getString("pc_ip", "") ?: ""
        if (pcIp.isBlank()) {
            tvPcPill.text = getString(R.string.pc_not_connected)
            tvPcPill.setBackgroundResource(R.drawable.pill_warn_soft)
            tvPcPill.setTextColor(color(R.attr.appWarn))
            tvPc.text = getString(R.string.status_pc_none)
            dotPc.backgroundTintList =
                android.content.res.ColorStateList.valueOf(color(R.attr.appMuted))
        } else {
            tvPcPill.text = getString(R.string.pc_connected)
            tvPcPill.setBackgroundResource(R.drawable.pill_accent_soft)
            tvPcPill.setTextColor(color(R.attr.appAccent))
            tvPc.text = getString(R.string.status_pc, pcIp)
            dotPc.backgroundTintList =
                android.content.res.ColorStateList.valueOf(color(R.attr.appOk))
        }
        tvPcPill.contentDescription = tvPcPill.text
        // Estas duas chamadas nunca lançam exceção (ShizukuShell
        // engole os erros do binder), mas se algo inesperado falhar
        // a tela mostra "não está rodando" em vez de fechar o app.
        val running = try { ShizukuShell.isRunning() } catch (_: Exception) { false }
        val permitted = try { ShizukuShell.hasPermission() } catch (_: Exception) { false }
        tvShizukuWarn.visibility = View.GONE
        when {
            !running -> {
                tvShizuku.text = getString(R.string.status_shizuku_off)
                dotShizuku.backgroundTintList =
                    android.content.res.ColorStateList.valueOf(color(R.attr.appMuted))
            }
            !permitted -> {
                tvShizuku.text = getString(R.string.status_shizuku_no_perm)
                dotShizuku.backgroundTintList =
                    android.content.res.ColorStateList.valueOf(color(R.attr.appWarn))
            }
            else -> {
                tvShizuku.text = getString(R.string.status_shizuku_ok)
                dotShizuku.backgroundTintList =
                    android.content.res.ColorStateList.valueOf(color(R.attr.appOk))
            }
        }
        // Wi-Fi específicas (1.0.1; interruptor na 3.0.1): a linha
        // só aparece com o interruptor ligado e o sync pausado
        // nesta rede - desligado, a lista guardada não barra nada.
        if (!WifiGate.isSpecificOnly(this)) {
            tvWifi.visibility = View.GONE
        } else {
            when (WifiGate.status(this)) {
                WifiGate.Status.ALLOWED -> tvWifi.visibility = View.GONE
                WifiGate.Status.NOT_ALLOWED -> {
                    tvWifi.visibility = View.VISIBLE
                    tvWifi.text = getString(
                        if (WifiGate.getAllowed(this).isEmpty()) {
                            R.string.wifi_status_empty
                        } else {
                            R.string.wifi_outside
                        })
                    tvWifi.setTextColor(color(R.attr.appWarn))
                }
                WifiGate.Status.UNKNOWN -> {
                    tvWifi.visibility = View.VISIBLE
                    tvWifi.text = getString(R.string.wifi_unknown)
                    tvWifi.setTextColor(color(R.attr.appWarn))
                }
            }
        }
    }

    private fun color(attr: Int): Int = ThemeHelper.color(this, attr)

    /** Verificação automática de atualização (1.1.0): no máximo
     *  uma vez por dia e uma vez por sessão. Se houver versão nova,
     *  mostra o aviso no topo da tela - o download é nas
     *  Configurações. */
    private fun checkForUpdates() {
        if (updateCheckStarted || UpdateChecker.checkedToday(this)) return
        updateCheckStarted = true
        Thread {
            try {
                val release = UpdateChecker.latest()
                UpdateChecker.markChecked(this)
                if (release != null &&
                    UpdateChecker.isNewer(BuildConfig.VERSION_NAME, release.version)
                ) {
                    runOnUiThread {
                        tvUpdateBanner.text = getString(
                            R.string.update_available_banner, release.version)
                        tvUpdateBanner.visibility = View.VISIBLE
                    }
                    LogStore.log("Atualização disponível: ${release.tag}")
                }
            } catch (_: Exception) {
            }
        }.start()
    }

    // -- deteção automática de jogos de recomp (1.0) --------------------
    /** Corre no onResume (e por isso também ao abrir o app).
     *  Compara os pacotes instalados com a base de dados de recomps
     *  e adiciona os que ainda não estão configurados. Idempotente:
     *  um jogo já na lista (pelo id ou pelo pacote) nunca é
     *  adicionado duas vezes. Com caminho do save conhecido, entra
     *  ativado e pede o sync inicial como qualquer jogo novo; sem
     *  caminho conhecido, entra DESATIVADO com a nota "caminho do
     *  save a confirmar" e NÃO sincroniza - o cartão mostra porquê.
     *  O Wind Waker pré-configurado já está na lista, por isso não
     *  é duplicado. Nunca lança exceção (a deteção não pode impedir
     *  a tela de abrir). */
    private fun autoDetectGames() {
        try {
            val entries = RecompDatabase.load(this)
            if (entries.isEmpty()) return
            val configuredIds = games.map { it.gameId }.toSet()
            val configuredPkgs = games.map { it.androidPackage }
                .filter { it.isNotBlank() }.toSet()
            val updated = games.toMutableList()
            var changed = false
            for (entry in entries) {
                val pkg = entry.androidPackage ?: continue
                if (entry.id in configuredIds || pkg in configuredPkgs) continue
                if (!RecompDatabase.isInstalled(this, pkg)) continue
                if (entry.hasKnownSavePath) {
                    updated += RecompDatabase.toGameProfile(entry, enabled = true)
                    LogStore.log("Jogo detectado e adicionado: ${entry.name}")
                } else {
                    updated += RecompDatabase.toGameProfile(entry, enabled = false)
                    LogStore.log("Jogo detectado (caminho do save a "
                        + "confirmar): ${entry.name}")
                }
                changed = true
            }
            if (changed) {
                GameProfiles.save(prefs(this), updated)
                games = updated
            }
        } catch (_: Exception) {
        }
    }

    // -- compatibilidade do save PC ↔ Android (1.0) ----------------------
    /** Etiqueta de compatibilidade de um jogo, vinda da base de
     *  dados pelo gameId. Jogos fora da base (adicionados à mão)
     *  contam como "não verificada" - nunca afirmar compatibilidade
     *  que não foi confirmada. Devolve (texto, cor). */
    private fun compatLabel(entry: RecompDatabase.Entry?): Pair<String, Int> {
        return when {
            entry == null ->
                getString(R.string.compat_unknown) to R.attr.appWarn
            entry.isCompatible ->
                getString(R.string.compat_ok) to R.attr.appOk
            entry.saveCompatibility == RecompDatabase.COMPAT_PARTIAL ->
                getString(R.string.compat_partial,
                    entry.compatibilityNote ?: "") to R.attr.appWarn
            else -> getString(R.string.compat_unknown) to R.attr.appWarn
        }
    }

    /** Aviso antes de ativar/sincronizar um jogo cuja compatibilidade
     *  do save NÃO está verificada: "o save pode não ser compatível
     *  - confirme o formato antes". Jogos "compatible"/"partial"
     *  passam direto; o utilizador pode confirmar ("Entendo, … mesmo
     *  assim") ou cancelar. */
    private fun confirmUnknownCompat(
        game: GameProfile,
        confirmRes: Int,
        messageRes: Int,
        onConfirm: () -> Unit,
    ) {
        val entry = try {
            RecompDatabase.byId(this, game.gameId)
        } catch (_: Exception) {
            null
        }
        val unknown = entry == null || entry.isUnknownCompatibility
        if (!unknown) {
            onConfirm()
            return
        }
        LogStore.log("${game.name}: compatibilidade do save não "
            + "verificada - a pedir confirmação antes de continuar.")
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setMessage(getString(messageRes, game.name))
            .setPositiveButton(confirmRes) { _, _ -> onConfirm() }
            .setNegativeButton(R.string.btn_cancel, null)
            .showWithClose(R.string.compat_warn_title)
    }

    private fun setGameEnabled(game: GameProfile, enabled: Boolean) {
        val updated = game.copy(enabled = enabled)
        GameProfiles.save(prefs(this), games.map {
            if (it.gameId == game.gameId) updated else it
        })
        games = GameProfiles.load(prefs(this))
        renderGames()
    }

    // -- cartões dos jogos ----------------------------------------------
    /** Cache da deteção de instalado por jogo (ver refreshInstalledCache).
     *  A verificação da pasta de saves via Shizuku não pode correr na
     *  thread principal (ShizukuShell.getService lança logo se o serviço
     *  ainda estiver a ligar) - por isso a cache é preenchida em 2º
     *  plano e a home redesenha-se quando chega. Sem cache, usa-se só
     *  a verificação do pacote (rápida e segura na thread principal). */
    private var installedCache: Map<String, Boolean> = emptyMap()

    /** Recalcula em 2º plano que jogos estão instalados e redesenha a
     *  home quando termina. Chamado no onResume (depois do primeiro
     *  desenho, que usa só o pacote) e sempre que a lista muda. */
    private fun refreshInstalledCache() {
        val snapshot = games.toList()
        Thread {
            val result = snapshot.associate { game ->
                game.gameId to isInstalledOnDeviceFull(game)
            }
            runOnUiThread {
                installedCache = result
                renderGames()
            }
        }.start()
    }

    /** Deteção completa de instalado (só fora da thread principal).
     *  Instalado = pacote instalado OU pasta de saves existente via
     *  Shizuku - o mesmo teste que o sync usa. File.exists() NÃO serve
     *  aqui: no Android 13+ uma app não vê dentro de Android/data de
     *  outra app, por isso devolvia sempre falso e a home escondia
     *  jogos que sincronizam (ex.: Wind Waker, 1.1.1). Nunca lança
     *  exceção: sem Shizuku ou sem pasta, conta como não instalado. */
    private fun isInstalledOnDeviceFull(game: GameProfile): Boolean {
        if (game.androidPackage.isNotBlank() &&
            RecompDatabase.isInstalled(this, game.androidPackage)
        ) return true
        if (game.androidSavePath.isBlank()) return false
        return try {
            ShizukuShell.folderExists(game.androidSavePath)
        } catch (_: Exception) {
            false
        }
    }

    /** Home (1.1.1): o jogo está instalado neste aparelho?
     *  Usa a cache do refreshInstalledCache quando existe; sem ela,
     *  só a verificação do pacote (a pasta via Shizuku é verificada
     *  em 2º plano - ver isInstalledOnDeviceFull). */
    private fun isInstalledOnDevice(game: GameProfile): Boolean {
        installedCache[game.gameId]?.let { return it }
        return game.androidPackage.isNotBlank() &&
            RecompDatabase.isInstalled(this, game.androidPackage)
    }

    private var lastRenderSignature: String? = null

    /** Quatro cartoes de estado e botao grande da previa, com
     *  valores reais: ultimo sync, jogos ativos, tamanho do
     *  catalogo e backup antes de gravar. O botao some sem par ou
     *  com jogo rodando (barra inteligente) e nunca fica desativado
     *  em silencio: recusas sao explicadas em syncNow(). */
    private fun refreshStats(
        visibleGames: List<GameProfile>, paired: Boolean,
        foregroundPkgs: Set<String>,
    ) {
        val lastSync = visibleGames.maxOfOrNull {
            GameSyncState.load(this, it.gameId).lastSync
        } ?: 0L
        tvStatLastSync.text = if (lastSync > 0L) {
            val lang = resources.configuration.locales[0].language
            val timePattern = if (lang == "en") "h:mm a" else "HH'h'mm"
            val time = SimpleDateFormat(timePattern, Locale.getDefault())
                .format(Date(lastSync))
            val dayMs = 24L * 60 * 60 * 1000
            val startToday = java.util.Calendar.getInstance().apply {
                set(java.util.Calendar.HOUR_OF_DAY, 0)
                set(java.util.Calendar.MINUTE, 0)
                set(java.util.Calendar.SECOND, 0)
                set(java.util.Calendar.MILLISECOND, 0)
            }.timeInMillis
            when {
                lastSync >= startToday -> getString(R.string.stat_today, time)
                lastSync >= startToday - dayMs ->
                    getString(R.string.stat_yesterday, time)
                else -> SimpleDateFormat("dd/MM HH:mm", Locale.getDefault())
                    .format(Date(lastSync))
            }
        } else {
            getString(R.string.stat_never)
        }
        tvStatGames.text = visibleGames.count { it.enabled }.toString()
        if (catalogCount <= 0) {
            catalogCount = try {
                RecompDatabase.load(this).size
            } catch (_: Exception) {
                0
            }
        }
        tvStatCatalog.text = if (catalogCount > 0) {
            getString(R.string.stat_ports, catalogCount)
        } else {
            "-"
        }
        val gameRunning = visibleGames.any {
            it.enabled && it.androidPackage in foregroundPkgs
        }
        val syncing = visibleGames.any {
            SyncInProgress.isRunning(it.gameId) ||
                GameSyncState.load(this, it.gameId).status == "syncing"
        }
        val state = NavState(paired, gameRunning, syncing, awaiting = false)
        val syncVisible = navSyncVisible(state) && visibleGames.isNotEmpty()
        btnSyncNow.visibility = if (syncVisible) View.VISIBLE else View.GONE
        btnSyncHome.visibility = if (syncVisible) View.VISIBLE else View.GONE
        refreshHomeState(visibleGames, paired, gameRunning, syncing)
        refreshRecent(visibleGames, foregroundPkgs)
        val selected = visibleGames.firstOrNull { it.gameId == selectedGameId }
        val initial = selected?.let { InitialSync.localStatus(this, it.gameId) }
        btnSyncNow.isEnabled = !syncing
        btnSyncHome.isEnabled = !syncing
        val syncText = when {
            syncing -> getString(R.string.sync_running)
            initial?.state == InitialSync.AWAITING &&
                initial.source == InitialSync.SOURCE_ANDROID ->
                getString(R.string.btn_send_phone)
            initial?.state == InitialSync.PENDING ->
                getString(R.string.btn_choose_initial)
            else -> getString(R.string.btn_sync_now)
        }
        btnSyncNow.text = syncText
        btnSyncHome.text = syncText
    }

    /** Estado geral da home: Tudo em dia verde quando todos os
     *  jogos ativados estao sincronizados; aguardando ambar, jogo
     *  aberto ambar e sem PC ambar nos outros estados. */
    private fun refreshHomeState(
        visibleGames: List<GameProfile>, paired: Boolean,
        gameRunning: Boolean, syncing: Boolean,
    ) {
        val enabled = visibleGames.filter { it.enabled }
        val waiting = enabled.count { game ->
            InitialSync.localStatus(this, game.gameId).state != InitialSync.DONE ||
                GameSyncState.load(this, game.gameId).status != "synced"
        }
        val (title, sub, icon, colorAttr, bgRes) = when {
            !paired -> Quintuple(
                getString(R.string.home_no_pc),
                getString(R.string.home_no_pc_sub),
                "!", R.attr.appWarn, R.drawable.pill_warn_soft)
            gameRunning -> Quintuple(
                getString(R.string.home_game_open),
                getString(R.string.note_game_open),
                "!", R.attr.appWarn, R.drawable.pill_warn_soft)
            syncing -> Quintuple(
                getString(R.string.sync_running),
                getString(R.string.home_waiting_sub, waiting.coerceAtLeast(1)),
                "…", R.attr.appWarn, R.drawable.pill_warn_soft)
            enabled.isEmpty() || waiting == 0 -> Quintuple(
                getString(R.string.home_all_ok),
                getString(R.string.home_all_ok_sub),
                "✓", R.attr.appOk, R.drawable.pill_ok_soft)
            else -> Quintuple(
                getString(R.string.home_waiting),
                getString(R.string.home_waiting_sub, waiting),
                "!", R.attr.appWarn, R.drawable.pill_warn_soft)
        }
        tvHomeStateTitle.text = title
        tvHomeStateSub.text = sub
        tvHomeStateIcon.text = icon
        tvHomeStateIcon.setTextColor(color(colorAttr))
        tvHomeStateIcon.setBackgroundResource(bgRes)
    }

    private data class Quintuple(
        val a: String, val b: String, val c: String,
        val d: Int, val e: Int,
    )

    /** Atividade recente: ultimos jogos pelo sync mais recente,
     *  nome, quando e selo, na mesma linguagem dos cartoes. */
    private fun refreshRecent(
        visibleGames: List<GameProfile>, foregroundPkgs: Set<String>,
    ) {
        recentContainer.removeAllViews()
        val recent = visibleGames
            .sortedByDescending { GameSyncState.load(this, it.gameId).lastSync }
            .take(3)
        if (recent.isEmpty()) {
            recentContainer.addView(TextView(this).apply {
                text = getString(R.string.home_recent_empty)
                textSize = 13f
                setTextColor(color(R.attr.appSecondary))
                setPadding(dpPx(10), dpPx(12), dpPx(10), dpPx(12))
            })
            return
        }
        for (game in recent) {
            val st = GameSyncState.load(this, game.gameId)
            val initial = InitialSync.localStatus(this, game.gameId)
            val status = when {
                !game.enabled -> "disabled"
                game.androidPackage in foregroundPkgs -> "open"
                initial.state != InitialSync.DONE -> "awaiting_initial"
                else -> st.status
            }
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                setPadding(dpPx(10), dpPx(10), dpPx(10), dpPx(10))
            }
            val texts = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(
                    0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            }
            texts.addView(TextView(this).apply {
                text = game.name
                textSize = 14f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(color(R.attr.appText))
            })
            texts.addView(TextView(this).apply {
                text = if (st.lastSync > 0) {
                    getString(R.string.last_sync_at,
                        GameSyncState.formatLastSync(this@MainActivity, st.lastSync))
                } else {
                    getString(R.string.last_sync_never)
                }
                textSize = 12f
                setTextColor(color(R.attr.appSecondary))
            })
            row.addView(texts)
            val (sealRes, sealColor, sealBg) = when (status) {
                "synced" -> Triple(R.string.seal_ok, R.attr.appOk, R.drawable.pill_ok_soft)
                "error" -> Triple(R.string.status_error, R.attr.appError, R.drawable.pill_error_soft)
                "disabled" -> Triple(R.string.status_disabled, R.attr.appMuted, R.drawable.pill_muted_soft)
                "open" -> Triple(R.string.status_open, R.attr.appWarn, R.drawable.pill_warn_soft)
                else -> Triple(R.string.seal_wait, R.attr.appWarn, R.drawable.pill_warn_soft)
            }
            row.addView(TextView(this).apply {
                text = getString(sealRes)
                textSize = 12f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(color(sealColor))
                setBackgroundResource(sealBg)
                setPadding(dpPx(10), dpPx(4), dpPx(10), dpPx(4))
            })
            row.setOnClickListener { showSection(NavDest.GAMES) }
            recentContainer.addView(row)
        }
    }

    private fun renderGames() {
        val visibleGames = games.filter { isInstalledOnDevice(it) }
        if (visibleGames.none { it.gameId == selectedGameId }) {
            selectedGameId = (visibleGames.firstOrNull { it.enabled }
                ?: visibleGames.firstOrNull())?.gameId
        }
        val foregroundPkgs = ForegroundCheck.foregroundPackages(
            this, visibleGames.map { it.androidPackage }.toSet())
        val paired = !prefs(this).getString("pc_ip", "").isNullOrBlank()
        val wifiBlocked = !WifiGate.isAllowed(this)
        refreshStats(visibleGames, paired, foregroundPkgs)
        // Microcache do desenho (otimizacao 34): assinatura com jogo,
        // estado, capa, Wi-Fi, idioma e colunas; igual, nao reconstrói.
        val signature = buildString {
            append(gridColumns()).append('|').append(wifiBlocked).append('|')
            append(selectedGameId).append('|').append(paired).append('|')
            append(resources.configuration.locales[0].language).append('|')
            for (game in visibleGames) {
                val st = GameSyncState.load(this@MainActivity, game.gameId)
                val ini = InitialSync.localStatus(this@MainActivity, game.gameId)
                append(game.gameId).append(',').append(game.name).append(',')
                append(game.enabled).append(',').append(st.status).append(',')
                append(st.lastSync).append(',').append(st.direction).append(',')
                append(st.message).append(',').append(st.messageCode).append(',')
                append(ini.state).append(',').append(ini.source).append(',')
                append(game.androidPackage in foregroundPkgs).append(',')
                append(coverByPackage[game.androidPackage]).append(',')
                append(game.note).append(';')
            }
            append(visibleGames.isEmpty())
        }
        if (signature == lastRenderSignature && gamesContainer.childCount > 0) return
        lastRenderSignature = signature
        gamesContainer.removeAllViews()
        gamesContainer.columnCount = gridColumns()
        if (visibleGames.isEmpty()) {
            val empty = LayoutInflater.from(this).inflate(
                R.layout.item_game_card, gamesContainer, false)
            empty.findViewById<View>(R.id.btnMenu).visibility = View.GONE
            empty.findViewById<TextView>(R.id.tvStatus).visibility = View.GONE
            empty.findViewById<View>(R.id.tvSeal).visibility = View.GONE
            empty.findViewById<TextView>(R.id.tvCompat).visibility = View.GONE
            empty.findViewById<View>(R.id.coverFrame).visibility = View.GONE
            empty.findViewById<TextView>(R.id.tvName).text =
                getString(R.string.empty_games_title)
            empty.findViewById<TextView>(R.id.tvLastSync).text =
                getString(R.string.empty_games_text)
            val btn = Button(this).apply {
                text = getString(R.string.btn_add_first_game)
                isAllCaps = false
                background = ContextCompat.getDrawable(
                    this@MainActivity, R.drawable.btn_primary)
                setTextColor(color(R.attr.appOnAccent))
                setOnClickListener {
                    startActivity(Intent(this@MainActivity, AddGameActivity::class.java))
                }
            }
            (empty as LinearLayout).addView(btn)
            gamesContainer.addView(empty, gridParams(0))
            return
        }
        // Compatibilidade uma vez por desenho (otimizacao 34).
        val compatById = try {
            RecompDatabase.load(this).associateBy { it.id }
        } catch (_: Exception) {
            emptyMap()
        }
        visibleGames.forEachIndexed { index, game ->
            val card = buildCard(game, foregroundPkgs, wifiBlocked,
                compatById[game.gameId])
            gamesContainer.addView(card, gridParams(index))
        }
    }

    private fun gridParams(index: Int): GridLayout.LayoutParams {
        val cols = gridColumns()
        return GridLayout.LayoutParams(
            GridLayout.spec(index / cols),
            GridLayout.spec(index % cols, 1f),
        ).apply {
            width = 0
            height = GridLayout.LayoutParams.WRAP_CONTENT
            val m = (6 * resources.displayMetrics.density).toInt()
            setMargins(if (index % cols == 0) 0 else m, 0,
                if (index % cols == cols - 1) 0 else m, m * 2)
        }
    }

    private fun buildCard(
        game: GameProfile, foregroundPkgs: Set<String>,
        wifiBlocked: Boolean, compatEntry: RecompDatabase.Entry?,
    ): View {
        val card = LayoutInflater.from(this).inflate(
            R.layout.item_game_card, gamesContainer, false)
        val tvStatus = card.findViewById<TextView>(R.id.tvStatus)
        val tvName = card.findViewById<TextView>(R.id.tvName)
        val tvLast = card.findViewById<TextView>(R.id.tvLastSync)
        val tvNote = card.findViewById<TextView>(R.id.tvNote)
        // Selecionado ganha o contorno de 2dp da previa; tocar no
        // cartao seleciona o jogo do botao grande.
        val selected = game.gameId == selectedGameId
        card.setBackgroundResource(
            if (selected) R.drawable.game_card_selected
            else R.drawable.game_card_background)
        card.isSelected = selected
        card.setOnClickListener {
            if (selectedGameId != game.gameId) {
                selectedGameId = game.gameId
                lastRenderSignature = null
                renderGames()
            }
        }

        tvName.text = game.name
        // Capa (1.1.7): arte do Recompa por pacote Android; sem
        // capa, a inicial do nome. Se o download falhar, volta
        // para a inicial em vez de deixar o quadrado vazio.
        val ivCover = card.findViewById<ImageView>(R.id.ivCover)
        val tvInitial = card.findViewById<TextView>(R.id.tvInitial)
        tvInitial.text = game.name.firstOrNull()?.uppercase() ?: "?"
        val coverUrl = coverByPackage[game.androidPackage]
        if (coverUrl.isNullOrBlank()) {
            ivCover.visibility = View.GONE
            tvInitial.visibility = View.VISIBLE
        } else {
            tvInitial.visibility = View.GONE
            ivCover.visibility = View.VISIBLE
            // Alta resolução (3.0.1): antes, sem tamanho nem
            // precisão, o Coil amostava a capa em potências de 2
            // (precisão inexata) e podia decodificar ABAIXO do
            // tamanho da moldura larga (86dp de altura por quase
            // toda a largura do cartão), que o centerCrop depois
            // ampliava - capa mole/pixelada. Agora o pedido é no
            // tamanho físico da moldura (largura da tela por
            // coluna, altura de 86dp em px), precisão EXATA para
            // nunca decodificar abaixo dele, ARGB_8888 sem bandas
            // e caches de memória/disco ligados: o disco guarda o
            // original e a nova decodificação sai dele, sem rede.
            // Se a capa de origem for menor que a moldura, o
            // limite passa a ser a origem, não a decodificação.
            val coverWidthPx = (resources.displayMetrics.widthPixels /
                gridColumns()).coerceAtLeast(dpPx(320))
            ivCover.load(coverUrl) {
                size(Dimension.Pixels(coverWidthPx), Dimension.Pixels(dpPx(86)))
                scale(Scale.FILL)
                precision(Precision.EXACT)
                bitmapConfig(android.graphics.Bitmap.Config.ARGB_8888)
                allowHardware(false)
                memoryCachePolicy(CachePolicy.ENABLED)
                diskCachePolicy(CachePolicy.ENABLED)
                crossfade(true)
                transformations(RoundedCornersTransformation(dpPx(13).toFloat()))
                listener(
                    onError = { _, _ ->
                        ivCover.visibility = View.GONE
                        tvInitial.visibility = View.VISIBLE
                    },
                )
            }
        }
        val state = GameSyncState.load(this, game.gameId)
        val isForeground = game.androidPackage in foregroundPkgs
        val initial = InitialSync.localStatus(this, game.gameId)
        // Estado efetivo: jogo aberto passa por cima de tudo (nunca sync).
        // A seguir, o sync inicial: sem escolha, nada sincroniza.
        val status = when {
            !game.enabled -> "disabled"
            isForeground -> "open"
            initial.state != InitialSync.DONE -> "awaiting_initial"
            else -> state.status
        }
        // Fora da Wi-Fi permitida (1.1.0): o cartão mostra-o no
        // estado - o sync não pode correr nesta rede. Só o rótulo
        // muda; a nota e o botão continuam a seguir `status`.
        val shownStatus = if (wifiBlocked && status != "open" && status != "syncing") {
            "wifi_off"
        } else status
        val (labelRes, colorRes) = when (shownStatus) {
            "synced" -> R.string.status_synced to R.attr.appOk
            "syncing" -> R.string.status_syncing to R.attr.appWarn
            "open" -> R.string.status_open to R.attr.appWarn
            "pending" -> R.string.status_pending to R.attr.appWarn
            "awaiting_initial" -> R.string.status_awaiting_initial to R.attr.appWarn
            "error" -> R.string.status_error to R.attr.appError
            "conflict" -> R.string.status_conflict to R.attr.appWarn
            "disabled" -> R.string.status_disabled to R.attr.appMuted
            "wifi_off" -> R.string.status_wifi_off to R.attr.appWarn
            else -> R.string.status_never to R.attr.appMuted
        }
        tvStatus.text = getString(labelRes)
        tvStatus.setTextColor(color(colorRes))

        val last = if (state.lastSync > 0) {
            val whenText = GameSyncState.formatLastSync(this, state.lastSync)
            val dirText = when (state.direction) {
                "PC" -> getString(R.string.newer_pc)
                "Celular" -> getString(R.string.newer_phone)
                "ambos" -> getString(R.string.newer_both)
                "iguais" -> getString(R.string.newer_equal)
                else -> ""
            }
            getString(R.string.last_sync_at, whenText) +
                if (dirText.isNotBlank()) "  ·  $dirText" else ""
        } else {
            getString(R.string.last_sync_never)
        }
        tvLast.text = last

        val note = when {
            isForeground -> getString(R.string.note_game_open)
            status == "awaiting_initial" && initial.source == null ->
                getString(R.string.note_choose_initial)
            status == "awaiting_initial" && initial.source == InitialSync.SOURCE_PC ->
                getString(R.string.note_awaiting_pc)
            status == "awaiting_initial" ->
                getString(R.string.note_awaiting_phone)
            state.messageCode.isNotBlank() -> stateCodeText(state.messageCode)
            status == "error" && state.message.isNotBlank() ->
                legacyStateText(state.message)
            game.note == NOTE_SAVE_PATH_UNVERIFIED ->
                getString(R.string.note_save_path_unverified_long)
            game.note == RecompaCatalog.NOTE_PATH_TO_CONFIRM ->
                getString(R.string.note_path_to_confirm)
            game.note.isNotBlank() -> game.note
            else -> ""
        }
        if (note.isNotBlank()) {
            tvNote.text = note
            tvNote.visibility = View.VISIBLE
            tvNote.setTextColor(
                color(if (status == "error") R.attr.appError else R.attr.appWarn))
        } else {
            tvNote.visibility = View.GONE
        }

        // Etiqueta de compatibilidade do save (1.0): em todos os
        // cartões, para o utilizador saber o que pode sincronizar.
        val (compatText, compatColor) = compatLabel(compatEntry)
        card.findViewById<TextView>(R.id.tvCompat).apply {
            text = compatText
            setTextColor(color(compatColor))
        }

        // Selo da previa: Em dia verde, Aguardando ambar; erro e
        // desativado ganham selo proprio, sem inventar estado.
        val seal = card.findViewById<TextView>(R.id.tvSeal)
        val (sealRes, sealColor, sealBg) = when {
            status == "synced" ->
                Triple(R.string.seal_ok, R.attr.appOk, R.drawable.pill_ok_soft)
            status == "error" ->
                Triple(R.string.status_error, R.attr.appError, R.drawable.pill_error_soft)
            status == "disabled" ->
                Triple(R.string.status_disabled, R.attr.appMuted, R.drawable.pill_muted_soft)
            status == "open" ->
                Triple(R.string.status_open, R.attr.appWarn, R.drawable.pill_warn_soft)
            status == "syncing" ->
                Triple(R.string.sync_running, R.attr.appWarn, R.drawable.pill_warn_soft)
            state.lastSync <= 0L && status != "awaiting_initial" ->
                Triple(R.string.seal_new, R.attr.appWarn, R.drawable.pill_warn_soft)
            else ->
                Triple(R.string.seal_wait, R.attr.appWarn, R.drawable.pill_warn_soft)
        }
        seal.text = getString(sealRes)
        seal.setTextColor(color(sealColor))
        seal.setBackgroundResource(sealBg)

        card.findViewById<View>(R.id.btnMenu).setOnClickListener { anchor ->
            showMenu(anchor, game)
        }
        return card
    }

    private fun stateCodeText(code: String): String = getString(
        when (code) {
            "choose_initial" -> R.string.note_choose_initial
            "awaiting_pc" -> R.string.note_awaiting_pc
            "game_open" -> R.string.note_game_open
            "pc_no_answer" -> R.string.state_pc_no_answer_short
            "sync_failed" -> R.string.state_sync_failed_short
            "sync_timeout" -> R.string.sync_timeout
            "pc_token" -> R.string.sync_pc_token
            else -> R.string.state_sync_failed_short
        })

    /** Mensagem antiga guardada em portugues vira texto do idioma
     *  atual quando reconhecida; o resto mostra como esta. */
    private fun legacyStateText(message: String): String = when (message) {
        "Escolha a origem do primeiro sync." -> getString(R.string.note_choose_initial)
        "Aguardando o PC fazer o primeiro sync." -> getString(R.string.note_awaiting_pc)
        "O jogo está aberto - o sync espera ele fechar.",
        "O jogo está aberto - o sync espera ele fechar." ->
            getString(R.string.note_game_open)
        "PC sem resposta." -> getString(R.string.state_pc_no_answer_short)
        "Não foi possível sincronizar." -> getString(R.string.state_sync_failed_short)
        else -> message
    }

    private fun showMenu(anchor: View, game: GameProfile) {
        val menu = PopupMenu(this, anchor)
        menu.menu.add(getString(R.string.menu_preview)).setOnMenuItemClickListener {
            showSyncPreview(game)
            true
        }
        menu.menu.add(getString(R.string.menu_backups)).setOnMenuItemClickListener {
            startActivity(Intent(this, BackupsActivity::class.java)
                .putExtra(EXTRA_GAME_ID, game.gameId))
            true
        }
        menu.menu.add(getString(R.string.menu_edit)).setOnMenuItemClickListener {
            startActivity(Intent(this, AddGameActivity::class.java)
                .putExtra(EXTRA_GAME_ID, game.gameId))
            true
        }
        menu.menu.add(getString(R.string.menu_reset_initial)).setOnMenuItemClickListener {
            androidx.appcompat.app.AlertDialog.Builder(this)
                .setMessage(getString(R.string.reset_initial_message, game.name))
                .setPositiveButton(R.string.btn_choose_initial) { _, _ ->
                    InitialSync.reset(this, game.gameId)
                    autoInitialStarted.remove(game.gameId)
                    Thread {
                        InitialSync.publishToServer(this, game.gameId, false, null)
                    }.start()
                    LogStore.log("${game.name}: escolha do sync inicial apagada.")
                    renderGames()
                    showInitialChooser(game)
                }
                .setNegativeButton(R.string.btn_cancel, null)
                .showWithClose(R.string.reset_initial_title)
            true
        }
        menu.menu.add(
            if (game.enabled) getString(R.string.menu_disable)
            else getString(R.string.menu_enable),
        ).setOnMenuItemClickListener {
            if (game.enabled) {
                setGameEnabled(game, false)
            } else {
                // A ativar: se a compatibilidade do save não está
                // verificada, avisar primeiro (1.0).
                confirmUnknownCompat(game, R.string.compat_warn_confirm,
                    R.string.compat_warn_message) {
                    setGameEnabled(game, true)
                }
            }
            true
        }
        menu.menu.add(getString(R.string.menu_remove)).setOnMenuItemClickListener {
            androidx.appcompat.app.AlertDialog.Builder(this)
                .setMessage(getString(R.string.remove_message, game.name))
                .setPositiveButton(R.string.remove_confirm) { _, _ ->
                    GameProfiles.save(prefs(this),
                        games.filter { it.gameId != game.gameId })
                    games = GameProfiles.load(prefs(this))
                    renderGames()
                }
                .setNegativeButton(R.string.btn_cancel, null)
                .showWithClose(R.string.remove_title)
            true
        }
        menu.show()
    }

    // -- sync inicial -----------------------------------------------------
    /** Pergunta de qual aparelho vem o save do primeiro sync. O save do
     *  outro lado fica em backup - nada é apagado sem backup. Depois
     *  desta escolha, os syncs voltam à regra normal (mtime vence). */
    private fun showInitialChooser(game: GameProfile) {
        LogStore.log("A abrir o seletor da origem do primeiro sync "
            + "(${game.name}).")
        try {
            androidx.appcompat.app.AlertDialog.Builder(this)
                .setMessage(getString(R.string.initial_message))
                .setPositiveButton(R.string.initial_from_phone) { _, _ ->
                    onInitialChosen(game, InitialSync.SOURCE_ANDROID)
                }
                .setNegativeButton(R.string.initial_from_pc) { _, _ ->
                    onInitialChosen(game, InitialSync.SOURCE_PC)
                }
                .setNeutralButton(R.string.btn_cancel, null)
                .showWithClose(R.string.initial_title)
        } catch (e: Exception) {
            // Um seletor que não abre e não diz nada é o bug do botão
            // "morto": regista e explica, em vez de falhar em silêncio.
            LogStore.log("Não consegui abrir o seletor: ${e.message}")
            Toast.makeText(this,
                getString(R.string.toast_selector_failed, e.message ?: ""),
                Toast.LENGTH_LONG).show()
        }
    }

    private fun onInitialChosen(game: GameProfile, source: String) {
        LogStore.log("${game.name}: origem do primeiro sync escolhida: "
            + if (source == InitialSync.SOURCE_ANDROID) "celular" else "PC")
        InitialSync.choose(this, game.gameId, source)
        Thread {
            InitialSync.publishToServer(this, game.gameId, false, source)
        }.start()
        if (source == InitialSync.SOURCE_PC) {
            // O primeiro sync é feito no PC - este lado só espera.
            Toast.makeText(this, R.string.initial_chosen_pc, Toast.LENGTH_LONG).show()
            LogStore.log("${game.name}: sync inicial - origem: PC.")
            renderGames()
            return
        }
        // Origem celular: envia o save deste celular já agora.
        runInitialSync(game, source)
    }

    /** Executa o sync inicial forçado (origem celular) numa thread.
     *  Com auto=true (envio automático ao abrir), as recusas vão só
     *  para o Registro em vez de Toast - senão o utilizador levaria
     *  com um Toast a cada abertura do app.
     *
     *  Correção (2026-12-05, 0.1.6 - sync pendurado): em 0.1.5 o
     *  Registro parava em "a enviar o save deste celular" e nada
     *  mais acontecia, nem erro. Duas falhas explicam o quadro:
     *  (1) o ramo de ping falhado NÃO registava nada - punha o
     *  estado em "error" em silêncio, por isso o toque seguinte
     *  não via "syncing" e recomeçava tudo, em loop; (2) o
     *  listFiles/upload via Shizuku podia bloquear sem prazo nem
     *  rasto. Agora: trava única (SyncInProgress) partilhada com o
     *  serviço, log de cada passo com o código HTTP do ping, e um
     *  watchdog de 60 s que nunca deixa o sync pendurado em
     *  silêncio - expira, regista a última etapa e põe o cartão
     *  em erro com o motivo. */
    private fun runInitialSync(game: GameProfile, source: String,
                               auto: Boolean = false) {
        // Wi-Fi permitida (1.0.1): também vale para o sync inicial
        // (manual ou automático) - sem Toast no automático, só
        // uma linha no Registro.
        if (!WifiGate.isAllowed(this)) {
            if (auto) {
                LogStore.log("${game.name}: sync inicial adiado - "
                    + "fora da Wi-Fi permitida.")
            } else {
                Toast.makeText(this, R.string.sync_wifi_not_allowed,
                    Toast.LENGTH_LONG).show()
            }
            return
        }
        val host = prefs(this).getString("pc_ip", "")?.trim() ?: ""
        val token = prefs(this).getString("token", "")?.trim() ?: ""
        // Trava única: nunca dois envios do mesmo jogo ao mesmo
        // tempo (toque manual + envio automático + serviço). Sem
        // ela, o serviço repunha "syncing" para "never"/"open" nos
        // seus early-returns enquanto o manual ainda corria - e o
        // toque seguinte recomeçava do zero.
        val lockToken = SyncInProgress.tryAcquire(game.gameId)
        if (lockToken == null) {
            LogStore.log("${game.name}: sync inicial já em curso - "
                + "toque ignorado.")
            if (!auto) Toast.makeText(this, R.string.sync_in_progress,
                Toast.LENGTH_LONG).show()
            return
        }
        if (host.isBlank()) {
            SyncInProgress.release(game.gameId, lockToken)
            val msg = "Falta o IP do PC para o primeiro sync."
            if (auto) LogStore.log("${game.name}: $msg") else
                Toast.makeText(this, R.string.sync_no_pc, Toast.LENGTH_LONG).show()
            return
        }
        if (ForegroundCheck.isForeground(this, game.androidPackage)) {
            SyncInProgress.release(game.gameId, lockToken)
            val msg = "Jogo aberto - o sync inicial espera ele fechar."
            if (auto) LogStore.log("${game.name}: $msg") else
                Toast.makeText(this, R.string.sync_refused_game_open,
                    Toast.LENGTH_LONG).show()
            return
        }
        if (!ShizukuShell.isRunning() || !ShizukuShell.hasPermission()) {
            SyncInProgress.release(game.gameId, lockToken)
            val msg = "Shizuku sem permissão/rodando para o primeiro sync."
            if (auto) LogStore.log("${game.name}: $msg") else
                Toast.makeText(this, R.string.sync_no_shizuku, Toast.LENGTH_LONG).show()
            return
        }
        LogStore.log("${game.name}: a enviar o save deste celular "
            + "(sync inicial, origem: celular).")
        GameSyncState.setStatus(this, game.gameId, "syncing")
        renderGames()
        // Watchdog de 60 s: se o sync não terminar, expira a trava
        // e põe o cartão em erro com a última etapa - nunca mais um
        // sync pendurado em silêncio. O worker só aplica o resultado
        // se a trava ainda for a dele (token atual).
        Thread {
            try {
                Thread.sleep(60_000)
            } catch (_: InterruptedException) {
            }
            if (SyncInProgress.release(game.gameId, lockToken)) {
                val step = SyncInProgress.step(game.gameId)
                    .ifBlank { getString(R.string.sync_step_starting) }
                LogStore.log("${game.name}: tempo esgotado (60 s) no sync "
                    + "inicial - última etapa: $step.")
                runOnUiThread {
                    GameSyncState.setStatus(this, game.gameId, "error",
                        messageCode = "sync_timeout")
                    renderGames()
                    if (!auto) Toast.makeText(this, R.string.sync_timeout,
                        Toast.LENGTH_LONG).show()
                }
            }
        }.apply { isDaemon = true }.start()
        Thread {
            try {
                SyncInProgress.setStep(game.gameId, getString(R.string.sync_step_ping_pc, host))
                LogStore.log("${game.name}: a testar a ligação com o PC "
                    + "($host:8765)…")
                val client = SyncClient(host, 8765, token)
                val pingCode = client.pingCode()
                if (pingCode != 200) {
                    // Antes este ramo NÃO registava nada - só punha
                    // "error" em silêncio, e o toque seguinte
                    // recomeçava o sync como se nada tivesse
                    // acontecido. 401 = token diferente nos dois
                    // lados; -1 = PC desligado / outra rede /
                    // firewall a bloquear a porta 8765.
                    val reason = when (pingCode) {
                        401 -> "HTTP 401 - token diferente no celular e no PC"
                        -1 -> "sem ligação - PC desligado, outra rede ou firewall"
                        else -> "HTTP $pingCode"
                    }
                    LogStore.log("${game.name}: PC sem resposta no ping "
                        + "($reason).")
                    if (SyncInProgress.release(game.gameId, lockToken)) {
                        runOnUiThread {
                            GameSyncState.setStatus(this, game.gameId, "error",
                                messageCode = if (pingCode == 401) "pc_token"
                                    else "pc_no_answer")
                            renderGames()
                            if (!auto) Toast.makeText(this,
                                if (pingCode == 401) R.string.sync_pc_token
                                else R.string.sync_pc_no_answer,
                                Toast.LENGTH_LONG).show()
                        }
                    }
                    return@Thread
                }
                LogStore.log("${game.name}: PC respondeu ao ping (HTTP 200).")
                SyncInProgress.setStep(game.gameId, getString(
                    R.string.sync_step_listing_saves, game.androidSavePath))
                val engine = SyncEngine(game, client) {
                    LogStore.log(it)
                    SyncInProgress.setStep(game.gameId, it)
                }
                engine.syncForced(source)
                if (!SyncInProgress.isRunning(game.gameId)) {
                    // O watchdog já expirou a trava: o resultado
                    // chegou tarde demais e é ignorado (o cartão já
                    // está em erro com a última etapa).
                    LogStore.log("${game.name}: sync terminou depois do "
                        + "tempo esgotado - resultado ignorado.")
                    return@Thread
                }
                InitialSync.markDone(this, game.gameId, source)
                autoInitialStarted.remove(game.gameId)
                Thread {
                    InitialSync.publishToServer(this, game.gameId, true, source)
                }.start()
                SyncInProgress.release(game.gameId, lockToken)
                runOnUiThread {
                    GameSyncState.setSynced(this, game.gameId, engine.lastDirection)
                    renderGames()
                    Toast.makeText(this, R.string.initial_chosen_phone,
                        Toast.LENGTH_LONG).show()
                }
                LogStore.log("${game.name}: sync inicial concluído (origem: celular).")
            } catch (e: Exception) {
                // O motivo vai para o cartão (não só para o Registro):
                // "Não foi possível sincronizar" sem dizer porquê é
                // o mesmo silêncio de antes, com outras palavras.
                val msg = (e.message ?: getString(R.string.error_unknown)).take(120)
                LogStore.log("${game.name}: erro no sync inicial: $msg")
                if (SyncInProgress.release(game.gameId, lockToken)) {
                    runOnUiThread {
                        GameSyncState.setStatus(this, game.gameId, "error", msg)
                        renderGames()
                        if (!auto) Toast.makeText(this, msg,
                            Toast.LENGTH_LONG).show()
                    }
                }
            }
        }.start()
    }


    private fun showSyncPreview(game: GameProfile, known: SyncEngine.Preview? = null) {
        val host = prefs(this).getString("pc_ip", "")?.trim() ?: ""
        val token = prefs(this).getString("token", "")?.trim() ?: ""
        if (host.isBlank()) {
            Toast.makeText(this, R.string.sync_no_pc, Toast.LENGTH_LONG).show()
            return
        }
        Thread {
            try {
                val engine = SyncEngine(game, SyncClient(host, 8765, token),
                    GameSyncState.load(this, game.gameId).lastSync / 1000) { LogStore.log(it) }
                val preview = known ?: engine.preview()
                runOnUiThread { showPreviewDialog(game, preview) }
            } catch (e: Exception) {
                runOnUiThread {
                    Toast.makeText(this, R.string.sync_failed, Toast.LENGTH_LONG).show()
                }
                LogStore.log("${game.name}: previa falhou: ${e.message}")
            }
        }.start()
    }

    private fun showPreviewDialog(game: GameProfile, preview: SyncEngine.Preview) {
        fun size(v: Long?): String {
            val bytes = v ?: 0L
            return if (bytes < 1024) "$bytes B"
            else if (bytes < 1024 * 1024) String.format("%.1f KiB", bytes / 1024.0)
            else String.format("%.1f MiB", bytes / 1048576.0)
        }
        fun whenText(v: Long?): String = if (v == null) "-" else
            java.text.SimpleDateFormat("dd/MM/yyyy HH:mm", java.util.Locale.getDefault())
                .format(java.util.Date(v * 1000))
        val lines = mutableListOf(getString(R.string.preview_body))
        if (preview.items.isEmpty()) lines += getString(R.string.preview_empty)
        preview.items.take(30).forEach { item ->
            lines += when {
                item.conflict -> getString(R.string.preview_conflict, item.rel,
                    size(item.localSize), whenText(item.localMtime),
                    size(item.remoteSize), whenText(item.remoteMtime))
                item.direction == "push" -> getString(R.string.preview_to_pc, item.rel, size(item.localSize))
                else -> getString(R.string.preview_to_phone, item.rel, size(item.remoteSize))
            }
        }
        lines += getString(R.string.preview_equal, preview.equal)
        val builder = androidx.appcompat.app.AlertDialog.Builder(this)
            .setMessage(lines.joinToString("\n\n"))
            .setNeutralButton(R.string.btn_cancel, null)
        if (preview.hasConflicts) {
            builder.setPositiveButton(R.string.preview_use_phone) { _, _ ->
                resolveConflict(game, "android")
            }.setNegativeButton(R.string.preview_use_pc) { _, _ ->
                resolveConflict(game, "pc")
            }
        } else if (preview.items.isNotEmpty()) {
            builder.setPositiveButton(R.string.btn_sync_now) { _, _ -> syncNow(game) }
        }
        builder.showWithClose(getString(R.string.preview_title) + " - " + game.name)
    }

    private fun resolveConflict(game: GameProfile, source: String) {
        val host = prefs(this).getString("pc_ip", "")?.trim() ?: ""
        val token = prefs(this).getString("token", "")?.trim() ?: ""
        GameSyncState.setStatus(this, game.gameId, "syncing")
        renderGames()
        Thread {
            try {
                val engine = SyncEngine(game, SyncClient(host, 8765, token)) { LogStore.log(it) }
                engine.syncForced(source)
                runOnUiThread {
                    GameSyncState.setSynced(this, game.gameId, engine.lastDirection)
                    renderGames()
                    Toast.makeText(this, R.string.sync_done, Toast.LENGTH_LONG).show()
                }
            } catch (e: Exception) {
                runOnUiThread {
                    GameSyncState.setStatus(this, game.gameId, "error", messageCode = "sync_failed")
                    renderGames()
                    Toast.makeText(this, R.string.sync_failed, Toast.LENGTH_LONG).show()
                }
            }
        }.start()
    }

    // -- sync manual ------------------------------------------------------
    private fun syncNow(game: GameProfile) {
        // Compatibilidade não verificada (1.0): avisar antes de
        // sincronizar, seja manual ou via seletor de origem.
        confirmUnknownCompat(game, R.string.compat_warn_sync_confirm,
            R.string.compat_warn_sync_message) {
            syncNowConfirmed(game)
        }
    }

    private fun syncNowConfirmed(game: GameProfile) {
        // Sync inicial por fazer: o botão abre o seletor de origem
        // em vez de sincronizar às cegas.
        val initial = InitialSync.localStatus(this, game.gameId)
        LogStore.log("syncNow (${game.name}): estado inicial="
            + "${initial.state} origem=${initial.source}")
        if (initial.state == InitialSync.PENDING) {
            LogStore.log("A abrir o seletor da origem do primeiro sync.")
            showInitialChooser(game)
            return
        }
        if (initial.state == InitialSync.AWAITING) {
            if (initial.source == InitialSync.SOURCE_ANDROID) {
                LogStore.log("Origem celular - a enviar o save.")
                runInitialSync(game, InitialSync.SOURCE_ANDROID)
                return
            }
            // Origem PC: vê se o PC já fez o sync inicial; se sim,
            // segue o sync normal, senão espera pelo PC.
            LogStore.log("Origem PC - a verificar se o PC já fez "
                + "o primeiro sync.")
            Thread {
                val server = InitialSync.refreshFromServer(this, game.gameId)
                runOnUiThread {
                    if (server?.state == InitialSync.DONE) {
                        // Já confirmado acima: não voltar a pedir o
                        // aviso de compatibilidade aqui.
                        syncNowConfirmed(game)
                    } else {
                        Toast.makeText(this, R.string.initial_waiting_pc,
                            Toast.LENGTH_LONG).show()
                        renderGames()
                    }
                }
            }.start()
            return
        }
        // Wi-Fi permitida (1.0.1): sync manual fora da rede
        // permitida mostra o aviso e não roda.
        if (!WifiGate.isAllowed(this)) {
            Toast.makeText(this, R.string.sync_wifi_not_allowed,
                Toast.LENGTH_LONG).show()
            LogStore.log("${game.name}: sync manual recusado - "
                + "fora da Wi-Fi permitida.")
            return
        }
        val host = prefs(this).getString("pc_ip", "")?.trim() ?: ""
        val token = prefs(this).getString("token", "")?.trim() ?: ""
        if (host.isBlank()) {
            Toast.makeText(this, R.string.sync_no_pc, Toast.LENGTH_LONG).show()
            return
        }
        if (ForegroundCheck.isForeground(this, game.androidPackage)) {
            // Regra de ouro: nunca sincronizar com o jogo aberto.
            Toast.makeText(this, R.string.sync_refused_game_open, Toast.LENGTH_LONG).show()
            GameSyncState.setStatus(this, game.gameId, "open",
                messageCode = "game_open")
            renderGames()
            return
        }
        if (!ShizukuShell.isRunning() || !ShizukuShell.hasPermission()) {
            Toast.makeText(this, R.string.sync_no_shizuku, Toast.LENGTH_LONG).show()
            return
        }
        if (!game.enabled) {
            Toast.makeText(this, R.string.status_disabled, Toast.LENGTH_LONG).show()
            return
        }
        GameSyncState.setStatus(this, game.gameId, "syncing")
        renderGames()
        Thread {
            try {
                val client = SyncClient(host, 8765, token)
                val pingCode = client.pingCode()
                if (pingCode != 200) {
                    // Mesmo silêncio do sync inicial (0.1.6): o ping
                    // falhado punha "error" sem uma linha no Registro.
                    LogStore.log("${game.name}: PC sem resposta no ping "
                        + "(código $pingCode).")
                    runOnUiThread {
                        GameSyncState.setStatus(this, game.gameId, "error",
                            messageCode = "pc_no_answer")
                        renderGames()
                        Toast.makeText(this, R.string.sync_pc_no_answer,
                            Toast.LENGTH_LONG).show()
                    }
                    return@Thread
                }
                val engine = SyncEngine(game, client, GameSyncState.load(this, game.gameId).lastSync / 1000) { LogStore.log(it) }
                engine.sync()
                runOnUiThread {
                    GameSyncState.setSynced(this, game.gameId, engine.lastDirection)
                    renderGames()
                    Toast.makeText(this,
                        if (engine.lastChanged == 0) getString(R.string.sync_nothing)
                        else getString(R.string.sync_done),
                        Toast.LENGTH_LONG).show()
                }
                LogStore.log("${game.name}: sync manual concluído.")
            } catch (e: SyncEngine.ConflictException) {
                runOnUiThread {
                    GameSyncState.setStatus(this, game.gameId, "conflict")
                    renderGames()
                    showPreviewDialog(game, e.preview)
                }
            } catch (e: Exception) {
                runOnUiThread {
                    GameSyncState.setStatus(this, game.gameId, "error",
                        messageCode = "sync_failed")
                    renderGames()
                    Toast.makeText(this, R.string.sync_failed,
                        Toast.LENGTH_LONG).show()
                }
                LogStore.log("${game.name}: erro no sync manual: ${e.message}")
            }
        }.start()
    }
}
