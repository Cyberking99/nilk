package dev.nilk

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.PorterDuff
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.util.Log
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Navigation's native containers: sizes in dp, as Rust's. */
object NilkNav {
    /** A screen's header, below the status bar. */
    const val HEADER_DP = 56f
    /** The tab bar, above the navigation bar. */
    const val TAB_BAR_DP = 56f
    /** A tab's icon, above its label. */
    const val TAB_ICON_DP = 24f
    /** How long a push or pop takes. */
    const val DURATION_MS = 300L

    // `Transition` codes, as `nilk-android` sends them.
    const val NONE = 0
    const val PUSH = 1
    const val POP = 2

    const val DIVIDER = 0x1F000000

    /**
     * Where [screen] keeps its content clear of its header and its tab
     * bar: left, top, right, bottom in dp. `top` and `bottom` are the
     * window's unsafe area, which the header and the tab bar extend into.
     */
    @JvmStatic
    fun screenInsets(screen: View, top: Float, bottom: Float): FloatArray {
        val s = screen as? NilkScreen ?: return FloatArray(4)
        s.statusDp = top
        s.requestLayout()
        val tabs = s.parent as? NilkTabs
        tabs?.setBottom(bottom)
        return floatArrayOf(
            0f,
            if (s.header) top + HEADER_DP else 0f,
            0f,
            if (tabs != null) bottom + TAB_BAR_DP else 0f,
        )
    }

    @JvmStatic
    fun setStack(navigator: View, screens: Array<View>, transition: Int) =
        (navigator as NilkNavigator).setStack(screens, transition)

    fun dp(view: View, v: Float): Int = (v * view.resources.displayMetrics.density).roundToInt()

    /** Tab icons by asset path, decoded once; null if it couldn't be. */
    private val tabIcons = HashMap<String, Bitmap?>()

    /**
     * The tab icon at [path] in the app's assets, decoded at about the size
     * it's drawn at. Icons are small and few, so they're decoded on the
     * main thread, once each.
     */
    fun tabIcon(ctx: Context, path: String): Bitmap? = tabIcons.getOrPut(path) {
        try {
            val size = (TAB_ICON_DP * ctx.resources.displayMetrics.density).roundToInt()
            val bytes = ctx.assets.open(path).use { it.readBytes() }
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            // The largest power-of-two step that keeps it at least `size`.
            var sample = 1
            while (bounds.outWidth / (sample * 2) >= size && bounds.outHeight / (sample * 2) >= size) {
                sample *= 2
            }
            val opts = BitmapFactory.Options().apply { inSampleSize = sample }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
                ?: run { Log.w("Nilk", "tab icon $path: not an image"); null }
        } catch (e: java.io.IOException) {
            Log.w("Nilk", "tab icon $path: ${e.message}")
            null
        }
    }

    /** [attr]'s colours in [ctx]'s theme, which follows dark mode. */
    fun themeColors(ctx: Context, attr: Int): ColorStateList? {
        val a = ctx.obtainStyledAttributes(intArrayOf(attr))
        try {
            return a.getColorStateList(0)
        } finally {
            a.recycle()
        }
    }

    /** [attr]'s colour in [ctx]'s theme (its default state's). */
    fun themeColor(ctx: Context, attr: Int): Int = themeColors(ctx, attr)?.defaultColor ?: 0

    /** The selected tab: indigo 500, or indigo 200 on the dark bar. */
    fun accent(ctx: Context): Int =
        if (NilkActivity.isNight(ctx)) 0xFF9FA8DA.toInt() else 0xFF3F51B5.toInt()

    /** [attr]'s drawable in [ctx]'s theme; null if it has none. */
    fun themeDrawable(ctx: Context, attr: Int): Drawable? {
        val a = ctx.obtainStyledAttributes(intArrayOf(attr))
        try {
            return a.getDrawable(0)
        } finally {
            a.recycle()
        }
    }
}

/**
 * A screen of a [NilkNavigator] or a tab of [NilkTabs]: Rust lays out its
 * content, below its [header] (a [NilkHeader]) if it has one.
 * Opaque, so the screen below it doesn't show through while it moves.
 */
