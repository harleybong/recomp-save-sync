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
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.graphics.ColorUtils
import coil.load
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

/** Tela principal — cartões por jogo, sem log técnico aqui.
 *
 *  Só o essencial em cada cartão: nome, estado, último sync e o botão
 *  "Sincronizar agora". O resto (ligação, backups, registro, adicionar
 *  jogo) vive em telas secundárias. Mesma identidade visual do Windows
 *  (cores em res/values/colors.xml, tema claro/escuro automático).
 *
 *  IMPORTANTE: ao abrir este app NÃO se sincroniza nada. O sync acontece
 *  (1) ao fechar o jogo, (2) quando um arquivo muda na pasta do save e
 *  fica estável, e (3) quando o PC é descoberto na rede — sempre com o
 *  jogo fechado.
 */
class MainActivity : AppCompatActivity() {

    companion object {
        const val SHIZUKU_REQ = 1001
        const val EXTRA_GAME_ID = "game_id"
        fun prefs(ctx: Context): SharedPreferences =
            ctx.getSharedPreferences("recomp-save-sync", Context.MODE_PRIVATE)
    }

    private lateinit var gamesContainer: LinearLayout

    /** Capas dos jogos (1.1.7): pacote Android -> URL da capa
     *  (`art.cover` do Recompa). Carregado em 2º plano por
     *  ensureCovers(); vazio até chegar — o cartão mostra a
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
                RecompaCatalog.load(this).ports.mapNotNull { port ->
                    val pkg = port.androidPackage?.takeIf { it.isNotBlank() }
                    val url = port.coverUrl?.takeIf { it.isNotBlank() }
                    if (pkg != null && url != null) pkg to url else null
                }.toMap()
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
    private lateinit var tvPc: TextView
    private lateinit var tvShizuku: TextView
    private lateinit var tvWifi: TextView
    private lateinit var tvUpdateBanner: TextView
    private lateinit var dotPc: View
    private lateinit var dotShizuku: View
    private lateinit var swDailySync: Switch
    private lateinit var tvLastDailySync: TextView

    private var games: List<GameProfile> = emptyList()

    // Verificação de atualização já disparada nesta sessão (1.1.0):
    // a tela principal verifica no máximo uma vez por dia (ver
    // UpdateChecker.checkedToday) e uma vez por sessão.
    private var updateCheckStarted = false

    // Sync inicial automático já tentado nesta sessão (por jogo): o
    // auto-envio ao abrir só acontece uma vez — se falhar, o botão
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
                    Toast.makeText(this, "Permissão do Shizuku negada.", Toast.LENGTH_LONG).show()
                }
            }
        }

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        // Recuperação (1.1.0): estados "syncing" órfãos de um
        // processo morto a meio do sync voltam a "pending" — ver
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
        tvPc = findViewById(R.id.tvPc)
        tvShizuku = findViewById(R.id.tvShizuku)
        tvWifi = findViewById(R.id.tvWifi)
        tvUpdateBanner = findViewById(R.id.tvUpdateBanner)
        dotPc = findViewById(R.id.dotPc)
        dotShizuku = findViewById(R.id.dotShizuku)
        swDailySync = findViewById(R.id.swDailySync)
        tvLastDailySync = findViewById(R.id.tvLastDailySync)
        // Sync diário das 06:00 (1.0): o estado é lido ANTES de
        // ligar o ouvinte, para não disparar um agendamento a mais.
        swDailySync.isChecked = DailySyncScheduler.isEnabled(this)
        swDailySync.setOnCheckedChangeListener { _, checked ->
            DailySyncScheduler.setEnabled(this, checked)
            refreshLastDailySync()
        }
        findViewById<Button>(R.id.btnChooseGame).setOnClickListener {
            startActivity(Intent(this, ChooseGameActivity::class.java))
        }
        // Agenda o sync diário se ativado (1.0) — o WorkManager
        // persiste o trabalho entre reinícios, por isso basta
        // garantir o agendamento a cada abertura do app.
        DailySyncScheduler.ensureScheduled(this)
        // Descoberta periódica (1.1.0, recuperação): rede de
        // segurança do serviço — ver DiscoveryWorker.
        DiscoveryScheduler.ensureScheduled(this)

        findViewById<View>(R.id.cardConnection).setOnClickListener {
            startActivity(Intent(this, ConnectionActivity::class.java))
        }
        findViewById<Button>(R.id.btnAddGame).setOnClickListener {
            startActivity(Intent(this, AddGameActivity::class.java))
        }
        // Barra flutuante (1.1.7): Início é a aba ativa aqui.
        BottomNav.bind(this, BottomNav.Tab.HOME)
        SupportSection.bind(this)
        // Apoie o projeto (1.1.10): seção no fim da tela.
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
        // processo inteiro morria antes de qualquer UI aparecer —
        // exatamente o crash "fechou logo ao abrir". Se o serviço
        // falhar agora, o app abre do mesmo jeito e o sync manual
        // continua funcionando; o motivo fica no Registro.
        Handler(Looper.getMainLooper()).postDelayed({ startMonitorService() }, 800)
        // Ao abrir este app NÃO se sincroniza nada (ver comentário da classe).
    }

    /** Arranca o serviço de monitoramento — sem nunca derrubar o app.
     *  Correção (1.1.6): com o modo "só o PC dispara" ligado, o
     *  serviço nem é arrancado — arrancá-lo para ele se parar logo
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

    override fun onResume() {
        super.onResume()
        // Se a abertura anterior terminou em crash, o motivo já está
        // guardado em arquivo — mostra na tela Registro (sem travar
        // esta tela se algo aqui falhar).
        try {
            CrashLog.lastCrash()?.let { crash ->
                LogStore.log("Último fechamento com erro (ver Registro):")
                LogStore.log(crash.lineSequence().firstOrNull() ?: "erro desconhecido")
            }
        } catch (_: Exception) {
        }
        try {
            games = GameProfiles.load(prefs(this))
            // Deteção automática (1.0): jogos de recomp instalados
            // entram sozinhos na lista (ver autoDetectGames).
            autoDetectGames()
            refreshConnection()
            refreshLastDailySync()
            renderGames()
            // A deteção completa de instalado (pasta via Shizuku) corre
            // em 2º plano e redesenha a home quando chega — sem ela, um
            // jogo que sincroniza podia ficar escondido (1.1.1).
            refreshInstalledCache()
            // Atualização (1.1.0): verifica no máximo uma vez por dia.
            checkForUpdates()
            // Se o PC já escolheu/fez o sync inicial, este lado segue
            // a escolha sem voltar a perguntar (marcador do servidor).
            // Correção (2026-12-05, botão "morto"): antes, a tela era
            // redesenhada SEMPRE que o marcador existia — mesmo sem
            // nada ter mudado — e o redesenho destrói e recria o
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
                                "${game.name}: origem celular — a enviar "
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
                "Erro ao abrir: ${e.message ?: "desconhecido"} — tente de novo.",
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
    private fun refreshConnection() {
        val pcIp = prefs(this).getString("pc_ip", "") ?: ""
        if (pcIp.isBlank()) {
            tvPc.text = getString(R.string.status_pc_none)
            dotPc.backgroundTintList = ColorStateList.valueOf(color(R.color.muted))
        } else {
            tvPc.text = getString(R.string.status_pc, pcIp)
            dotPc.backgroundTintList = ColorStateList.valueOf(color(R.color.ok))
        }
        // Estas duas chamadas nunca lançam exceção (ShizukuShell
        // engole os erros do binder), mas se algo inesperado falhar
        // a tela mostra "não está rodando" em vez de fechar o app.
        val running = try { ShizukuShell.isRunning() } catch (_: Exception) { false }
        val permitted = try { ShizukuShell.hasPermission() } catch (_: Exception) { false }
        when {
            !running -> {
                tvShizuku.text = getString(R.string.status_shizuku_off)
                dotShizuku.backgroundTintList = ColorStateList.valueOf(color(R.color.muted))
            }
            !permitted -> {
                tvShizuku.text = getString(R.string.status_shizuku_no_perm)
                dotShizuku.backgroundTintList = ColorStateList.valueOf(color(R.color.warn))
            }
            else -> {
                tvShizuku.text = getString(R.string.status_shizuku_ok)
                dotShizuku.backgroundTintList = ColorStateList.valueOf(color(R.color.ok))
            }
        }
        // Wi-Fi permitida (1.0.1): a linha só aparece quando há
        // redes configuradas — vazio = qualquer rede, sem aviso.
        if (WifiGate.getAllowed(this).isEmpty()) {
            tvWifi.visibility = View.GONE
        } else {
            tvWifi.visibility = View.VISIBLE
            when (WifiGate.status(this)) {
                WifiGate.Status.ALLOWED -> {
                    val ssid = WifiGate.currentSsid(this)
                    tvWifi.text = if (ssid != null) {
                        getString(R.string.wifi_allowed_now, ssid)
                    } else {
                        getString(R.string.wifi_unknown)
                    }
                    tvWifi.setTextColor(color(R.color.secondary))
                }
                WifiGate.Status.NOT_ALLOWED -> {
                    tvWifi.text = getString(R.string.wifi_outside)
                    tvWifi.setTextColor(color(R.color.warn))
                }
                WifiGate.Status.UNKNOWN -> {
                    tvWifi.text = getString(R.string.wifi_unknown)
                    tvWifi.setTextColor(color(R.color.warn))
                }
            }
        }
    }

    private fun color(res: Int): Int = ContextCompat.getColor(this, res)

    /** "Último sync diário: <data/hora>" (1.0) — lido das
     *  SharedPreferences (chave "last_daily_sync", escrita pelo
     *  DailySyncWorker a cada corrida). */
    private fun refreshLastDailySync() {
        val last = prefs(this).getLong(DailySyncScheduler.KEY_LAST_DAILY_SYNC, 0L)
        tvLastDailySync.text = if (last > 0L) {
            val whenText = SimpleDateFormat("dd/MM/yyyy HH:mm", Locale.getDefault())
                .format(Date(last))
            getString(R.string.last_daily_sync, whenText)
        } else {
            getString(R.string.last_daily_sync_never)
        }
    }

