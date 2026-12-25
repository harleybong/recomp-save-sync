package com.recompsavesync

import com.recompsavesync.sync.SyncClient
import org.junit.Assert.assertEquals
import org.junit.Test
import java.net.ServerSocket
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

/** Otimizacao 17: ping, manifesto, download, estado inicial e
 *  upload reaproveitam a mesma conexao TCP quando o servidor
 *  mantem keep-alive, sem repetir upload. */
class SyncClientKeepAliveTest {
    @Test fun pingEUploadNaMesmaConexao() {
        val connections = AtomicInteger(0)
        val uploads = AtomicInteger(0)
        val server = ServerSocket(0)
        val port = server.localPort
        val worker = thread(isDaemon = true) {
            try {
                while (true) {
                    val socket = server.accept()
                    connections.incrementAndGet()
                    thread(isDaemon = true) {
                        socket.use { s ->
                            val input = s.getInputStream().bufferedReader()
                            val out = s.getOutputStream()
                            while (true) {
                                val line = input.readLine() ?: break
                                var length = 0
                                while (true) {
                                    val h = input.readLine() ?: break
                                    if (h.isEmpty()) break
                                    if (h.lowercase().startsWith("content-length:"))
                                        length = h.substringAfter(':').trim().toInt()
                                }
                                if (length > 0) {
                                    val buf = CharArray(length)
                                    var read = 0
                                    while (read < length) {
                                        val n = input.read(buf, read, length - read)
                                        if (n < 0) break
                                        read += n
                                    }
                                    uploads.incrementAndGet()
                                }
                                val body = when {
                                    line.contains("/api/manifest") ->
                                        "{\"files\":[]}"
                                    line.contains("/api/initial") ->
                                        "{\"done\":true,\"source\":\"pc\"}"
                                    else -> "{}"
                                }
                                out.write(("HTTP/1.1 200 OK\r\nContent-Length: " +
                                    "${body.length}\r\nContent-Type: application/json\r\n\r\n" +
                                    body).toByteArray())
                                out.flush()
                                if (line.isEmpty()) break
                            }
                        }
                    }
                }
            } catch (_: Exception) {
            }
        }
        try {
            val client = SyncClient("127.0.0.1", port, "")
            assertEquals(200, client.pingCode())
            assertEquals(0, client.manifest("jogo").size)
            assertEquals(2, client.download("jogo", "save.dat").size)
            assertEquals(true, client.initialStatus("jogo")?.getBoolean("done"))
            client.upload("jogo", "save.dat", byteArrayOf(1, 2, 3))
            client.setInitial("jogo", true, "android")
            assertEquals(200, client.pingCode())
            Thread.sleep(200)
            // Upload uma vez so, mais o POST do estado inicial.
            assertEquals(2, uploads.get())
            assertEquals(1, connections.get())
        } finally {
            server.close()
            worker.interrupt()
        }
    }
}
