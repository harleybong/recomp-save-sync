package com.recompsavesync.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.Shader
import android.view.View

/** Fundo do Liquid Glass, identico a previa aprovada: base linear
 *  verde, azul e roxo (#DFF7F2, #E8EFFF, #F7E8FF) com halo radial
 *  verde-agua (#7EE8D8) no canto superior esquerdo, halo azul
 *  (#8EC5FF) no superior direito e halo roxo suave embaixo. Os
 *  gradientes radiais ja nascem desfocados, por isso os cartoes
 *  translucidos por cima leem como vidro sem custo de blur por
 *  quadro nem exigencia de API nova. Desenha uma vez por tamanho;
 *  os shaders sao refeitos so quando a tela muda de tamanho. */
class GlassBackground(ctx: Context) : View(ctx) {

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private var base: LinearGradient? = null
    private var haloGreen: RadialGradient? = null
    private var haloBlue: RadialGradient? = null
    private var haloPurple: RadialGradient? = null

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        isClickable = false
        isFocusable = false
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w <= 0 || h <= 0) return
        val fw = w.toFloat()
        val fh = h.toFloat()
        // Linear de 160 graus da previa, aproximado na diagonal.
        base = LinearGradient(
            0f, 0f, fw * 0.35f, fh,
            intArrayOf(0xFFDFF7F2.toInt(), 0xFFE8EFFF.toInt(), 0xFFF7E8FF.toInt()),
            floatArrayOf(0f, 0.55f, 1f),
            Shader.TileMode.CLAMP,
        )
        haloGreen = RadialGradient(
            fw * 0.08f, fh * 0.02f, fw * 0.85f,
            intArrayOf(0xCC7EE8D8.toInt(), 0x007EE8D8),
            floatArrayOf(0f, 1f),
            Shader.TileMode.CLAMP,
        )
        haloBlue = RadialGradient(
            fw * 0.98f, fh * 0.04f, fw * 0.85f,
            intArrayOf(0xCC8EC5FF.toInt(), 0x008EC5FF),
            floatArrayOf(0f, 1f),
            Shader.TileMode.CLAMP,
        )
        haloPurple = RadialGradient(
            fw * 0.85f, fh * 1.02f, fw * 0.95f,
            intArrayOf(0xB8D8B4FE.toInt(), 0x00D8B4FE),
            floatArrayOf(0f, 1f),
            Shader.TileMode.CLAMP,
        )
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val fw = width.toFloat()
        val fh = height.toFloat()
        paint.shader = base
        canvas.drawRect(0f, 0f, fw, fh, paint)
        paint.shader = haloGreen
        canvas.drawRect(0f, 0f, fw, fh, paint)
        paint.shader = haloBlue
        canvas.drawRect(0f, 0f, fw, fh, paint)
        paint.shader = haloPurple
        canvas.drawRect(0f, 0f, fw, fh, paint)
        paint.shader = null
    }
}
