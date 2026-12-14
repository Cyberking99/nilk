package dev.nilk

import android.animation.AnimatorInflater
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.os.Build
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.util.TypedValue
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min

/**
 * `Button`: a View that draws its label itself (not an
 * `android.widget.Button`, see #173), styled from the
 * theme's `buttonStyle` as a framework button is. It takes the same
 * background (with its ripple and padding), press elevation, minimum size,
 * text appearance and caps, so it looks the same.
 *
 * Rust measures it on the main thread like any control
 * (`NilkView.measure`): [onMeasure] reports the label's widest line.
 */
class NilkButton(context: Context) : View(context) {
    private val paint = TextPaint(TextPaint.ANTI_ALIAS_FLAG)
    private var colors: ColorStateList? = null
    private var allCaps = false
    /** The background the theme gave; an app decoration replaces it. */
    private var themed: Drawable? = null

    /** The label as given (`label` prop). */
    var label: String = ""
        set(v) {
            if (v == field) return
            field = v
            textChanged()
        }

    /** The label as drawn (in caps if the theme says so). */
    private var shown = ""
    private var layout: StaticLayout? = null

    init {
        isClickable = true
        isFocusable = true
        applyStyle()
    }

    /**
     * Reads the theme's button style again: after a switch to or from dark
     * mode, or a change of font (see `NilkView.applyTheme`, `relayoutText`).
     */
    fun themeChanged() {
        applyStyle()
        refreshDrawableState()
        textChanged()
    }

