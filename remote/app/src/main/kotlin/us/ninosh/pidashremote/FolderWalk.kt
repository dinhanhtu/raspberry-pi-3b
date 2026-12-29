package us.ninosh.pidashremote

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract

/** The extensions the Pi stores (`AUDIO_EXT` in src/host/library.rs); anything else in a folder is left behind here, not sent to be refused. */
private val AUDIO = listOf(".flac", ".mp3", ".m4a", ".ogg", ".opus", ".wav", ".wma", ".ape")

internal fun isMusic(name: String) = !name.startsWith('.') && AUDIO.any { name.endsWith(it, ignoreCase = true) }

/** Folder parts joined with one slash, leaving out empty ones. */
internal fun joinFolder(vararg parts: String) = parts.filter { it.isNotEmpty() }.joinToString("/")

/** The picked folder's name, and every song inside it at any depth with the sub-folder it sits in. */
internal class Found(val name: String, val items: List<Picked>)

/** Reads a folder the person granted through the system picker. Slow on a big card: call it off the main thread. */
internal fun walk(context: Context, tree: Uri): Found {
    val resolver = context.contentResolver
    val columns = arrayOf(
        DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME,
        DocumentsContract.Document.COLUMN_MIME_TYPE, DocumentsContract.Document.COLUMN_SIZE,
    )
    val rootId = DocumentsContract.getTreeDocumentId(tree)
    val rootName = resolver.query(DocumentsContract.buildDocumentUriUsingTree(tree, rootId), columns, null, null, null)?.use {
        if (it.moveToFirst()) it.getString(1) else null
    } ?: rootId.substringAfterLast(':').substringAfterLast('/')
    val items = mutableListOf<Picked>()
    val pending = ArrayDeque(listOf(rootId to ""))
    while (pending.isNotEmpty()) {
        val (id, rel) = pending.removeFirst()
        resolver.query(DocumentsContract.buildChildDocumentsUriUsingTree(tree, id), columns, null, null, null)?.use {
            while (it.moveToNext()) {
                val childId = it.getString(0)
                val name = it.getString(1) ?: continue
                if (it.getString(2) == DocumentsContract.Document.MIME_TYPE_DIR) {
                    if (!name.startsWith('.')) pending.addLast(childId to joinFolder(rel, name))
                } else if (isMusic(name)) {
                    val size = if (it.isNull(3)) -1L else it.getLong(3)
                    items += Picked(DocumentsContract.buildDocumentUriUsingTree(tree, childId), name, size, rel)
                }
            }
        }
    }
    return Found(rootName, items.sortedWith(compareBy({ it.dir }, { it.name })))
}
