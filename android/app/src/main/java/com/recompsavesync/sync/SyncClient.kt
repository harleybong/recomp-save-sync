package com.recompsavesync.sync

import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.URL
import java.net.URLEncoder

data class RemoteFile(val rel: String, val size: Long, val mtime: Long, val sha256: String)

/** Cliente HTTP do servidor Windows (ver `windows/recomp_sync/server.py`). */
class SyncClient(val host: String, val port: Int = 8765, val token: String = "") {

    private fun url(path: String) = URL("http://$host:$port$path")

    private fun conn(path: String, method: String = "GET"): HttpURLConnection {
        val c = url(path).openConnection() as HttpURLConnection
        c.requestMethod = method
        c.connectTimeout = 10_000
        c.readTimeout = 30_000
        if (token.isNotEmpty()) c.setRequestProperty("X-Sync-Token", token)
        return c
    }

    /** Código HTTP do /api/ping: 200 = PC responde; 401 = token
     *  diferente nos dois lados; 404 = rota desconhecida; -1 = sem
     *  ligação (PC desligado, outra rede, firewall). Devolve-se o
     *  código em vez de um boolean para o Registro dizer O PORQUÊ
     *  do ping falhar — em 0.1.5 o ping falhava em silêncio e o
     *  botão parecia "morto" (ver MainActivity.runInitialSync). */
    fun pingCode(): Int = try {
        val c = conn("/api/ping")
        val code = c.responseCode
        try {
            c.inputStream.readBytes()
        } catch (_: Exception) {
            c.disconnect()
        }
        code
    } catch (_: IOException) {
        -1
    } catch (_: Exception) {
        -2
    }

    fun ping(): Boolean = pingCode() == 200

    fun manifest(gameId: String): List<RemoteFile> {
        val c = conn("/api/manifest?game=" + URLEncoder.encode(gameId, "UTF-8"))
        if (c.responseCode != 200) { c.disconnect(); throw IOException("manifest HTTP ${c.responseCode}") }
        val body = c.inputStream.readBytes().decodeToString()
        val files = JSONObject(body).getJSONArray("files")
        return (0 until files.length()).map { i ->
            val o = files.getJSONObject(i)
            RemoteFile(o.getString("rel"), o.getLong("size"), o.getLong("mtime"), o.getString("sha256"))
        }
    }

    fun download(gameId: String, rel: String): ByteArray {
        val q = "game=" + URLEncoder.encode(gameId, "UTF-8") +
            "&file=" + URLEncoder.encode(rel, "UTF-8")
        val c = conn("/api/download?$q")
        if (c.responseCode != 200) { c.disconnect(); throw IOException("download HTTP ${c.responseCode}") }
        return c.inputStream.readBytes()
    }

    fun upload(gameId: String, rel: String, data: ByteArray) {
        val q = "game=" + URLEncoder.encode(gameId, "UTF-8") +
            "&file=" + URLEncoder.encode(rel, "UTF-8")
        val c = conn("/api/upload?$q", "POST")
        c.doOutput = true
        c.setRequestProperty("Content-Type", "application/octet-stream")
        c.setFixedLengthStreamingMode(data.size)
        c.outputStream.use { it.write(data) }
        if (c.responseCode != 200) {
            c.disconnect()
            throw IOException("upload HTTP ${c.responseCode}")
        }
        try { c.inputStream.readBytes() } catch (_: Exception) { c.disconnect() }
    }

    /** Estado do sync inicial no servidor (ver InitialSync):
     *  {"done": bool, "source": "pc"|"android"|null}. Null se o
     *  servidor não responder ou não conhecer o jogo. */
    fun initialStatus(gameId: String): JSONObject? {
        return try {
            val c = conn("/api/initial?game=" + URLEncoder.encode(gameId, "UTF-8"))
            if (c.responseCode != 200) {
                c.disconnect()
                null
            } else {
                val body = c.inputStream.readBytes().decodeToString()
                JSONObject(body)
            }
        } catch (_: IOException) {
            null
        }
    }

    /** Publica a escolha / conclusão do sync inicial no servidor.
     *  source null apaga o marcador (refazer o sync inicial). */
    fun setInitial(gameId: String, done: Boolean, source: String?) {
        val q = "game=" + URLEncoder.encode(gameId, "UTF-8")
        val c = conn("/api/initial?$q", "POST")
        c.doOutput = true
        c.setRequestProperty("Content-Type", "application/json")
        val body = JSONObject().apply {
            put("done", done)
            if (source != null) put("source", source)
        }.toString().toByteArray()
        c.setFixedLengthStreamingMode(body.size)
        c.outputStream.use { it.write(body) }
        if (c.responseCode != 200) {
            c.disconnect()
            throw IOException("initial HTTP ${c.responseCode}")
        }
        try { c.inputStream.readBytes() } catch (_: Exception) { c.disconnect() }
    }

    companion object {
        const val DISCOVERY_PORT = 8766

        /** Broadcast UDP: devolve a lista de PCs com recomp-save-sync na rede. */
        fun discover(timeoutMs: Int = 3000): List<JSONObject> {
            val found = mutableListOf<JSONObject>()
            val sock = DatagramSocket().apply {
                broadcast = true
                soTimeout = timeoutMs
            }
            try {
                val msg = "RECOMP-SAVE-SYNC-DISCOVER".toByteArray()
                sock.send(
                    DatagramPacket(msg, msg.size, InetAddress.getByName("255.255.255.255"), DISCOVERY_PORT),
                )
                val buf = ByteArray(4096)
                while (true) {
                    try {
                        val p = DatagramPacket(buf, buf.size)
                        sock.receive(p)
                        val obj = JSONObject(String(p.data, 0, p.length))
                        if (obj.optString("app") == "recomp-save-sync") found.add(obj)
                    } catch (_: java.net.SocketTimeoutException) {
                        break
                    }
                }
            } finally {
                sock.close()
            }
            return found
        }
    }
}
