package dev.nilk

import android.content.Context
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.graphics.text.LineBreakConfig
import android.os.Build
import android.os.LocaleList
import android.text.BoringLayout
import android.text.Layout
import android.text.SpannedString
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextDirectionHeuristic
import android.text.TextDirectionHeuristics
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/**
 * A text decoration the paint can't draw (a color of its own, or a double,
 * dotted, dashed or wavy line): [NilkText] draws it over its text.
 * [kind] is the decoration (1 underline, 2 line-through, 3 both), [style]
 * the line (0 solid, 1 double, 2 dotted, 3 dashed, 4 wavy), [sizePx] the
 * text size it is placed by.
 */
class DecorSpan(val kind: Int, val color: Int?, val style: Int, val sizePx: Float)

/**
 * `Text`: a View that lays out and draws its text itself (not an
 * `android.widget.TextView`, see #173).
 *
 * It builds the layout a TextView would (Android 14's `TextView`
 * `onMeasure`, `makeSingleLayout` and `onDraw`, ported): a `BoringLayout`
 * for one plain line, a `StaticLayout` otherwise, with the theme's
 * `textViewStyle` settings (font padding, line breaking, colors). Widths,
 * heights, clipping and the scroll of unwrapped text follow TextView's
 * integer math, so text keeps the sizes and line breaks it had.
 *
 * Rust measures text off the main thread with a detached one
 * (`NilkView.measureText`), through the same [onMeasure].
 */
class NilkText(context: Context) : View(context) {
    /** Its text has a `color`, which a switch to or from dark mode keeps. */
    var appColor = false

    val paint = TextPaint(TextPaint.ANTI_ALIAS_FLAG).apply {
        density = resources.displayMetrics.density
    }

    /** The text, kept as a String or an immutable copy, as TextView does. */
    var text: CharSequence = ""
        set(v) {
            field = if (v is Spanned) SpannedString(v) else v.toString()
            relayout()
        }

    var textColors: ColorStateList = ColorStateList.valueOf(DEFAULT_COLOR)
        private set

    /** The color the text is drawn in, for the current drawable state. */
    var currentTextColor = DEFAULT_COLOR
        private set

    var gravity = Gravity.TOP or Gravity.START
        set(v) {
            if (v == field) return
            field = v
            relayout()
        }

    var justificationMode = 0
        set(v) {
            if (v == field) return
            field = v
            relayout()
        }

    var maxLines = Int.MAX_VALUE
        set(v) {
            if (v == field) return
            field = v
            relayout()
        }

    var ellipsize: TextUtils.TruncateAt? = null
        set(v) {
            if (v == field) return
            field = v
            relayout()
        }

    private var horizontallyScrolling = false
    private var spacingAdd = 0f
    private var spacingMult = 1f
    private var shadowRadius = 0f
    private var shadowDx = 0f
    private var shadowDy = 0f
    /** The typeface as set, before the system's bold-text adjustment. */
    private var originalTypeface: Typeface? = null
    private var fontWeightAdjustment = 0

    // The theme's textViewStyle.
    private var includePad = true
    private var breakStrategy = 0
    private var hyphenationFrequency = 0
    private var lineBreakStyle = 0
    private var lineBreakWordStyle = 0
    private val fallbackForBoring: Boolean
    private val fallbackForStatic: Boolean

    /** The text laid out for the current size; null until measured. */
    var layout: Layout? = null
        private set

    private val linePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val path = Path()

    init {
        // As TextView: text is always read by accessibility services.
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        paint.textSize = 15f
        val target = context.applicationInfo.targetSdkVersion
        fallbackForBoring = Build.VERSION.SDK_INT >= 33 && target >= 33
        fallbackForStatic = Build.VERSION.SDK_INT >= 28 && target >= 28
        if (Build.VERSION.SDK_INT >= 31) {
            fontWeightAdjustment = resources.configuration.fontWeightAdjustment
        }
        readStyle()
    }