class NilkScreen(context: Context) : NilkView(context) {
    var title: String? = null
        set(v) { field = v; bar?.title = v }
    var tabTitle: String? = null
        set(v) { field = v; (parent as? NilkTabs)?.refresh() }
    /** Its icon in a tab bar: a path in the app's assets. */
    var tabIcon: String? = null
        set(v) { field = v; (parent as? NilkTabs)?.refresh() }
    /** Its icon while selected; [tabIcon] without one. */
    var tabSelectedIcon: String? = null
        set(v) { field = v; (parent as? NilkTabs)?.refresh() }
    var header = false
        set(v) { field = v; updateBar() }
    var modal = false
        set(v) { field = v; updateBar() }
    /**
     * A modal, or a screen above one: its navigator shows it over the
     * whole window (a tab bar included). Set before it is inserted.
     */
    var presented = false
    /** Whether its header shows back: set by its navigator. */
    var canGoBack = false
        set(v) { field = v; updateBar() }
    /** The status bar above the header, in dp. */
    var statusDp = 0f
    private var bar: NilkHeader? = null

    init {
        applyColors()
    }

    /** The title the tab bar shows. */
    val label: String get() = tabTitle ?: title ?: ""

    private fun updateBar() {
        if (!header) {
            bar?.let { removeView(it) }
            bar = null
            return
        }
        val t = bar ?: NilkHeader(context).also {
            it.elevation = NilkNav.dp(this, 2f).toFloat()
            it.title = title
            it.onNavigation = { (context as NilkActivity).goBack() }
            bar = it
            applyColors()
            // Last: Rust's children keep their indices.
            addView(it)
        }
        if (canGoBack) {
            t.setNavigation(
                if (modal) {
                    context.getDrawable(android.R.drawable.ic_menu_close_clear_cancel)
                } else {
                    NilkNav.themeDrawable(context, android.R.attr.homeAsUpIndicator)
                },
                if (modal) "Close" else "Back")
        } else {
            t.setNavigation(null, null)
        }
    }

    /** After a switch to or from dark mode: the theme's new colours. */
    fun themeChanged() {
        applyColors()
        // The back arrow is tinted when it is loaded.
        updateBar()
    }

    private fun applyColors() {
        val background = NilkNav.themeColor(context, android.R.attr.colorBackground)
        setBackgroundColor(background)
        bar?.let {
            it.setBackgroundColor(background)
            // Set, not left to the theme's title appearance: a header made
            // after a switch to dark mode drew its title in the light
            // theme's colour.
            it.setTitleColor(NilkNav.themeColor(context, android.R.attr.textColorPrimary))
        }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        bar?.let {
            val f = (it.layoutParams as? Frame) ?: Frame()
            val status = NilkNav.dp(this, statusDp)
            f.x = 0
            f.y = 0
            f.width = MeasureSpec.getSize(widthMeasureSpec)
            f.height = status + NilkNav.dp(this, NilkNav.HEADER_DP)
            it.setPadding(0, status, 0, 0)
            it.layoutParams = f
        }
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }
}

/**
 * A stack of [NilkScreen]s showing the top one. Pushes slide in from the
 * end, modals from the bottom; the screen below stays (hidden), keeping
 * its views. A popped screen is removed by Rust before [setStack] says it
 * was a pop: it stays drawn while it slides out.
 *
 * Presented screens (a modal and those above it) go in an [overlay] over
 * the whole window, not in the navigator, which may sit above a tab bar.
 * Rust lays them out at the window's size, from (0, 0).
 */
class NilkNavigator(context: Context) : NilkView(context) {
    private var stack: List<View> = emptyList()
    /** Removed screens still drawn, until they have slid out: by parent. */
    private val leaving = mutableMapOf<View, ViewGroup>()
    private val animating = mutableSetOf<View>()
    /** A predictive back gesture is moving the top screen. */
    private var gesture = false
    private val ease = DecelerateInterpolator(2f)
    /** Holds the presented screens, above the app's root view. */
    private var overlay: NilkView? = null

    private fun isPresented(v: View) = (v as? NilkScreen)?.presented == true

    private fun overlay(): NilkView = overlay ?: NilkView(context).also {
        overlay = it
        it.visibility = if (isShown) VISIBLE else INVISIBLE
        if (isAttachedToWindow) attachOverlay(it)
    }

    private fun attachOverlay(o: NilkView) {
        // As big as the root view, and drawn over it.
        (context as NilkActivity).addContentView(
            o, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        )
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        overlay?.let { if (it.parent == null) attachOverlay(it) }
    }