    private fun applyStyle() {
        val ctx = context
        val a = ctx.obtainStyledAttributes(null, STYLE_ATTRS, android.R.attr.buttonStyle, 0)
        var appearance = 0
        var size = -1
        var color: ColorStateList? = null
        var family: String? = null
        var familyRes = 0
        var style = -1
        var caps: Boolean? = null
        try {
            appearance = a.getResourceId(STYLE_ATTRS.indexOf(android.R.attr.textAppearance), 0)
            minimumWidth = a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.minWidth), 0)
            minimumHeight = a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.minHeight), 0)
            val background = a.getDrawable(STYLE_ATTRS.indexOf(android.R.attr.background))
            if (this.background == null || this.background === themed) {
                // Sets the padding from the drawable, as for a framework button.
                this.background = background
            }
            themed = background
            val animator = a.getResourceId(STYLE_ATTRS.indexOf(android.R.attr.stateListAnimator), 0)
            stateListAnimator = if (animator != 0) {
                AnimatorInflater.loadStateListAnimator(ctx, animator)
            } else {
                null
            }
            // The style's own text attributes win over its text appearance.
            size = a.getDimensionPixelSize(STYLE_ATTRS.indexOf(android.R.attr.textSize), -1)
            color = a.getColorStateList(STYLE_ATTRS.indexOf(android.R.attr.textColor))
            style = a.getInt(STYLE_ATTRS.indexOf(android.R.attr.textStyle), -1)
            val f = STYLE_ATTRS.indexOf(android.R.attr.fontFamily)
            family = a.getString(f)
            familyRes = a.getResourceId(f, 0)
            val c = STYLE_ATTRS.indexOf(android.R.attr.textAllCaps)
            if (a.hasValue(c)) caps = a.getBoolean(c, false)
        } finally {
            a.recycle()
        }
        if (appearance != 0) {
            val t = ctx.obtainStyledAttributes(appearance, APPEARANCE_ATTRS)
            try {
                if (size < 0) {
                    size = t.getDimensionPixelSize(APPEARANCE_ATTRS.indexOf(android.R.attr.textSize), -1)
                }
                if (color == null) {
                    color = t.getColorStateList(APPEARANCE_ATTRS.indexOf(android.R.attr.textColor))
                }
                if (style < 0) style = t.getInt(APPEARANCE_ATTRS.indexOf(android.R.attr.textStyle), -1)
                if (family == null && familyRes == 0) {
                    val f = APPEARANCE_ATTRS.indexOf(android.R.attr.fontFamily)
                    family = t.getString(f)
                    familyRes = t.getResourceId(f, 0)
                }
                val c = APPEARANCE_ATTRS.indexOf(android.R.attr.textAllCaps)
                if (caps == null && t.hasValue(c)) caps = t.getBoolean(c, false)
            } finally {
                t.recycle()
            }
        }
        paint.textSize = if (size > 0) {
            size.toFloat()
        } else {
            TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 14f, resources.displayMetrics)
        }
        paint.typeface = typeface(family, familyRes, max(style, 0))
        colors = color
        allCaps = caps ?: false
        updateColor()
    }

    /** A font family: a font resource (API 26+) or a family name. */
    private fun typeface(family: String?, res: Int, style: Int): Typeface {
        if (res != 0 && Build.VERSION.SDK_INT >= 26) {
            try {
                return Typeface.create(resources.getFont(res), style)
            } catch (_: Exception) {
                // Not a font resource (a string): use the name.
            }
        }
        return Typeface.create(family, style)
    }

    private fun textChanged() {
        shown = if (allCaps) label.uppercase(resources.configuration.locales[0]) else label
        layout = null
        requestLayout()
        invalidate()
    }

    private fun updateColor() {
        val c = colors
        paint.color = c?.getColorForState(drawableState, c.defaultColor) ?: DEFAULT_COLOR
    }

    override fun drawableStateChanged() {
        super.drawableStateChanged()
        val before = paint.color
        updateColor()
        if (paint.color != before) invalidate()
    }

    /** The label laid out at most [width] pixels wide, centered. */
    private fun layoutFor(width: Int): StaticLayout {
        layout?.takeIf { it.width == width }?.let { return it }
        return StaticLayout.Builder.obtain(shown, 0, shown.length, paint, width)
            .setAlignment(Layout.Alignment.ALIGN_CENTER)
            .setIncludePad(true)
            .setBreakStrategy(Layout.BREAK_STRATEGY_SIMPLE)
            .setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NONE)
            .build()
            .also { layout = it }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val horizontal = paddingLeft + paddingRight
        val vertical = paddingTop + paddingBottom
        val desired = ceil(Layout.getDesiredWidth(shown, paint)).toInt()
        val available = when (MeasureSpec.getMode(widthMeasureSpec)) {
            MeasureSpec.UNSPECIFIED -> desired
            else -> max(MeasureSpec.getSize(widthMeasureSpec) - horizontal, 0)
        }
        val l = layoutFor(min(desired, available))
        // Wrapped: the widest line, not all the width allowed.
        var widest = 0f
        for (i in 0 until l.lineCount) widest = max(widest, l.getLineWidth(i))
        val width = max(ceil(widest).toInt() + horizontal, suggestedMinimumWidth)
        val height = max(l.height + vertical, suggestedMinimumHeight)
        setMeasuredDimension(
            resolveSize(width, widthMeasureSpec),
            resolveSize(height, heightMeasureSpec))
    }

    override fun onDraw(canvas: Canvas) {
        val l = layoutFor(max(width - paddingLeft - paddingRight, 0))
        val space = height - paddingTop - paddingBottom
        canvas.save()
        canvas.translate(paddingLeft.toFloat(), paddingTop + (space - l.height) / 2f)
        l.draw(canvas)
        canvas.restore()
    }

    // TalkBack announces a button with its label, as for android.widget.Button.
    override fun getAccessibilityClassName(): CharSequence = "android.widget.Button"

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.text = shown
    }

    override fun onPopulateAccessibilityEvent(event: AccessibilityEvent) {
        super.onPopulateAccessibilityEvent(event)
        if (contentDescription == null && shown.isNotEmpty()) event.text.add(shown)
    }

    private companion object {
        /** Sorted, as `obtainStyledAttributes` needs. */
        val STYLE_ATTRS = intArrayOf(
            android.R.attr.textSize,
            android.R.attr.textStyle,
            android.R.attr.textColor,
            android.R.attr.background,
            android.R.attr.minWidth,
            android.R.attr.minHeight,
            android.R.attr.textAppearance,
            android.R.attr.textAllCaps,
            android.R.attr.fontFamily,
            android.R.attr.stateListAnimator,
        ).sortedArray()
        val APPEARANCE_ATTRS = intArrayOf(
            android.R.attr.textSize,
            android.R.attr.textStyle,
            android.R.attr.textColor,
            android.R.attr.textAllCaps,
            android.R.attr.fontFamily,
        ).sortedArray()
        const val DEFAULT_COLOR = 0xFF000000.toInt()
    }
}
