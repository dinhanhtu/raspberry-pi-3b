package us.ninosh.pidashremote

import android.net.Uri

/** Where songs go when the library is open at its top, so a phone does not scatter files among the Pi's own folders. */
internal const val UPLOAD_FOLDER = "Uploads"

/** One song to send; `dir` is the folder under the upload's target that it belongs in. */
internal class Picked(val uri: Uri, val name: String, val size: Long, val dir: String = "")

/** What a batch came to, in the words of the pill that shows it. */
internal fun uploadSummary(stored: Int, already: Int, failed: Int, folder: String, cancelled: Boolean = false): String {
    val parts = mutableListOf<String>()
    if (stored > 0) parts += "Added $stored ${if (stored == 1) "song" else "songs"} to $folder"
    if (already > 0) parts += "$already already there"
    if (failed > 0) parts += "$failed failed"
    if (cancelled) parts += if (parts.isEmpty()) "Cancelled" else "cancelled"
    return parts.joinToString(", ").ifEmpty { "Nothing uploaded" }
}