    /** Verificação automática de atualização (1.1.0): no máximo
     *  uma vez por dia e uma vez por sessão. Se houver versão nova,
     *  mostra o aviso no topo da tela — o download é nas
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
     *  save a confirmar" e NÃO sincroniza — o cartão mostra porquê.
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
     *  contam como "não verificada" — nunca afirmar compatibilidade
     *  que não foi confirmada. Devolve (texto, cor). */
    private fun compatLabel(entry: RecompDatabase.Entry?): Pair<String, Int> {
        return when {
            entry == null ->
                getString(R.string.compat_unknown) to R.color.warn
            entry.isCompatible ->
                getString(R.string.compat_ok) to R.color.ok
            entry.saveCompatibility == RecompDatabase.COMPAT_PARTIAL ->
                getString(R.string.compat_partial,
                    entry.compatibilityNote ?: "") to R.color.warn
            else -> getString(R.string.compat_unknown) to R.color.warn
        }
    }

    /** Aviso antes de ativar/sincronizar um jogo cuja compatibilidade
     *  do save NÃO está verificada: "o save pode não ser compatível
     *  — confirme o formato antes". Jogos "compatible"/"partial"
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
            + "verificada — a pedir confirmação antes de continuar.")
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.compat_warn_title)
            .setMessage(getString(messageRes, game.name))
            .setPositiveButton(confirmRes) { _, _ -> onConfirm() }
            .setNegativeButton(R.string.btn_cancel, null)
            .show()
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
     *  ainda estiver a ligar) — por isso a cache é preenchida em 2º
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
     *  Shizuku — o mesmo teste que o sync usa. File.exists() NÃO serve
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
     *  em 2º plano — ver isInstalledOnDeviceFull). */
    private fun isInstalledOnDevice(game: GameProfile): Boolean {
        installedCache[game.gameId]?.let { return it }
        return game.androidPackage.isNotBlank() &&
            RecompDatabase.isInstalled(this, game.androidPackage)
    }