    /** Reads what TextView takes from the theme's `textViewStyle`. */
    private fun readStyle() {
        val a = context.obtainStyledAttributes(null, STYLE_ATTRS, android.R.attr.textViewStyle, 0)
        val font = FontAttrs()
        val own = FontAttrs()
        var appearance = 0
        try {
            appearance = a.getResourceId(STYLE_ATTRS.indexOf(android.R.attr.textAppearance), 0)
            own.read(a, STYLE_ATTRS)
            includePad = a.getBoolean(STYLE_ATTRS.indexOf(android.R.attr.includeFontPadding), true)
            if (Build.VERSION.SDK_INT >= 23) {
                breakStrategy = a.getInt(STYLE_ATTRS.indexOf(android.R.attr.breakStrategy),
                    Layout.BREAK_STRATEGY_SIMPLE)
                hyphenationFrequency = a.getInt(
                    STYLE_ATTRS.indexOf(android.R.attr.hyphenationFrequency),
                    Layout.HYPHENATION_FREQUENCY_NONE)
            }
            if (Build.VERSION.SDK_INT >= 33) {
                lineBreakStyle = a.getInt(STYLE_ATTRS.indexOf(android.R.attr.lineBreakStyle), 0)
                lineBreakWordStyle = a.getInt(
                    STYLE_ATTRS.indexOf(android.R.attr.lineBreakWordStyle), 0)
            }
            setPadding(
                a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.paddingLeft), 0),
                a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.paddingTop), 0),
                a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.paddingRight), 0),
                a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.paddingBottom), 0))
        } finally {
            a.recycle()
        }
        // The text appearance first; the style's own attributes win.
        if (appearance != 0) {
            val t = context.obtainStyledAttributes(appearance, APPEARANCE_ATTRS)
            try {
                font.read(t, APPEARANCE_ATTRS)
            } finally {
                t.recycle()
            }
        }
        font.override(own)
        setTextColor(font.color ?: ColorStateList.valueOf(DEFAULT_COLOR))
        // TextView's setTypefaceFromAttrs, without the `typeface` enum.
        val family = font.typeface
            ?: font.family?.let { Typeface.create(it, Typeface.NORMAL) }
        if (font.weight >= 0 && Build.VERSION.SDK_INT >= 28) {
            typeface = Typeface.create(family, min(font.weight, 1000),
                font.style >= 0 && font.style and Typeface.ITALIC != 0)
        } else if (font.style > 0) {
            val tf = if (family == null) Typeface.defaultFromStyle(font.style)
                else Typeface.create(family, font.style)
            typeface = tf
            // Synthesized bold and slant where the font has none.
            val need = font.style and (tf?.style ?: 0).inv()
            paint.isFakeBoldText = need and Typeface.BOLD != 0
            paint.textSkewX = if (need and Typeface.ITALIC != 0) -0.25f else 0f
        } else {
            typeface = family
        }
    }

    /** The text appearance attributes TextView resolves: color and font. */
    private inner class FontAttrs {
        var color: ColorStateList? = null
        var typeface: Typeface? = null
        var family: String? = null
        var style = -1
        var weight = -1

        fun read(a: android.content.res.TypedArray, attrs: IntArray) {
            color = a.getColorStateList(attrs.indexOf(android.R.attr.textColor))
            val f = attrs.indexOf(android.R.attr.fontFamily)
            val res = a.getResourceId(f, 0)
            if (res != 0 && Build.VERSION.SDK_INT >= 26) {
                typeface = try {
                    resources.getFont(res)
                } catch (_: Exception) {
                    null // a string, not a font resource
                }
            }
            if (typeface == null) family = a.getString(f)
            style = a.getInt(attrs.indexOf(android.R.attr.textStyle), -1)
            if (Build.VERSION.SDK_INT >= 28) {
                weight = a.getInt(attrs.indexOf(android.R.attr.textFontWeight), -1)
            }
        }

        fun override(o: FontAttrs) {
            o.color?.let { color = it }
            if (o.typeface != null || o.family != null) {
                typeface = o.typeface
                family = o.family
            }
            if (o.style >= 0) style = o.style
            if (o.weight >= 0) weight = o.weight
        }
    }

    /** Drops the text layout: it is made again at the next measure. */
    fun relayout() {
        layout = null
        requestLayout()
        invalidate()
    }

    fun setTextSize(unit: Int, size: Float) {
        val px = TypedValue.applyDimension(unit, size, resources.displayMetrics)
        if (px != paint.textSize) {
            paint.textSize = px
            relayout()
        }
    }

    fun setTextColor(color: Int) = setTextColor(ColorStateList.valueOf(color))

    fun setTextColor(colors: ColorStateList) {
        textColors = colors
        updateTextColor()
    }

    private fun updateTextColor() {
        val c = textColors.getColorForState(drawableState, 0)
        if (c != currentTextColor) {
            currentTextColor = c
            invalidate()
        }
    }

    override fun drawableStateChanged() {
        super.drawableStateChanged()
        if (textColors.isStateful) updateTextColor()
    }

    /** The typeface, made bolder by the system's bold-text setting as TextView does. */
    var typeface: Typeface?
        get() = paint.typeface
        set(v) {
            originalTypeface = v
            var tf = v
            if (Build.VERSION.SDK_INT >= 31 && fontWeightAdjustment != 0 &&
                fontWeightAdjustment != Configuration.FONT_WEIGHT_ADJUSTMENT_UNDEFINED
            ) {
                val base = tf ?: Typeface.DEFAULT
                val weight = (base.weight + fontWeightAdjustment).coerceIn(1, 1000)
                tf = Typeface.create(base, weight, base.style and Typeface.ITALIC != 0)
            }
            if (paint.typeface != tf) {
                paint.typeface = tf
                relayout()
            }
        }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // As TextView: the paint takes the current locales after any change
        // (fonts are chosen by locale; MIUI picks its font this way too).
        paint.textLocales = LocaleList.getDefault()
        relayout()
        if (Build.VERSION.SDK_INT >= 31 && newConfig.fontWeightAdjustment != fontWeightAdjustment) {
            fontWeightAdjustment = newConfig.fontWeightAdjustment
            typeface = originalTypeface
        }
    }

    var letterSpacing: Float
        get() = paint.letterSpacing
        set(v) {
            if (v != paint.letterSpacing) {
                paint.letterSpacing = v
                relayout()
            }
        }

    var paintFlags: Int
        get() = paint.flags
        set(v) {
            if (v != paint.flags) {
                paint.flags = v
                relayout()
            }
        }

    fun setLineSpacing(add: Float, mult: Float) {
        if (add != spacingAdd || mult != spacingMult) {
            spacingAdd = add
            spacingMult = mult
            relayout()
        }
    }

    /** Lines [px] apart: TextView's `setLineHeight`, as extra spacing over the font's. */
    fun setLineHeight(px: Int) = setLineSpacing((px - paint.getFontMetricsInt(null)).toFloat(), 1f)

    fun setShadowLayer(radius: Float, dx: Float, dy: Float, color: Int) {
        paint.setShadowLayer(radius, dx, dy, color)
        shadowRadius = radius
        shadowDx = dx
        shadowDy = dy
        invalidate()
    }

    fun setHorizontallyScrolling(on: Boolean) {
        if (on != horizontallyScrolling) {
            horizontallyScrolling = on
            relayout()
        }
    }

    override fun onRtlPropertiesChanged(layoutDirection: Int) {
        super.onRtlPropertiesChanged(layoutDirection)
        relayout()
    }

    private fun textDirection(): TextDirectionHeuristic =
        if (layoutDirection == LAYOUT_DIRECTION_RTL) TextDirectionHeuristics.FIRSTSTRONG_RTL
        else TextDirectionHeuristics.FIRSTSTRONG_LTR

    private fun alignment(): Layout.Alignment = when (gravity and Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK) {
        Gravity.END -> Layout.Alignment.ALIGN_OPPOSITE
        Gravity.LEFT -> ALIGN_LEFT ?: if (layoutDirection == LAYOUT_DIRECTION_RTL) {
            Layout.Alignment.ALIGN_OPPOSITE
        } else {
            Layout.Alignment.ALIGN_NORMAL
        }
        Gravity.RIGHT -> ALIGN_RIGHT ?: if (layoutDirection == LAYOUT_DIRECTION_RTL) {
            Layout.Alignment.ALIGN_NORMAL
        } else {
            Layout.Alignment.ALIGN_OPPOSITE
        }
        Gravity.CENTER_HORIZONTAL -> Layout.Alignment.ALIGN_CENTER
        else -> Layout.Alignment.ALIGN_NORMAL
    }

    /** One plain line's metrics, or null if the text needs a StaticLayout. */
    private fun boring(): BoringLayout.Metrics? = if (Build.VERSION.SDK_INT >= 33) {
        BoringLayout.isBoring(text, paint, textDirection(), fallbackForBoring, null)
    } else {
        BoringLayout.isBoring(text, paint)
    }

    /** TextView's `makeSingleLayout` for a text that isn't editable. */
    private fun makeLayout(wantWidth: Int, ellipsisWidth: Int, maxLines: Int = this.maxLines): Layout {
        val want = max(wantWidth, 0)
        val align = alignment()
        val ellipsize = ellipsize
        val boring = boring()
        if (boring != null) {
            if (boring.width <= want && (ellipsize == null || boring.width <= ellipsisWidth)) {
                return BoringLayout.make(text, paint, want, align, spacingMult, spacingAdd,
                    boring, includePad)
            }
            if (ellipsize != null && boring.width <= want) {
                return BoringLayout.make(text, paint, want, align, spacingMult, spacingAdd,
                    boring, includePad, ellipsize, ellipsisWidth)
            }
        }
        return staticLayout(text, want, align, maxLines, ellipsize, ellipsisWidth)
    }

    private fun staticLayout(
        text: CharSequence, width: Int, align: Layout.Alignment, maxLines: Int,
        ellipsize: TextUtils.TruncateAt?, ellipsisWidth: Int,
    ): StaticLayout {
        val b = StaticLayout.Builder.obtain(text, 0, text.length, paint, width)
            .setAlignment(align)
            .setTextDirection(textDirection())
            .setLineSpacing(spacingAdd, spacingMult)
            .setIncludePad(includePad)
            .setMaxLines(maxLines)
        if (Build.VERSION.SDK_INT >= 23) {
            b.setBreakStrategy(breakStrategy).setHyphenationFrequency(hyphenationFrequency)
        }
        if (Build.VERSION.SDK_INT >= 26) b.setJustificationMode(justificationMode)
        if (Build.VERSION.SDK_INT >= 28) b.setUseLineSpacingFromFallbacks(fallbackForStatic)
        if (Build.VERSION.SDK_INT >= 33 && (lineBreakStyle != 0 || lineBreakWordStyle != 0)) {
            b.setLineBreakConfig(LineBreakConfig.Builder()
                .setLineBreakStyle(lineBreakStyle)
                .setLineBreakWordStyle(lineBreakWordStyle)
                .build())
        }
        if (ellipsize != null) b.setEllipsize(ellipsize).setEllipsizedWidth(ellipsisWidth)
        return b.build()
    }

    /** Builds the layout for the current size, as TextView's `assumeLayout`. */
    private fun ensureLayout(): Layout {
        layout?.let { return it }
        val unpadded = width - paddingLeft - paddingRight
        val want = if (horizontallyScrolling) VERY_WIDE else unpadded
        return makeLayout(want, unpadded).also { layout = it }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val widthMode = MeasureSpec.getMode(widthMeasureSpec)
        val heightMode = MeasureSpec.getMode(heightMeasureSpec)
        val widthSize = MeasureSpec.getSize(widthMeasureSpec)
        val heightSize = MeasureSpec.getSize(heightMeasureSpec)
        val padH = paddingLeft + paddingRight
        val padV = paddingTop + paddingBottom

        val width = if (widthMode == MeasureSpec.EXACTLY) {
            widthSize
        } else {
            val limit = if (widthMode == MeasureSpec.AT_MOST) widthSize.toFloat() else Float.MAX_VALUE
            val boring = boring()
            var w = boring?.width
                ?: ceil(min(Layout.getDesiredWidth(text, paint), limit)).toInt()
            w = max(w + padH, suggestedMinimumWidth)
            if (widthMode == MeasureSpec.AT_MOST) min(widthSize, w) else w
        }

        val unpadded = width - padH
        val want = if (horizontallyScrolling) VERY_WIDE else unpadded
        val current = layout
        val l = if (current != null && current.width == want && current.ellipsizedWidth == unpadded) {
            current
        } else {
            makeLayout(want, unpadded)
        }
        layout = l

        val height = if (heightMode == MeasureSpec.EXACTLY) {
            heightSize
        } else {
            val desired = desiredHeight(l)
            if (heightMode == MeasureSpec.AT_MOST) min(desired, heightSize) else desired
        }
        setMeasuredDimension(width, height)
    }

    /** TextView's `getDesiredHeight`, its lines capped at [maxLines]. */
    private fun desiredHeight(l: Layout): Int {
        val pad = paddingTop + paddingBottom
        var desired = cappedHeight(l) + pad
        if (l is BoringLayout && l.lineCount > maxLines) desired = l.getLineTop(maxLines) + pad
        return max(desired, suggestedMinimumHeight)
    }

    /**
     * `Layout.getHeight(true)` (hidden): with more lines than [maxLines],
     * the height of the first [maxLines] as if the last of them ended the
     * text. That is the height of those lines laid out alone.
     */
    private fun cappedHeight(l: Layout): Int {
        if (l !is StaticLayout || maxLines < 1 || l.lineCount <= maxLines) return l.height
        var end = l.getLineEnd(maxLines - 1)
        if (end > 0 && text[end - 1] == '\n') end--
        return staticLayout(text.subSequence(0, end), l.width, l.alignment, maxLines,
            null, l.width).height
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        val l = ensureLayout()
        // TextView brings its text into view before drawing when the layout
        // is larger than the view (unwrapped text is laid out very wide).
        val hspace = width - paddingLeft - paddingRight
        var vspace = height - paddingTop - paddingBottom
        if (l.lineCount > maxLines) vspace = min(vspace, l.getLineTop(maxLines))
        if (l.width > hspace || l.height > vspace) bringTextIntoView(l) else scrollTo(0, 0)
    }

    /** TextView's `bringTextIntoView` for top-aligned text. */
    private fun bringTextIntoView(l: Layout) {
        val line = 0
        val a = l.getParagraphAlignment(line)
        val dir = l.getParagraphDirection(line)
        val hspace = width - paddingLeft - paddingRight
        val ltr = dir == Layout.DIR_LEFT_TO_RIGHT
        val left = a == ALIGN_LEFT || (a == Layout.Alignment.ALIGN_NORMAL && ltr) ||
            (a == Layout.Alignment.ALIGN_OPPOSITE && !ltr)
        val scrollX = when {
            a == Layout.Alignment.ALIGN_CENTER -> {
                val lineLeft = floor(l.getLineLeft(line)).toInt()
                val lineRight = ceil(l.getLineRight(line)).toInt()
                if (lineRight - lineLeft < hspace) {
                    (lineRight + lineLeft) / 2 - hspace / 2
                } else if (dir < 0) {
                    lineRight - hspace
                } else {
                    lineLeft
                }
            }
            left -> floor(l.getLineLeft(line)).toInt()
            else -> ceil(l.getLineRight(line)).toInt() - hspace
        }
        if (scrollX != this.scrollX || scrollY != 0) scrollTo(scrollX, 0)
    }

    /** Space above the text: TextView's `getExtendedPaddingTop` for top gravity. */
    private fun extendedPaddingBottom(l: Layout): Int {
        if (l.lineCount <= maxLines) return paddingBottom
        val viewHeight = height - paddingTop - paddingBottom
        val layoutHeight = l.getLineTop(maxLines)
        return if (layoutHeight >= viewHeight) paddingBottom
        else paddingBottom + viewHeight - layoutHeight
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val l = ensureLayout()
        paint.color = currentTextColor
        paint.drawableState = drawableState

        val sx = scrollX
        val sy = scrollY
        val extendedTop = paddingTop
        val extendedBottom = extendedPaddingBottom(l)
        val vspace = height - paddingTop - paddingBottom
        val maxScrollY = l.height - vspace
        var clipLeft = (paddingLeft + sx).toFloat()
        var clipTop = if (sy == 0) 0f else (extendedTop + sy).toFloat()
        var clipRight = (width - paddingRight + sx).toFloat()
        var clipBottom = (height + sy - if (sy == maxScrollY) 0 else extendedBottom).toFloat()
        if (shadowRadius != 0f) {
            clipLeft += min(0f, shadowDx - shadowRadius)
            clipRight += max(0f, shadowDx + shadowRadius)
            clipTop += min(0f, shadowDy - shadowRadius)
            clipBottom += max(0f, shadowDy + shadowRadius)
        }
        canvas.save()
        canvas.clipRect(clipLeft, clipTop, clipRight, clipBottom)
        canvas.translate(paddingLeft.toFloat(), extendedTop.toFloat())
        l.draw(canvas)
        canvas.restore()

        drawDecorations(canvas, l)
    }

    /** Draws the [DecorSpan]s over the text (not clipped, as before). */
    private fun drawDecorations(canvas: Canvas, layout: Layout) {
        val text = text as? Spanned ?: return
        val spans = text.getSpans(0, text.length, DecorSpan::class.java)
        if (spans.isEmpty()) return
        canvas.save()
        canvas.translate(paddingLeft.toFloat(), paddingTop.toFloat())
        for (span in spans) {
            val start = text.getSpanStart(span)
            val end = text.getSpanEnd(span)
            if (start >= end) continue
            // Skia's standard metrics: underline 1/9 em below the baseline,
            // strike 6/21 em above, both 1/18 em thick.
            val t = max(1f, span.sizePx / 18f)
            linePaint.strokeWidth = t
            linePaint.color = span.color ?: currentTextColor
            linePaint.pathEffect = when (span.style) {
                2 -> DashPathEffect(floatArrayOf(0f, 2 * t), 0f)
                3 -> DashPathEffect(floatArrayOf(4 * t, 2 * t), 0f)
                else -> null
            }
            linePaint.strokeCap = if (span.style == 2) Paint.Cap.ROUND else Paint.Cap.BUTT
            for (line in layout.getLineForOffset(start)..layout.getLineForOffset(end - 1)) {
                val lineEnd = layout.getLineEnd(line)
                val s = max(start, layout.getLineStart(line))
                var e = min(end, lineEnd)
                // Not under the spaces (or newline) a line breaks after.
                if (e == lineEnd) while (e > s && text[e - 1].isWhitespace()) e--
                if (e <= s) continue
                val x1 = layout.getPrimaryHorizontal(s)
                val x2 = if (e == lineEnd) layout.getLineRight(line) else layout.getPrimaryHorizontal(e)
                val left = min(x1, x2)
                val right = max(x1, x2)
                val baseline = layout.getLineBaseline(line).toFloat()
                if (span.kind == 1 || span.kind == 3) {
                    drawLine(canvas, span.style, left, right, baseline + span.sizePx / 9f, t, 1f)
                }
                if (span.kind == 2 || span.kind == 3) {
                    drawLine(canvas, span.style, left, right, baseline - span.sizePx * 6f / 21f, t, -1f)
                }
            }
        }
        canvas.restore()
    }

    /** A line at [y]; a double one adds its second line away from the text ([away]). */
    private fun drawLine(canvas: Canvas, style: Int, left: Float, right: Float, y: Float,
                         t: Float, away: Float) {
        when (style) {
            1 -> {
                canvas.drawLine(left, y, right, y, linePaint)
                canvas.drawLine(left, y + away * 2 * t, right, y + away * 2 * t, linePaint)
            }
            4 -> {
                // Half waves 3t long, t high either side of the line.
                path.reset()
                path.moveTo(left, y)
                var x = left
                var up = true
                while (x < right) {
                    val next = min(right, x + 3 * t)
                    path.quadTo((x + next) / 2, if (up) y - 2 * t else y + 2 * t, next, y)
                    x = next
                    up = !up
                }
                canvas.drawPath(path, linePaint)
            }
            else -> canvas.drawLine(left, y, right, y, linePaint)
        }
    }

    override fun getAccessibilityClassName(): CharSequence = "android.widget.TextView"

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.text = text
    }

    override fun onPopulateAccessibilityEvent(event: AccessibilityEvent) {
        super.onPopulateAccessibilityEvent(event)
        if (text.isNotEmpty()) event.text.add(text)
    }

    companion object {
        /** The width unwrapped text is laid out in (TextView's VERY_WIDE). */
        private const val VERY_WIDE = 1024 * 1024
        private const val DEFAULT_COLOR = 0xFF000000.toInt()

        /** Left and right alignment, hidden in Layout.Alignment but used by TextView. */
        private val ALIGN_LEFT = Layout.Alignment.values().firstOrNull { it.name == "ALIGN_LEFT" }
        private val ALIGN_RIGHT = Layout.Alignment.values().firstOrNull { it.name == "ALIGN_RIGHT" }

        private val STYLE_ATTRS = buildList {
            add(android.R.attr.textAppearance)
            add(android.R.attr.textColor)
            add(android.R.attr.includeFontPadding)
            add(android.R.attr.paddingLeft)
            add(android.R.attr.paddingTop)
            add(android.R.attr.paddingRight)
            add(android.R.attr.paddingBottom)
            add(android.R.attr.breakStrategy)
            add(android.R.attr.hyphenationFrequency)
            add(android.R.attr.lineBreakStyle)
            add(android.R.attr.lineBreakWordStyle)
            add(android.R.attr.fontFamily)
            add(android.R.attr.textStyle)
            add(android.R.attr.textFontWeight)
        }.toIntArray().sortedArray()
        private val APPEARANCE_ATTRS = intArrayOf(
            android.R.attr.textColor,
            android.R.attr.fontFamily,
            android.R.attr.textStyle,
            android.R.attr.textFontWeight,
        ).sortedArray()
    }
}
