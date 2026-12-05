package com.recompsavesync.sync

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import androidx.core.content.ContextCompat
import com.recompsavesync.ui.MainActivity

/** Portão da Wi-Fi permitida (1.0.1).
 *
 *  O utilizador pode escolher em que rede(s) Wi-Fi o sync pode
 *  correr. Lista vazia = qualquer rede (comportamento de sempre).
 *  Com redes configuradas, fora delas bloqueiam-se: a descoberta
 *  do PC na rede, o sync automático (ao fechar o jogo, por mudança
 *  no save, por descoberta) e o sync diário das 06:00; o sync
 *  manual avisa e não roda.
 *
 *  Ler o SSID no Android 13+ exige a permissão de localização
 *  (ACCESS_FINE_LOCATION): o Android trata o nome da rede como
 *  dado de localização. Sem a permissão — ou sem conseguir ler a
 *  rede — o estado é UNKNOWN, que bloqueia como se estivesse fora
 *  da rede permitida: mais vale não sincronizar numa rede
 *  desconhecida do que sincronizar na rede errada. A localização
 *  não é usada para mais nada, nem é guardada — só o SSID que o
 *  utilizador escolher fica nas SharedPreferences.
 */
object WifiGate {
    const val KEY_ALLOWED_WIFIS = "allowed_wifis"
    const val UNKNOWN_SSID = "<unknown ssid>"

    fun getAllowed(ctx: Context): Set<String> =
        MainActivity.prefs(ctx).getStringSet(KEY_ALLOWED_WIFIS, emptySet())
            ?.toSet() ?: emptySet()

    fun setAllowed(ctx: Context, ssids: Set<String>) {
        MainActivity.prefs(ctx).edit()
            .putStringSet(KEY_ALLOWED_WIFIS, ssids.toSet()).apply()
    }

    fun hasLocationPermission(ctx: Context): Boolean =
        ContextCompat.checkSelfPermission(
            ctx, Manifest.permission.ACCESS_FINE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED

    /** Limpa um SSID bruto: tira as aspas que o Android põe à volta
     *  ("MinhaRede") e rejeita vazio / "<unknown ssid>". */
    fun cleanSsid(raw: String?): String? {
        if (raw.isNullOrBlank()) return null
        val s = raw.trim().removeSurrounding("\"")
        if (s.isBlank() || s == UNKNOWN_SSID) return null
        return s
    }

    /** SSID da rede Wi-Fi atual, ou null se não se conseguir ler
     *  (sem permissão de localização, sem Wi-Fi, ou o Android a
     *  devolver "<unknown ssid>"). Nunca lança exceção. */
    fun currentSsid(ctx: Context): String? {
        if (!hasLocationPermission(ctx)) return null
        // 1) WifiManager — depreciado na API 31+, mas ainda devolve
        // o SSID com a permissão de localização concedida.
        try {
            val wm = ctx.applicationContext
                .getSystemService(Context.WIFI_SERVICE) as WifiManager
            cleanSsid(wm.connectionInfo?.ssid)?.let { return it }
        } catch (_: Exception) {
        }
        // 2) NetworkCapabilities — o caminho recomendado no
        // Android 10+; cobre o caso de o connectionInfo falhar.
        try {
            val cm = ctx.getSystemService(Context.CONNECTIVITY_SERVICE)
                as ConnectivityManager
            val caps = cm.getNetworkCapabilities(cm.activeNetwork)
                ?: return null
            if (!caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) return null
            val info = caps.transportInfo as? WifiInfo ?: return null
            return cleanSsid(info.ssid)
        } catch (_: Exception) {
        }
        return null
    }

    enum class Status { ALLOWED, NOT_ALLOWED, UNKNOWN }

    fun status(ctx: Context): Status {
        val allowed = getAllowed(ctx)
        if (allowed.isEmpty()) return Status.ALLOWED
        val ssid = currentSsid(ctx) ?: return Status.UNKNOWN
        return if (ssid in allowed) Status.ALLOWED else Status.NOT_ALLOWED
    }

    /** true = pode sincronizar/descobrir nesta rede. */
    fun isAllowed(ctx: Context): Boolean = status(ctx) == Status.ALLOWED
}