    private fun renderGames() {
        gamesContainer.removeAllViews()
        // Home (1.1.1): só os jogos instalados — os não instalados
        // não poluem a home e continuam na biblioteca
        // ("Escolher jogo"). O sync e o resto não mudam.
        val visibleGames = games.filter { isInstalledOnDevice(it) }
        if (visibleGames.isEmpty()) {
            val empty = LayoutInflater.from(this).inflate(
                R.layout.item_game_card, gamesContainer, false)
            empty.findViewById<View>(R.id.btnMenu).visibility = View.GONE
            empty.findViewById<View>(R.id.btnSync).visibility = View.GONE
            empty.findViewById<TextView>(R.id.tvStatus).visibility = View.GONE
            empty.findViewById<View>(R.id.coverFrame).visibility = View.GONE
            empty.findViewById<TextView>(R.id.tvName).text =
                getString(R.string.empty_games_title)
            empty.findViewById<TextView>(R.id.tvLastSync).text =
                getString(R.string.empty_games_text)
            val btn = Button(this).apply {
                text = getString(R.string.btn_add_first_game)
                background = ContextCompat.getDrawable(
                    this@MainActivity, R.drawable.btn_primary)
                setTextColor(color(R.color.accent_fg))
                setOnClickListener {
                    startActivity(Intent(this@MainActivity, AddGameActivity::class.java))
                }
            }
            (empty as LinearLayout).addView(btn)
            gamesContainer.addView(empty)
            return
        }
        // Leveza (1.1.0): uma só leitura do UsageStats por desenho
        // da lista — antes era uma por cartão. O resultado é o
        // mesmo dentro do mesmo desenho (milissegundos).
        val foregroundPkgs = ForegroundCheck.foregroundPackages(
            this, visibleGames.map { it.androidPackage }.toSet())
        for (game in visibleGames) {
            gamesContainer.addView(buildCard(game, foregroundPkgs))
        }
    }