    override fun onDetachedFromWindow() {
        overlay?.let { (it.parent as? ViewGroup)?.removeView(it) }
        super.onDetachedFromWindow()
    }

    // Hidden with its tab: so are its presented screens.
    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        overlay?.visibility = if (isVisible) VISIBLE else INVISIBLE
    }

    override fun addView(child: View, index: Int) {
        if (!isPresented(child)) {
            super.addView(child, index)
            return
        }
        val o = overlay()
        if (child.parent === o) o.removeView(child)
        // Rust counts every screen; the presented ones come last.
        o.addView(child, (index - childCount).coerceIn(0, o.childCount))
    }

    override fun removeView(view: View) {
        val parent = if (view.parent === overlay) overlay!! else this
        if (view === stack.lastOrNull()) {
            parent.startViewTransition(view)
            leaving[view] = parent
            // Not slid out by a pop (a replace or a reset): gone now.
            post { if (view !in animating) finishLeaving(view) }
        }
        if (parent === this) super.removeView(view) else parent.removeView(view)
    }

    private fun finishLeaving(view: View) {
        leaving.remove(view)?.endViewTransition(view)
        view.translationX = 0f
        view.translationY = 0f
    }

    /**
     * How far a modal slides: the window's height, for a presented one (a
     * new overlay has no size yet).
     */
    private fun slide(v: View): Float = (if (isPresented(v)) rootView.height else height).toFloat()

    private fun isModal(v: View) = (v as? NilkScreen)?.modal == true

    fun setStack(screens: Array<View>, transition: Int) {
        val old = stack.lastOrNull()
        val top = screens.lastOrNull() ?: return
        stack = screens.toList()
        for ((i, s) in screens.withIndex()) (s as? NilkScreen)?.canGoBack = i > 0
        val w = width.toFloat()
        val h = height.toFloat()
        val moving = gesture
        gesture = false
        for (s in screens) {
            s.animate().cancel()
            s.visibility = if (s === top) VISIBLE else INVISIBLE
            if (s !== top || !moving) {
                s.translationX = 0f
                s.translationY = 0f
            }
        }
        if (old == null || old === top || transition == NilkNav.NONE || w == 0f) {
            old?.let { finishLeaving(it) }
            return
        }
        old.animate().cancel()
        old.visibility = VISIBLE
        animating.add(old)
        val done = Runnable {
            animating.remove(old)
            if (old in leaving) {
                finishLeaving(old)
            } else {
                // Still in the stack, below the new top.
                if (old !== stack.lastOrNull()) old.visibility = INVISIBLE
                old.translationX = 0f
                old.translationY = 0f
            }
        }
        if (transition == NilkNav.PUSH) {
            if (isModal(top)) {
                top.translationY = slide(top)
                top.animate().translationY(0f).setInterpolator(ease).setDuration(NilkNav.DURATION_MS)
                    .withEndAction(done).start()
            } else {
                top.translationX = w
                top.animate().translationX(0f).setInterpolator(ease).setDuration(NilkNav.DURATION_MS).start()
                old.animate().translationX(-w * 0.3f).setInterpolator(ease)
                    .setDuration(NilkNav.DURATION_MS).withEndAction(done).start()
            }
        } else {
            if (isModal(old)) {
                old.animate().translationY(slide(old)).setInterpolator(ease).setDuration(NilkNav.DURATION_MS)
                    .withEndAction(done).start()
            } else {
                if (!moving) top.translationX = -w * 0.3f
                top.animate().translationX(0f).setInterpolator(ease).setDuration(NilkNav.DURATION_MS).start()
                old.animate().translationX(w).setInterpolator(ease).setDuration(NilkNav.DURATION_MS)
                    .withEndAction(done).start()
            }
        }
    }

    // Predictive back (Android 14+): the top screen follows the gesture,
    // the one below shows; if the gesture completes, Rust pops.

    private fun below(): View? = if (stack.size < 2) null else stack[stack.size - 2]

    fun backStarted() {
        val below = below() ?: return
        val top = stack.last()
        top.animate().cancel()
        below.animate().cancel()
        gesture = true
        below.visibility = VISIBLE
        if (!isModal(top)) below.translationX = -width * 0.3f
    }

    fun backProgressed(progress: Float) {
        if (!gesture) return
        val below = below() ?: return
        val top = stack.last()
        if (isModal(top)) {
            top.translationY = slide(top) * progress * 0.5f
        } else {
            top.translationX = width * progress
            below.translationX = -width * 0.3f * (1 - progress)
        }
    }

    fun backCancelled() {
        if (!gesture) return
        gesture = false
        val below = below() ?: return
        val top = stack.last()
        top.animate().translationX(0f).translationY(0f).setDuration(NilkNav.DURATION_MS / 2).start()
        below.animate().translationX(-width * 0.3f).setDuration(NilkNav.DURATION_MS / 2).withEndAction {
            below.visibility = INVISIBLE
            below.translationX = 0f
        }.start()
    }
}

