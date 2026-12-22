package com.recompsavesync

import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.WifiGate
import org.junit.Assert.assertEquals
import org.junit.Test

/** Wi-Fi específicas (3.0.1) e registro curto: regras puras. */
class WifiGateTest {
    @Test fun migracaoListaAntigaImplicaLigado() {
        assertEquals(true, WifiGate.resolveSpecificOnly(null, setOf("Casa")))
        assertEquals(false, WifiGate.resolveSpecificOnly(null, emptySet()))
    }

    @Test fun interruptorGravadoMandaNaListaGuardada() {
        // Desligado com lista guardada: não volta a ligar sozinho.
        assertEquals(false, WifiGate.resolveSpecificOnly(false, setOf("Casa")))
        assertEquals(true, WifiGate.resolveSpecificOnly(true, emptySet()))
    }

    @Test fun desligadoLiberaMesmoForaDaLista() {
        assertEquals(
            WifiGate.Status.ALLOWED,
            WifiGate.statusFor(false, setOf("Casa"), "Rua"))
        assertEquals(
            WifiGate.Status.ALLOWED,
            WifiGate.statusFor(false, setOf("Casa"), null))
    }

    @Test fun ligadoSoAceitaRedeDaLista() {
        assertEquals(
            WifiGate.Status.ALLOWED,
            WifiGate.statusFor(true, setOf("Casa"), "Casa"))
        assertEquals(
            WifiGate.Status.NOT_ALLOWED,
            WifiGate.statusFor(true, setOf("Casa"), "Rua"))
        assertEquals(
            WifiGate.Status.UNKNOWN,
            WifiGate.statusFor(true, setOf("Casa"), null))
        // Ligado sem lista pausa, não libera tudo.
        assertEquals(
            WifiGate.Status.NOT_ALLOWED,
            WifiGate.statusFor(true, emptySet(), "Casa"))
    }

    @Test fun parseSsidsPorVirgula() {
        assertEquals(
            setOf("Casa", "Escritorio"),
            WifiGate.parseSsids(" Casa, Escritorio ,, "))
        assertEquals(emptySet<String>(), WifiGate.parseSsids("  "))
    }

    @Test fun registroCurtoUltimasLinhas() {
        val text = (1..20).joinToString("\n") { "linha $it" }
        assertEquals(
            (9..20).joinToString("\n") { "linha $it" },
            LogStore.lastLines(text, 12))
        assertEquals("a\nb", LogStore.lastLines("a\nb", 12))
        assertEquals("", LogStore.lastLines(text, 0))
    }
}