    private fun buildCard(game: GameProfile, foregroundPkgs: Set<String>): View {
        val card = LayoutInflater.from(this).inflate(
            R.layout.item_game_card, gamesContainer, false)
        val dot = card.findViewById<View>(R.id.dotStatus)
        val tvStatus = card.findViewById<TextView>(R.id.tvStatus)
        val tvName = card.findViewById<TextView>(R.id.tvName)
        val tvLast = card.findViewById<TextView>(R.id.tvLastSync)
        val tvNote = card.findViewById<TextView>(R.id.tvNote)
        val btnSync = card.findViewById<Button>(R.id.btnSync)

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
            ivCover.load(coverUrl) {
                crossfade(true)
                transformations(RoundedCornersTransformation(24f))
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
        // estado — o sync não pode correr nesta rede. Só o rótulo
        // muda; a nota e o botão continuam a seguir `status`.
        val wifiBlocked = !WifiGate.isAllowed(this)
        val shownStatus = if (wifiBlocked && status != "open" && status != "syncing") {
            "wifi_off"
        } else status
        val (labelRes, colorRes) = when (shownStatus) {
            "synced" -> R.string.status_synced to R.color.ok
            "syncing" -> R.string.status_syncing to R.color.warn
            "open" -> R.string.status_open to R.color.warn
            "pending" -> R.string.status_pending to R.color.warn
            "awaiting_initial" -> R.string.status_awaiting_initial to R.color.warn
            "error" -> R.string.status_error to R.color.error
            "disabled" -> R.string.status_disabled to R.color.muted
            "wifi_off" -> R.string.status_wifi_off to R.color.warn
            else -> R.string.status_never to R.color.muted
        }
        tvStatus.text = getString(labelRes)
        // Pílula de estado (1.1.0): fundo translúcido da cor do
        // estado + texto na cor sólida — lê-se à primeira vista.
        val pillColor = color(colorRes)
        tvStatus.backgroundTintList = ColorStateList.valueOf(
            ColorUtils.setAlphaComponent(pillColor, 0x33))
        tvStatus.setTextColor(pillColor)
        dot.backgroundTintList = ColorStateList.valueOf(pillColor)

        val last = if (state.lastSync > 0) {
            val whenText = GameSyncState.formatLastSync(state.lastSync)
            val dirText = when (state.direction) {
                "PC" -> getString(R.string.newer_pc)
                "Celular" -> getString(R.string.newer_phone)
                "ambos" -> getString(R.string.newer_both)
                "iguais" -> getString(R.string.newer_equal)
                else -> ""
            }
            "Último sync: $whenText" +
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
            status == "error" && state.message.isNotBlank() -> state.message
            // Jogos detetados sem caminho conhecido (1.0): a nota
            // diz porquê este jogo não sincroniza.
            game.note.isNotBlank() -> game.note
            else -> ""
        }
        if (note.isNotBlank()) {
            tvNote.text = note
            tvNote.visibility = View.VISIBLE
            tvNote.setTextColor(
                color(if (status == "error") R.color.error else R.color.warn))
        } else {
            tvNote.visibility = View.GONE
        }

        // Etiqueta de compatibilidade do save (1.0): em todos os
        // cartões, para o utilizador saber o que pode sincronizar.
        val (compatText, compatColor) = try {
            compatLabel(RecompDatabase.byId(this, game.gameId))
        } catch (_: Exception) {
            getString(R.string.compat_unknown) to R.color.warn
        }
        card.findViewById<TextView>(R.id.tvCompat).apply {
            text = compatText
            setTextColor(color(compatColor))
        }

        // O botão NUNCA fica desativado em silêncio: um botão
        // desativado sem explicação é, por si só, um bug (o Harley
        // tocou no botão "Escolher origem" e não aconteceu nada —
        // nem diálogo, nem toast, nem registro). Por isso o botão
        // fica sempre clicável (exceto a sincronizar) e as recusas
        // são explicadas com Toast em syncNow(); o motivo (jogo
        // aberto, Shizuku, PC) também aparece na nota do cartão.
        // O texto diz a ação real: se a origem já é este celular,
        // o botão ENVIA o save — não volta a "escolher".
        val canSync = game.enabled && status != "syncing"
        btnSync.isEnabled = canSync
        btnSync.alpha = if (canSync) 1.0f else 0.5f
        btnSync.text = when {
            status == "syncing" -> getString(R.string.sync_running)
            status == "awaiting_initial" &&
                initial.source == InitialSync.SOURCE_ANDROID ->
                getString(R.string.btn_send_phone)
            status == "awaiting_initial" &&
                initial.source == InitialSync.SOURCE_PC ->
                getString(R.string.btn_sync_now)
            status == "awaiting_initial" -> getString(R.string.btn_choose_initial)
            else -> getString(R.string.btn_sync_now)
        }
        btnSync.setOnClickListener {
            // Registar o toque PRIMEIRO: se tudo o que vem a seguir
            // falhar, o Registro prova que o botão foi tocado.
            LogStore.log("Botão tocado (${game.name}): estado inicial="
                + "${initial.state} origem=${initial.source} "
                + "jogo em primeiro plano=${ForegroundCheck.isForeground(this, game.androidPackage)}")
            syncNow(game)
        }

        card.findViewById<View>(R.id.btnMenu).setOnClickListener { anchor ->
            showMenu(anchor, game)
        }
        return card
    }

    private fun showMenu(anchor: View, game: GameProfile) {
        val menu = PopupMenu(this, anchor)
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
                .setTitle(R.string.reset_initial_title)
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
                .show()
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
                .setTitle(R.string.remove_title)
                .setMessage(getString(R.string.remove_message, game.name))
                .setPositiveButton(R.string.remove_confirm) { _, _ ->
                    GameProfiles.save(prefs(this),
                        games.filter { it.gameId != game.gameId })
                    games = GameProfiles.load(prefs(this))
                    renderGames()
                }
                .setNegativeButton(R.string.btn_cancel, null)
                .show()
            true
        }
        menu.show()
    }