/**
 * Tabs: Rust shows one [NilkScreen] (hiding the others, which keep their
 * views); a bottom bar, built from the screens' titles, selects one.
 */
class NilkTabs(context: Context) : NilkView(context) {
    var node = 0L
    var listening = false
    var selected = 0
        set(v) { field = v; refresh() }
    /** The navigation bar below the tab bar, in dp. */
    private var bottomDp = 0f
    private val bar = NilkTabBar(context).apply {
        setBackgroundColor(NilkNav.themeColor(context, android.R.attr.colorBackground))
        elevation = NilkNav.dp(this@NilkTabs, 8f).toFloat()
    }

    init {
        addView(bar)
    }

    fun setBottom(dp: Float) {
        if (dp != bottomDp) {
            bottomDp = dp
            requestLayout()
        }
    }

    private fun screens(): List<NilkScreen> =
        (0 until childCount).mapNotNull { getChildAt(it) as? NilkScreen }

    /** Rebuilds the bar's items: each screen's icon (if it has one) above
     *  its label. */
    fun refresh() {
        bar.removeAllViews()
        for ((i, s) in screens().withIndex()) {
            val on = i == selected
            // Dark-mode aware; the icon takes the same colour as the label.
            val color = if (on) NilkNav.accent(context)
                else NilkNav.themeColor(context, android.R.attr.textColorSecondary)
            val iconPath = (if (on) s.tabSelectedIcon else null) ?: s.tabIcon
            val icon = iconPath?.let { NilkNav.tabIcon(context, it) }
            val item = NilkTabItem(context, s.label, icon, color, on).apply {
                isSelected = on
                contentDescription = s.label
                val ripple = TypedValue()
                if (context.theme.resolveAttribute(
                        android.R.attr.selectableItemBackgroundBorderless, ripple, true)
                ) {
                    setBackgroundResource(ripple.resourceId)
                }
                setOnClickListener {
                    if (listening && i != selected) {
                        NilkEvents.send(node, NilkEvents.TAB_SELECTED, i.toFloat())
                    }
                }
            }
            bar.addView(item)
        }
    }

    /** After a switch to or from dark mode: the theme's new colours. */
    fun themeChanged() {
        bar.setBackgroundColor(NilkNav.themeColor(context, android.R.attr.colorBackground))
        refresh()
    }

    override fun onViewAdded(child: View) {
        super.onViewAdded(child)
        if (child is NilkScreen) refresh()
    }

    override fun onViewRemoved(child: View) {
        super.onViewRemoved(child)
        if (child is NilkScreen) refresh()
    }

    override fun addView(child: View, index: Int) {
        // Rust's children go below the bar, whatever their index.
        val i = if (child !== bar && (index < 0 || index >= childCount)) childCount - 1 else index
        super.addView(child, if (child === bar) -1 else i.coerceAtLeast(0))
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val f = (bar.layoutParams as? Frame) ?: Frame()
        val bottom = NilkNav.dp(this, bottomDp)
        val height = NilkNav.dp(this, NilkNav.TAB_BAR_DP) + bottom
        f.x = 0
        f.y = MeasureSpec.getSize(heightMeasureSpec) - height
        f.width = MeasureSpec.getSize(widthMeasureSpec)
        f.height = height
        bar.setPadding(0, 0, 0, bottom)
        bar.layoutParams = f
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }
}

/**
 * The tab bar: its items side by side, sharing its width equally (as a
 * horizontal `LinearLayout` of weight-1 children does: each its share of
 * what's left, rounded down), the full height above its bottom padding
 * (the navigation bar).
 */
