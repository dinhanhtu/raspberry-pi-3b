package us.ninosh.pidashremote

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.delay

/** How long typing may pause before the search is asked; the old screen used the same. */
private const val TYPING_MS = 400L

/** What the picker offers: audio files; the Pi turns anything else away by its extension. */
private val UPLOAD_KINDS = arrayOf("audio/*", "application/ogg")

/** The music library: search, or walk the folders, and add a folder or a song to the queue or play it now. */
@Composable
internal fun LibraryScreen(pi: Pi) {
    var path by rememberSaveable { mutableStateOf("") }
    var text by rememberSaveable { mutableStateOf("") }
    var query by rememberSaveable { mutableStateOf("") }
    // The words stay while the pill slides away, so they are kept apart from whether it shows.
    var note by remember { mutableStateOf("") }
    var noteOn by remember { mutableStateOf(false) }
    val uploads = pi.uploads
    // Null follows the folder on show; choosing one in the dialog holds it for the later batches too.
    var dest by rememberSaveable { mutableStateOf<String?>(null) }
    var choosing by remember { mutableStateOf(false) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        uploads.start(uris, uploadTarget(dest, path))
    }
    // A notification is how a batch shows itself in the background; the person is asked once, before choosing, and may say no.
    val context = LocalContext.current
    var afterAsking by remember { mutableStateOf<(() -> Unit)?>(null) }
    val askNotify = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { afterAsking?.invoke(); afterAsking = null }
    fun choose(open: () -> Unit) {
        if (Build.VERSION.SDK_INT >= 33 && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            afterAsking = open
            askNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else open()
    }
    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree ->
        if (tree != null) uploads.startFolder(tree, uploadTarget(dest, path))
    }
    LaunchedEffect(text) { delay(TYPING_MS); query = text.trim() }
    LaunchedEffect(note, noteOn) { if (noteOn) { delay(2000); noteOn = false } }

    val searching = query.isNotEmpty()
    // The asked path is the poll's key: a new folder or query starts from nothing, never from the rows of the last.
    val asked = if (searching) "/native/search?q=" + Form.encode(query) else "/native/browse?path=" + Form.encode(path)
    val view by pi.poll(asked, 30000, LibraryView::parse)
    val list = rememberLazyListState()
    LaunchedEffect(asked) { list.scrollToItem(0) }
    BackHandler(enabled = text.isNotEmpty() || path.isNotEmpty()) {
        if (text.isNotEmpty()) { text = ""; query = "" } else path = parentPath(path)
    }

    // Play replaces the queue and starts the item; Add appends it. A folder goes through the same route as a song.
    fun put(item: LibraryItem, now: Boolean) {
        val pairs = if (now) arrayOf("path", item.path, "replace", "1") else arrayOf("path", item.path)
        pi.remote.write("/act/player/add", { if (pi.check(it)) { note = (if (now) "Playing " else "Added ") + item.title; noteOn = true } }, *pairs)
    }

    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), list, screenPadding(), verticalArrangement = Arrangement.spacedBy(Space.s)) {
            item {
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                    ScreenTitle("Library", Modifier.weight(1f))
                    Row(horizontalArrangement = Arrangement.spacedBy(Space.s)) {
                        RoundButton(Glyph.Folder, "Upload a folder from the phone", { choose { pickFolder.launch(null) } }, enabled = !uploads.active)
                        RoundButton(Glyph.Upload, "Upload songs from the phone", { choose { pick.launch(UPLOAD_KINDS) } }, enabled = !uploads.active)
                    }
                }
            }
            item { UploadTo(uploadTarget(dest, path), !uploads.active) { choosing = true } }
            item { SearchField(text, { text = it }, { text = it; query = it.trim() }, Modifier.padding(bottom = Space.xs)) }
            item {
                if (searching) SectionLabel(view?.let { "${it.items.size} found" } ?: "Searching")
                else Breadcrumbs(path, { path = it })
            }
            val v = view
            when {
                v == null -> item { Skeleton(if (searching) "Searching\u2026" else "Reading the folder\u2026", bars = 4) }
                v.items.isEmpty() -> item {
                    if (searching) GlyphEmptyState(Glyph.Search, "No songs match", "Try another word.")
                    else GlyphEmptyState(Glyph.Library, "Nothing here", "This folder has no music.")
                }
                else -> items(v.items, key = { it.path }) { item ->
                    LibraryRow(item, { path = item.path; text = ""; query = "" }, { put(item, false) }, { put(item, true) })
                }
            }
        }
        if (choosing) DestinationDialog(pi, dest ?: path, { dest = it }, { choosing = false })
        AnimatedVisibility(
            noteOn, Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = Space.s),
            enter = fadeIn() + slideInVertically { -it }, exit = fadeOut() + slideOutVertically { -it },
        ) { LibraryNote(note) }
    }
}
