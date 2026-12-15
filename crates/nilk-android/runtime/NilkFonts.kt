package dev.nilk

import android.content.Context
import android.graphics.Typeface
import android.os.Build
import java.util.concurrent.ConcurrentHashMap

/**
 * The app's own fonts: the `.ttf` and `.otf` files in its `assets/`, which
 * `cargo nilk` lists in `nilk/fonts.tsv` (a generated asset) with each
 * one's family, weight and slant, read from the file. `font_family` names
 * one of these families, or else a system family.
 */
object NilkFonts {
    /** The generated list: `family \t weight \t italic (0/1) \t path \t PostScript name`. */
    const val MANIFEST = "nilk/fonts.tsv"

    private class Face(val weight: Int, val italic: Boolean, val path: String)

    @Volatile private var families: Map<String, List<Face>>? = null
    /** Typefaces made from font files, by path (making one reads the file). */
    private val files = ConcurrentHashMap<String, Typeface>()
    /** Resolved typefaces, by family, weight and slant. */
    private val resolved = ConcurrentHashMap<String, Typeface>()

    private fun families(ctx: Context): Map<String, List<Face>> {
        families?.let { return it }
        val out = HashMap<String, MutableList<Face>>()
        try {
            ctx.applicationContext.assets.open(MANIFEST).bufferedReader().useLines { lines ->
                for (line in lines) {
                    if (line.isBlank() || line.startsWith("#")) continue
                    val f = line.split('\t')
                    if (f.size < 4) continue
                    val weight = f[1].toIntOrNull() ?: 400
                    out.getOrPut(f[0]) { ArrayList() }.add(Face(weight, f[2] == "1", f[3]))
                }
            }
        } catch (_: java.io.IOException) {
            // No fonts of its own.
        }
        return out.also { families = it }
    }

    /**
     * The app font for [family] at [weight] and slant, or null if the app
     * has no font of that family. The closest face is picked as CSS does;
     * a face lighter than asked by 200 or more is made bolder, and an
     * upright one slanted, by the system.
     */
    fun typeface(ctx: Context, family: String, weight: Int, italic: Boolean): Typeface? {
        val faces = families(ctx)[family] ?: return null
        val key = "$family\u0000$weight\u0000$italic"
        resolved[key]?.let { return it }
        val face = closest(faces, weight, italic)
        val file = files.getOrPut(face.path) {
            try {
                Typeface.createFromAsset(ctx.applicationContext.assets, face.path)
            } catch (_: RuntimeException) {
                return null
            }
        }
        val synthBold = weight - face.weight >= 200
        val synthItalic = italic && !face.italic
        val typeface = when {
            !synthBold && !synthItalic -> file
            Build.VERSION.SDK_INT >= 28 -> Typeface.create(file, weight, italic)
            else -> Typeface.create(file,
                (if (synthBold) Typeface.BOLD else 0) or (if (italic) Typeface.ITALIC else 0))
        }
        resolved[key] = typeface
        return typeface
    }

    /**
     * CSS's font matching: the asked-for slant if there is one; then the
     * weight itself, else for 400-500 heavier up to 500, then lighter,
     * then heavier; below 400 lighter first; above 500 heavier first.
     */
    private fun closest(faces: List<Face>, weight: Int, italic: Boolean): Face {
        val slanted = faces.filter { it.italic == italic }.ifEmpty { faces }
        fun rank(w: Int): Int {
            val d = w - weight
            return when {
                d == 0 -> 0
                weight in 400..500 && d > 0 && w <= 500 -> d
                weight in 400..500 && d < 0 -> 1000 - d
                weight in 400..500 -> 2000 + d
                weight < 400 && d < 0 -> -d
                weight < 400 -> 1000 + d
                d > 0 -> d
                else -> 1000 - d
            }
        }
        return slanted.minByOrNull { rank(it.weight) }!!
    }
}