class NilkTabBar(context: Context) : ViewGroup(context) {
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = MeasureSpec.getSize(heightMeasureSpec)
        setMeasuredDimension(width, height)
        val itemHeight = max(height - paddingTop - paddingBottom, 0)
        var remaining = width
        var weights = childCount.toFloat()
        for (i in 0 until childCount) {
            val share = (remaining / weights).toInt()
            remaining -= share
            weights -= 1f
            getChildAt(i).measure(
                MeasureSpec.makeMeasureSpec(share, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(itemHeight, MeasureSpec.EXACTLY))
        }
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        var x = paddingLeft
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            c.layout(x, paddingTop, x + c.measuredWidth, paddingTop + c.measuredHeight)
            x += c.measuredWidth
        }
    }
}

/**
 * A tab bar item: its icon (if any, tinted [color]) above its label,
 * centred together, drawn as an `ImageView` (`FIT_CENTER`) above a
 * wrap-content `TextView` in a vertical `LinearLayout` would draw them.
 */
class NilkTabItem(
    context: Context, label: String, private val icon: Bitmap?, color: Int, bold: Boolean,
) : View(context) {
    private val text = label
    private val paint = android.text.TextPaint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
        density = resources.displayMetrics.density
        // Smaller under an icon, as in Material's bottom navigation.
        textSize = TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_SP, if (icon != null) 12f else 14f, resources.displayMetrics)
        typeface = if (bold) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
        this.color = color
    }
    /** Single-colour icons take the item's colour. */
    private val iconPaint = android.graphics.Paint(
        android.graphics.Paint.FILTER_BITMAP_FLAG or android.graphics.Paint.DITHER_FLAG,
    ).apply {
        colorFilter = android.graphics.PorterDuffColorFilter(color, PorterDuff.Mode.SRC_IN)
    }
    private val iconMatrix = android.graphics.Matrix()
    private val iconSize = if (icon != null) NilkNav.dp(this, NilkNav.TAB_ICON_DP) else 0
    private var layout: android.text.Layout? = null

    /** The label laid out as a wrap-content TextView at most [max] wide. */
    private fun label(max: Int): android.text.Layout {
        layout?.takeIf { it.width <= max }?.let { return it }
        val boring = android.text.BoringLayout.isBoring(text, paint)
        val l = if (boring != null && boring.width <= max) {
            android.text.BoringLayout.make(
                text, paint, boring.width, android.text.Layout.Alignment.ALIGN_CENTER,
                1f, 0f, boring, true)
        } else {
            val desired = kotlin.math.ceil(android.text.Layout.getDesiredWidth(text, paint)).toInt()
            android.text.StaticLayout.Builder
                .obtain(text, 0, text.length, paint, min(desired, max).coerceAtLeast(0))
                .setAlignment(android.text.Layout.Alignment.ALIGN_CENTER)
                .setIncludePad(true)
                .setUseLineSpacingFromFallbacks(true)
                .setBreakStrategy(android.text.Layout.BREAK_STRATEGY_HIGH_QUALITY)
                .setHyphenationFrequency(android.text.Layout.HYPHENATION_FREQUENCY_NONE)
                .build()
        }
        layout = l
        return l
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        layout = null
    }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val l = label(width)
        val labelWidth = l.width
        // Top of the centred column, in whole pixels as LinearLayout puts it.
        var y = (height - (iconSize + l.height)) / 2
        if (icon != null) {
            iconMatrix.setRectToRect(
                android.graphics.RectF(0f, 0f, icon.width.toFloat(), icon.height.toFloat()),
                android.graphics.RectF(0f, 0f, iconSize.toFloat(), iconSize.toFloat()),
                android.graphics.Matrix.ScaleToFit.CENTER)
            iconMatrix.postTranslate(((width - iconSize) / 2).toFloat(), y.toFloat())
            canvas.drawBitmap(icon, iconMatrix, iconPaint)
            y += iconSize
        }
        canvas.save()
        canvas.translate(((width - labelWidth) / 2).toFloat(), y.toFloat())
        // Clipped to the label's box, as a TextView clips to its bounds (a
        // bold glyph's edge can stand past its advance).
        canvas.clipRect(0, 0, labelWidth, l.height)
        l.draw(canvas)
        canvas.restore()
    }
}


