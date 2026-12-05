package com.recompsavesync.shell

import android.content.Context

/** UserService do Shizuku — corre noutro processo, como shell (uid 2000).
 *
 *  Ao contrário de um Bound Service normal, esta classe NÃO estende
 *  `Service`: ela própria É o Binder (estende `IShellService.Stub`) e o
 *  servidor Shizuku instancia-a diretamente no processo privilegiado.
 *  O Shizuku v13 tenta primeiro o construtor com `Context`.
 *
 *  Nota: este processo não é um processo de app válido — não se usam
 *  aqui APIs de Context (registerReceiver, ContentResolver, etc.).
 *  Só `Runtime.exec` + leitura de streams.
 */
class ShellUserService : IShellService.Stub {

    @Suppress("unused")
    constructor() : super()

    @Suppress("unused")
    constructor(@Suppress("UNUSED_PARAMETER") context: Context) : super()

    override fun exec(command: String): String {
        return try {
            val process = Runtime.getRuntime().exec(arrayOf("sh", "-c", command))
            // Drena o stderr noutra thread para o processo nunca bloquear.
            val errThread = Thread {
                try {
                    process.errorStream.readBytes()
                } catch (_: Exception) {
                }
            }.apply { start() }
            val stdout = process.inputStream.readBytes().decodeToString()
            val exit = process.waitFor()
            errThread.join(1000)
            "$exit\n$stdout"
        } catch (e: Exception) {
            "-1\n"
        }
    }

    override fun destroy() {
        // Chamado quando o app já não precisa do serviço (ver
        // ShizukuShell.shutdown()). O processo não morre sozinho.
        System.exit(0)
    }
}
