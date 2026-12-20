package com.temple.paddystore.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.util.AttributeSet
import android.view.View
import com.temple.paddystore.R
import com.temple.paddystore.util.ThemeHelper
import kotlin.math.max

/**
 * Horizontal segmented progress bar for milling kWh meter readings.
 * Each recorded meter reading is drawn in the next cycling color so every new reading
 * visually extends the meter with a distinct color.
 */
class KwhMeterBarView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    data class Segment(val kwh: Double, val color: Int)

    private val trackPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val segmentPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val clipPath = Path()
    private val trackRect = RectF()
    private val segRect = RectF()
    private var segments: List<Segment> = emptyList()

    fun setSegments(items: List<Segment>) {
        segments = items
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        val radius = h / 2f
        val d = resources.displayMetrics.density
        val gap = if (segments.size > 1) 2f * d else 0f

        trackRect.set(0f, 0f, w, h)
        clipPath.reset()
        clipPath.addRoundRect(trackRect, radius, radius, Path.Direction.CW)

        trackPaint.color = ThemeHelper.resolveColor(context, R.attr.psBgTabBar)
        canvas.drawRoundRect(trackRect, radius, radius, trackPaint)

        val valid = segments.filter { it.kwh > 0.0 }
        if (valid.isEmpty()) return

        val totalKwh = valid.sumOf { it.kwh }
        if (totalKwh <= 0.0) return

        val totalGap = gap * (valid.size - 1)
        val usableW = max(1f, w - totalGap)
        val minSegW = if (valid.size * 6f * d <= usableW) 6f * d else 1f

        val rawWidths = FloatArray(valid.size) { i ->
            ((valid[i].kwh / totalKwh) * usableW).toFloat().coerceAtLeast(minSegW)
        }
        val rawSum = rawWidths.sum()
        val scale = if (rawSum > usableW && rawSum > 0f) usableW / rawSum else 1f

        val saveCount = canvas.save()
        canvas.clipPath(clipPath)

        var x = 0f
        for (i in valid.indices) {
            val segW = if (i == valid.lastIndex) {
                max(1f, w - x)
            } else {
                rawWidths[i] * scale
            }
            segmentPaint.color = valid[i].color
            segRect.set(x, 0f, x + segW, h)
            canvas.drawRect(segRect, segmentPaint)
            x += segW + gap
        }

        canvas.restoreToCount(saveCount)
    }

    companion object {
        val SEGMENT_COLORS: IntArray = intArrayOf(
            0xFFD4A017.toInt(), // Amber Gold
            0xFF2563EB.toInt(), // Royal Blue
            0xFFEA580C.toInt(), // Burnt Orange
            0xFF16A34A.toInt(), // Emerald Green
            0xFFDC2626.toInt(), // Crimson
            0xFF7C3AED.toInt(), // Violet
            0xFF0D9488.toInt(), // Teal
            0xFFDB2777.toInt()  // Rose
        )

        fun colorForIndex(index: Int): Int {
            return SEGMENT_COLORS[Math.floorMod(index, SEGMENT_COLORS.size)]
        }
    }
}