/**
 * A screen's header: a navigation button (back or close) at the start and
 * the title after it, laid out below the status bar (its top padding) as
 * the theme's `toolbarStyle` lays out an `android.widget.Toolbar`: the
 * title at the content inset (or the larger inset after a navigation
 * button), both centred vertically. Drawn by Nilk (#173).
 */
class NilkHeader(context: Context) : ViewGroup(context) {
    private val button = NilkHeaderButton(context)
    private val titleView = NilkHeaderTitle(context)
    private val insetStart: Int
    private val insetEnd: Int
    private val insetWithNavigation: Int

    var title: String?
        get() = titleView.text
        set(v) { titleView.text = v }

    /** Called when the navigation button is pressed. */
    var onNavigation: (() -> Unit)? = null

    init {
        val attrs = intArrayOf(
            android.R.attr.contentInsetStart,
            android.R.attr.contentInsetEnd,
            android.R.attr.titleTextAppearance,
            android.R.attr.contentInsetStartWithNavigation,
        )
        val sorted = attrs.sortedArray()
        val a = context.obtainStyledAttributes(null, sorted, android.R.attr.toolbarStyle, 0)
        try {
            fun at(attr: Int) = sorted.indexOf(attr)
            insetStart = a.getDimensionPixelOffset(at(android.R.attr.contentInsetStart), NilkNav.dp(this, 16f))
            insetEnd = a.getDimensionPixelOffset(at(android.R.attr.contentInsetEnd), 0)
            insetWithNavigation = a.getDimensionPixelOffset(
                at(android.R.attr.contentInsetStartWithNavigation), NilkNav.dp(this, 72f))
            titleView.setAppearance(a.getResourceId(at(android.R.attr.titleTextAppearance), 0))
        } finally {
            a.recycle()
        }
        button.setOnClickListener { onNavigation?.invoke() }
        button.visibility = GONE
        addView(button)
        addView(titleView)
    }

    /** The navigation button's icon and description; null hides it. */
    fun setNavigation(icon: Drawable?, description: String?) {
        button.icon = icon
        button.contentDescription = description
        button.visibility = if (icon != null) VISIBLE else GONE
        requestLayout()
    }

    fun setTitleColor(color: Int) = titleView.setColor(color)

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = MeasureSpec.getSize(heightMeasureSpec)
        setMeasuredDimension(width, height)
        val content = max(height - paddingTop - paddingBottom, 0)
        val buttonWidth = if (button.visibility != GONE) max(button.minimumWidth, content) else 0
        button.measure(
            MeasureSpec.makeMeasureSpec(buttonWidth, MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec(content, MeasureSpec.EXACTLY))
        val available = max(width - titleStart() - insetEnd - paddingLeft - paddingRight, 0)
        titleView.measure(
            MeasureSpec.makeMeasureSpec(available, MeasureSpec.AT_MOST),
            MeasureSpec.makeMeasureSpec(content, MeasureSpec.AT_MOST))
    }

    /** Where the title starts, from the start edge. */
    private fun titleStart(): Int =
        if (button.visibility != GONE) max(button.measuredWidth, insetWithNavigation) else insetStart

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val width = r - l
        val content = b - t - paddingTop - paddingBottom
        val rtl = layoutDirection == LAYOUT_DIRECTION_RTL
        fun place(v: View, start: Int) {
            val top = paddingTop + (content - v.measuredHeight) / 2
            val left = if (rtl) width - paddingRight - start - v.measuredWidth else paddingLeft + start
            v.layout(left, top, left + v.measuredWidth, top + v.measuredHeight)
        }
        if (button.visibility != GONE) place(button, 0)
        place(titleView, titleStart())
    }

    // Touches on the header don't reach what's below it, as on a Toolbar.
    @android.annotation.SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: android.view.MotionEvent): Boolean = true
}

/**
 * A header's navigation button: its icon centred, unscaled, in a square
 * the header's height (at least 56 dp), with a borderless ripple, as the
 * theme's toolbar navigation `ImageButton`.
 */
class NilkHeaderButton(context: Context) : View(context) {
    /** Takes the button's state, as an ImageView's drawable does: the
     *  theme tints the back arrow by state (dimmed when disabled). */
    var icon: Drawable? = null
        set(v) {
            field?.callback = null
            field = v
            v?.callback = this
            v?.state = drawableState
            invalidate()
        }

    override fun drawableStateChanged() {
        super.drawableStateChanged()
        icon?.let { if (it.isStateful && it.setState(drawableState)) invalidate() }
    }