    // -- sync inicial -----------------------------------------------------
    /** Pergunta de qual aparelho vem o save do primeiro sync. O save do
     *  outro lado fica em backup — nada é apagado sem backup. Depois
     *  desta escolha, os syncs voltam à regra normal (mtime vence). */
    private fun showInitialChooser(game: GameProfile) {
        LogStore.log("A abrir o seletor da origem do primeiro sync "
            + "(${game.name}).")
        try {
            androidx.appcompat.app.AlertDialog.Builder(this)
                .setTitle(R.string.initial_title)
                .setMessage(getString(R.string.initial_message))
                .setPositiveButton(R.string.initial_from_phone) { _, _ ->
                    onInitialChosen(game, InitialSync.SOURCE_ANDROID)
                }
                .setNegativeButton(R.string.initial_from_pc) { _, _ ->
                    onInitialChosen(game, InitialSync.SOURCE_PC)
                }
                .setNeutralButton(R.string.btn_cancel, null)
                .show()
        } catch (e: Exception) {
            // Um seletor que não abre e não diz nada é o bug do botão
            // "morto": regista e explica, em vez de falhar em silêncio.
            LogStore.log("Não consegui abrir o seletor: ${e.message}")
            Toast.makeText(this,
                "Não consegui abrir o seletor (${e.message}).",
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
            // O primeiro sync é feito no PC — este lado só espera.
            Toast.makeText(this, R.string.initial_chosen_pc, Toast.LENGTH_LONG).show()
            LogStore.log("${game.name}: sync inicial — origem: PC.")
            renderGames()
            return
        }
        // Origem celular: envia o save deste celular já agora.
        runInitialSync(game, source)
    }

    /** Executa o sync inicial forçado (origem celular) numa thread.
     *  Com auto=true (envio automático ao abrir), as recusas vão só
     *  para o Registro em vez de Toast — senão o utilizador levaria
     *  com um Toast a cada abertura do app.
     *
     *  Correção (2026-12-05, 0.1.6 — sync pendurado): em 0.1.5 o
     *  Registro parava em "a enviar o save deste celular" e nada
     *  mais acontecia, nem erro. Duas falhas explicam o quadro:
     *  (1) o ramo de ping falhado NÃO registava nada — punha o
     *  estado em "error" em silêncio, por isso o toque seguinte
     *  não via "syncing" e recomeçava tudo, em loop; (2) o
     *  listFiles/upload via Shizuku podia bloquear sem prazo nem
     *  rasto. Agora: trava única (SyncInProgress) partilhada com o
     *  serviço, log de cada passo com o código HTTP do ping, e um
     *  watchdog de 60 s que nunca deixa o sync pendurado em
     *  silêncio — expira, regista a última etapa e põe o cartão
     *  em erro com o motivo. */
    private fun runInitialSync(game: GameProfile, source: String,
                               auto: Boolean = false) {
        // Wi-Fi permitida (1.0.1): também vale para o sync inicial
        // (manual ou automático) — sem Toast no automático, só
        // uma linha no Registro.
        if (!WifiGate.isAllowed(this)) {
            if (auto) {
                LogStore.log("${game.name}: sync inicial adiado — "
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
        // seus early-returns enquanto o manual ainda corria — e o
        // toque seguinte recomeçava do zero.
        val lockToken = SyncInProgress.tryAcquire(game.gameId)
        if (lockToken == null) {
            LogStore.log("${game.name}: sync inicial já em curso — "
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
            val msg = "Jogo aberto — o sync inicial espera ele fechar."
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
        // e põe o cartão em erro com a última etapa — nunca mais um
        // sync pendurado em silêncio. O worker só aplica o resultado
        // se a trava ainda for a dele (token atual).
        Thread {
            try {
                Thread.sleep(60_000)
            } catch (_: InterruptedException) {
            }
            if (SyncInProgress.release(game.gameId, lockToken)) {
                val step = SyncInProgress.step(game.gameId)
                LogStore.log("${game.name}: tempo esgotado (60 s) no sync "
                    + "inicial — última etapa: $step.")
                runOnUiThread {
                    GameSyncState.setStatus(this, game.gameId, "error",
                        getString(R.string.sync_timeout))
                    renderGames()
                    if (!auto) Toast.makeText(this, R.string.sync_timeout,
                        Toast.LENGTH_LONG).show()
                }
            }
        }.apply { isDaemon = true }.start()
        Thread {
            try {
                SyncInProgress.setStep(game.gameId, "ping ao PC ($host:8765)")
                LogStore.log("${game.name}: a testar a ligação com o PC "
                    + "($host:8765)…")
                val client = SyncClient(host, 8765, token)
                val pingCode = client.pingCode()
                if (pingCode != 200) {
                    // Antes este ramo NÃO registava nada — só punha
                    // "error" em silêncio, e o toque seguinte
                    // recomeçava o sync como se nada tivesse
                    // acontecido. 401 = token diferente nos dois
                    // lados; -1 = PC desligado / outra rede /
                    // firewall a bloquear a porta 8765.
                    val reason = when (pingCode) {
                        401 -> "HTTP 401 — token diferente no celular e no PC"
                        -1 -> "sem ligação — PC desligado, outra rede ou firewall"
                        else -> "HTTP $pingCode"
                    }
                    LogStore.log("${game.name}: PC sem resposta no ping "
                        + "($reason).")
                    if (SyncInProgress.release(game.gameId, lockToken)) {
                        runOnUiThread {
                            GameSyncState.setStatus(this, game.gameId, "error",
                                if (pingCode == 401) getString(R.string.sync_pc_token)
                                else getString(R.string.sync_pc_no_answer))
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
                SyncInProgress.setStep(game.gameId,
                    "listar saves via Shizuku (${game.androidSavePath})")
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
                        + "tempo esgotado — resultado ignorado.")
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
                val msg = (e.message ?: "erro desconhecido").take(120)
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
                LogStore.log("Origem celular — a enviar o save.")
                runInitialSync(game, InitialSync.SOURCE_ANDROID)
                return
            }
            // Origem PC: vê se o PC já fez o sync inicial; se sim,
            // segue o sync normal, senão espera pelo PC.
            LogStore.log("Origem PC — a verificar se o PC já fez "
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
            LogStore.log("${game.name}: sync manual recusado — "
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
                getString(R.string.note_game_open))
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
                            getString(R.string.sync_pc_no_answer))
                        renderGames()
                        Toast.makeText(this, R.string.sync_pc_no_answer,
                            Toast.LENGTH_LONG).show()
                    }
                    return@Thread
                }
                val engine = SyncEngine(game, client) { LogStore.log(it) }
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
            } catch (e: Exception) {
                runOnUiThread {
                    GameSyncState.setStatus(this, game.gameId, "error",
                        getString(R.string.sync_failed))
                    renderGames()
                    Toast.makeText(this, R.string.sync_failed,
                        Toast.LENGTH_LONG).show()
                }
                LogStore.log("${game.name}: erro no sync manual: ${e.message}")
            }
        }.start()
    }
}
