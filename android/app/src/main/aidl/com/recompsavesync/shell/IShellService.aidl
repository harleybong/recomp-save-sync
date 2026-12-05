// Serviço de shell com privilégio de ADB (uid shell) via Shizuku UserService.
//
// O `Shizuku.newProcess` está privado/deprecado na API 13.1.5 (e será
// removido na API 14) — o caminho oficial é o UserService: esta classe
// corre noutro processo, como shell (uid 2000), e executa `sh -c`.
package com.recompsavesync.shell;

interface IShellService {
    /** Corre `sh -c <command>` como shell. Devolve "<exitCode>\n<stdout>". */
    String exec(String command) = 1;

    /** Termina o processo do serviço (código de transação reservado). */
    void destroy() = 16777114;
}