    override fun verifyDrawable(who: Drawable): Boolean = who === icon || super.verifyDrawable(who)

    override fun jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState()
        icon?.jumpToCurrentState()
    }

    init {
        minimumWidth = NilkNav.dp(this, 56f)
        isClickable = true
        isFocusable = true
        NilkNav.themeDrawable(context, android.R.attr.selectableItemBackgroundBorderless)
            ?.let { background = it }
    }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val d = icon ?: return
        val w = d.intrinsicWidth
        val h = d.intrinsicHeight
        // As ImageView's CENTER: rounded to whole pixels, not scaled.
        val x = Math.round((width - paddingLeft - paddingRight - w) * 0.5f) + paddingLeft
        val y = Math.round((height - paddingTop - paddingBottom - h) * 0.5f) + paddingTop
        d.setBounds(0, 0, w, h)
        canvas.save()
        canvas.clipRect(0, 0, width, height)
        canvas.translate(x.toFloat(), y.toFloat())
        d.draw(canvas)
        canvas.restore()
    }

    override fun getAccessibilityClassName(): CharSequence = "android.widget.ImageButton"
}

/**
 * A header's title: one line, cut with an ellipsis, in the theme's toolbar
 * title appearance, drawn as a wrap-content `TextView` (and clipped to its
 * box as one).
 */
class NilkHeaderTitle(context: Context) : View(context) {
    private val paint = android.text.TextPaint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
        density = resources.displayMetrics.density
        textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 20f, resources.displayMetrics)
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }
    private var layout: android.text.Layout? = null

    var text: String? = null
        set(v) {
            if (v == field) return
            field = v
            layout = null
            requestLayout()
            invalidate()
        }

    /** Reads size and font from a text appearance (0: keep the defaults). */
    fun setAppearance(res: Int) {
        if (res == 0) return
        val attrs = intArrayOf(
            android.R.attr.textSize, android.R.attr.textStyle, android.R.attr.fontFamily,
        ).sortedArray()
        val a = context.obtainStyledAttributes(res, attrs)
        try {
            val size = a.getDimensionPixelSize(attrs.indexOf(android.R.attr.textSize), -1)
            if (size > 0) paint.textSize = size.toFloat()
            val style = a.getInt(attrs.indexOf(android.R.attr.textStyle), Typeface.NORMAL)
            val family = a.getString(attrs.indexOf(android.R.attr.fontFamily))
            if (family != null || style != Typeface.NORMAL) paint.typeface = Typeface.create(family, style)
        } finally {
            a.recycle()
        }
        layout = null
    }

    fun setColor(color: Int) {
        paint.color = color
        invalidate()
    }

    private fun layoutFor(max: Int): android.text.Layout {
        layout?.takeIf { it.width <= max }?.let { return it }
        val full = text.orEmpty()
        val shown = android.text.TextUtils.ellipsize(
            full, paint, max.toFloat(), android.text.TextUtils.TruncateAt.END)
        val metrics = android.text.BoringLayout.isBoring(shown, paint)
        val l = if (metrics != null) {
            android.text.BoringLayout.make(
                shown, paint, min(metrics.width, max).coerceAtLeast(0),
                android.text.Layout.Alignment.ALIGN_NORMAL, 1f, 0f, metrics, true)
        } else {
            val w = min(kotlin.math.ceil(android.text.Layout.getDesiredWidth(shown, paint)).toInt(), max)
            android.text.StaticLayout.Builder.obtain(shown, 0, shown.length, paint, w.coerceAtLeast(0))
                .setIncludePad(true)
                .setMaxLines(1)
                .setUseLineSpacingFromFallbacks(true)
                .build()
        }
        layout = l
        return l
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val max = if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED) {
            Int.MAX_VALUE
        } else {
            MeasureSpec.getSize(widthMeasureSpec)
        }
        layout = null
        val l = layoutFor(max)
        setMeasuredDimension(l.width, l.height)
    }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val l = layoutFor(width)
        canvas.save()
        canvas.clipRect(0, 0, width, height)
        l.draw(canvas)
        canvas.restore()
    }

    override fun getAccessibilityClassName(): CharSequence = "android.widget.TextView"

    override fun onInitializeAccessibilityNodeInfo(info: android.view.accessibility.AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.text = text
    }
}

