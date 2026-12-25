package com.recompsavesync

import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.sync.ThemeHelper
import com.recompsavesync.ui.NavDest
import com.recompsavesync.ui.NavState
import com.recompsavesync.ui.navItemsFor
import com.recompsavesync.ui.navSyncVisible
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NormalNavTest {
    @Test fun semParSoParearJogosAjustes() {
        val s = NavState(paired = false, gameRunning = false, syncing = false, awaiting = false)
        assertEquals(listOf(NavDest.PAIR, NavDest.GAMES, NavDest.OPTIONS), navItemsFor(s))
        assertFalse(navSyncVisible(s))
    }

    @Test fun pareadoMostraLigacaoNaBarra() {
        val s = NavState(true, gameRunning = false, syncing = false, awaiting = false)
        assertEquals(
            listOf(NavDest.HOME, NavDest.GAMES, NavDest.CHOOSE,
                NavDest.PAIR, NavDest.HISTORY, NavDest.OPTIONS),
            navItemsFor(s))
        assertTrue(navSyncVisible(s))
    }

    @Test fun jogoRodandoEscondeSincronizar() {
        val s = NavState(true, gameRunning = true, syncing = false, awaiting = false)
        assertFalse(navSyncVisible(s))
    }

    @Test fun migracaoDeTema() {
        assertEquals(ThemeHelper.THEME_DARK, ThemeHelper.migrate("dark"))
        assertEquals(ThemeHelper.THEME_LIGHT, ThemeHelper.migrate("system"))
        assertEquals(ThemeHelper.THEME_LIGHT, ThemeHelper.migrate("light"))
        assertEquals(ThemeHelper.THEME_OLED, ThemeHelper.migrate("oled"))
        assertEquals(ThemeHelper.THEME_LIGHT, ThemeHelper.migrate(null))
        assertEquals(ThemeHelper.THEME_DARK, ThemeHelper.migrate("arcade"))
        assertEquals(ThemeHelper.THEME_OLED, ThemeHelper.migrate("crt"))
        assertEquals(ThemeHelper.THEME_LIGHT, ThemeHelper.migrate("sunset84"))
    }

    @Test fun migracaoDeInterface() {
        assertEquals(ThemeHelper.INTERFACE_GLASS,
            ThemeHelper.migrateInterface("glass"))
        assertEquals(ThemeHelper.INTERFACE_NORMAL,
            ThemeHelper.migrateInterface("normal"))
        assertEquals(ThemeHelper.INTERFACE_NORMAL,
            ThemeHelper.migrateInterface(null))
        assertEquals(ThemeHelper.INTERFACE_NORMAL,
            ThemeHelper.migrateInterface("qualquer"))
    }

    @Test fun parseSha256Sum() {
        val hash = "a".repeat(64)
        assertEquals(hash, ShizukuShell.parseSha256Sum("$hash  /path/save.dat\n"))
        assertNull(ShizukuShell.parseSha256Sum("sha256sum: not found"))
        assertNull(ShizukuShell.parseSha256Sum(""))
    }

    @Test fun parseStatEmLote() {
        val out = "@@DIR0@@\n10|100|/a/save 1.dat\n20|200|/a/b.dat\n@@DIR1@@\n@@DIR2@@\n5|50|/c/x.dat\n"
        val map = ShizukuShell.parseStatBatch(out, listOf("/a", "/vazia", "/c"))
        assertEquals(2, map["/a"]!!.size)
        assertEquals("save 1.dat", map["/a"]!![0].first)
        assertEquals(0, map["/vazia"]!!.size)
        assertEquals(1, map["/c"]!!.size)
    }

    @Test fun parseContagemEmLote() {
        val map = ShizukuShell.parseCountBatch("@@DIR0@@\n3\n@@DIR1@@\n0\n", listOf("/a", "/b"))
        assertEquals(3, map["/a"])
        assertEquals(0, map["/b"])
    }
}
