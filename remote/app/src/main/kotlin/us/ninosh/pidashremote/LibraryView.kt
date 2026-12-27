package us.ninosh.pidashremote

import org.json.JSONObject

/** One folder or song of the library as drawn. */
internal data class LibraryItem(val path: String, val title: String, val sub: String, val dir: Boolean)

/** GET /native/browse or /native/search: one level of the library, or the files a search found. */
internal data class LibraryView(val items: List<LibraryItem>) {
    companion object {
        fun parse(v: Any): LibraryView =
            LibraryView(BrowseModel(v as JSONObject).items.map { LibraryItem(it.path, it.title, it.sub, it.dir) })
    }
}

internal data class Crumb(val label: String, val path: String)

/** "A/B" -> All music, A, B: each with the folder it opens, so the way back is one tap from anywhere. */
internal fun crumbs(path: String): List<Crumb> {
    val out = mutableListOf(Crumb("All music", ""))
    var at = ""
    for (part in path.split('/').filter { it.isNotEmpty() }) {
        at = if (at.isEmpty()) part else "$at/$part"
        out += Crumb(part, at)
    }
    return out
}

/** The folder above; the top stays the top. */
internal fun parentPath(path: String): String = path.trimEnd('/').substringBeforeLast('/', "")
