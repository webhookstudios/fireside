package io.github.webhookstudios.fireside.ui

import android.net.Uri
import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.AnchoredDraggableDefaults
import androidx.compose.foundation.gestures.AnchoredDraggableState
import androidx.compose.foundation.gestures.DraggableAnchors
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.anchoredDraggable
import androidx.compose.foundation.gestures.animateTo
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Imported
import io.github.webhookstudios.fireside.core.Kind
import io.github.webhookstudios.fireside.core.Pin
import kotlinx.coroutines.launch

enum class Tab(val route: String, val label: String, @DrawableRes val icon: Int, @DrawableRes val chosen: Int) {
    Home("home", "Home", R.drawable.ph_house, R.drawable.ph_house_fill),
    Videos("videos", "Videos", R.drawable.ph_film_strip, R.drawable.ph_film_strip_fill),
    Music("music", "Music", R.drawable.ph_music_notes, R.drawable.ph_music_notes_fill),
    Tv("tv", "Live TV", R.drawable.ph_television_simple, R.drawable.ph_television_simple_fill),
}

/** Where a screen can send a person. */
class Go(private val nav: NavHostController) {
    fun to(route: String) = nav.navigate(route) { launchSingleTop = true }
    fun album(id: Long) = to("album/$id")
    fun artist(name: String) = to("artist?name=${Uri.encode(name)}")
    fun playlist(name: String) = to("playlist?name=${Uri.encode(name)}")
    fun folder(path: String) = to("folder?path=${Uri.encode(path)}")
    fun musicFolder(path: String) = to("music-folder?path=${Uri.encode(path)}")
    fun pin(p: Pin) = when (p.kind) {
        Kind.Videos -> folder(p.id)
        Kind.Music -> musicFolder(p.id)
        Kind.Playlists -> playlist(p.id)
    }
    /** Which folders show in Videos, or in Music. */
    fun folders(video: Boolean) = to(if (video) "folders/videos" else "folders/music")
    fun back() {
        nav.popBackStack()
    }

    /** Told of a tab as it's picked: it may open on a page further in, where it was left. */
    var onTab: (Tab) -> Unit = {}

    fun tab(t: Tab) {
        onTab(t)
        nav.navigate(t.route) {
            popUpTo(nav.graph.findStartDestination().id) { saveState = true }
            launchSingleTop = true
            restoreState = true
        }
    }
}

enum class Sheet { Closed, Open }

@Composable
fun App() {
    val nav = rememberNavController()
    val go = remember(nav) { Go(nav) }
    val context = LocalContext.current
    val tabs = if (rememberSettings().live_tv) Tab.entries else Tab.entries - Tab.Tv
    var incoming by remember { mutableStateOf<Request.Channels?>(null) }
    val now by rememberNow()
    val scope = rememberCoroutineScope()
    val bars = remember { SnackbarHostState() }
    // Kept through turning the phone, so the full player stays open.
    val sheet = rememberSaveable(saver = AnchoredDraggableState.Saver<Sheet>()) { AnchoredDraggableState(Sheet.Closed) }
    val fling = AnchoredDraggableDefaults.flingBehavior(sheet)
    fun open() {
        // A video has a screen of its own.
        if (PlayerLink.now.value.video) PlayerLink.openVideo(context) else scope.launch { sheet.animateTo(Sheet.Open, tween(320)) }
    }
    fun close() {
        scope.launch { sheet.animateTo(Sheet.Closed, tween(260)) }
    }

    ShowNotices(bars)
    val request by MainActivity.requests.collectAsStateWithLifecycle()
    LaunchedEffect(request, now.active) {
        when (val r = request) {
            is Request.Channels -> incoming = r
            Request.Playing -> if (now.active) open() else return@LaunchedEffect
            null -> return@LaunchedEffect
        }
        MainActivity.requests.value = null
    }
    var wasActive by remember { mutableStateOf(false) }
    LaunchedEffect(now.active) {
        if (wasActive && !now.active && sheet.currentValue == Sheet.Open) close()
        wasActive = now.active
    }
    LaunchedEffect(now.video) { if (now.video && sheet.currentValue == Sheet.Open) close() }

    BoxWithConstraints(Modifier.fillMaxSize().background(sedge.page)) {
        val wide = maxWidth >= 640.dp
        val tall = constraints.maxHeight.toFloat()
        LaunchedEffect(tall) {
            sheet.updateAnchors(DraggableAnchors { Sheet.Closed at tall; Sheet.Open at 0f }, sheet.currentValue)
        }
        val drag = if (now.video) Modifier else Modifier.anchoredDraggable(sheet, Orientation.Vertical, flingBehavior = fling)
        val showing by remember { derivedStateOf { !sheet.offset.isNaN() && sheet.offset < tall - 1 } }
        val entry by nav.currentBackStackEntryAsState()
        val route = entry?.destination?.route.orEmpty()
        var tab by rememberSaveable { mutableStateOf(Tab.Home) }
        LaunchedEffect(route) { Tab.entries.firstOrNull { it.route == route }?.let { tab = it } }
        SideEffect { go.onTab = { tab = it } }
        // Pressing the tab you're on goes back to its first page.
        // Back from a page the full player opened leads to the player again.
        var from by rememberSaveable { mutableStateOf("") }
        var visiting by rememberSaveable { mutableStateOf(false) }
        LaunchedEffect(entry?.id) {
            val at = entry?.id ?: return@LaunchedEffect
            if (from.isEmpty()) return@LaunchedEffect
            if (at != from) visiting = nav.previousBackStackEntry?.id == from || visiting
            else if (visiting) {
                from = ""
                visiting = false
                if (now.active && !now.video) open()
            }
        }
        val pick: (Tab) -> Unit = { from = ""; if (it == tab && route != it.route) nav.popBackStack(it.route, false) else if (it != tab) go.tab(it) }

        if (wide) {
            Row(Modifier.fillMaxSize()) {
                Rail(tabs, tab, pick)
                Column(Modifier.weight(1f).windowInsetsPadding(WindowInsets.displayCutout.only(WindowInsetsSides.End))) {
                    Pages(nav, go, Modifier.weight(1f))
                    AnimatedVisibility(now.active, enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) {
                        Box(Modifier.background(sedge.bar).windowInsetsPadding(WindowInsets.navigationBars)) { MiniPlayer(now, drag, ::open) }
                    }
                }
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Pages(nav, go, Modifier.weight(1f))
                Column(Modifier.fillMaxWidth().background(sedge.bar)) {
                    AnimatedVisibility(now.active, enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) { MiniPlayer(now, drag, ::open) }
                    TabBar(tabs, tab, pick)
                }
            }
        }

        if (showing) {
            Box(Modifier.offset { IntOffset(0, sheet.requireOffset().toInt().coerceAtLeast(0)) }) {
                NowPlaying(now, drag, open = sheet.targetValue == Sheet.Open, onClose = ::close, onGo = { from = entry?.id.orEmpty(); visiting = false; close(); it(go) })
            }
        }
        // Above the full player, so a notice is seen there too.
        Notices(
            bars,
            Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.navigationBars).padding(bottom = if (showing) 12.dp else if (wide) 72.dp else if (now.active) 136.dp else 72.dp),
        )
        incoming?.let { r ->
            AlertDialog(
                onDismissRequest = { incoming = null }, containerColor = sedge.popover,
                title = { Text("Add these channels?", style = MaterialTheme.typography.titleLarge) },
                text = { Text("“${r.name}” is a list of channels or files. Its channels will be added to Live TV.", style = MaterialTheme.typography.bodyMedium) },
                confirmButton = { QuietButton("Add channels") { incoming = null; doing { say(Fireside.get<Imported>("tv_file", "name" to r.name, "text" to r.text).words); Fireside.changed() }; go.tab(Tab.Tv) } },
                dismissButton = { QuietButton("Cancel", color = sedge.muted) { incoming = null } },
            )
        }
    }
}

/** Shows messages as they come, on whichever screen is in front. */
@Composable
fun ShowNotices(bars: SnackbarHostState) {
    val life = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(bars) {
        life.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            for (n in notices) {
                bars.currentSnackbarData?.dismiss()
                launch {
                    val r = bars.showSnackbar(n.text, n.action, duration = if (n.action != null) SnackbarDuration.Long else SnackbarDuration.Short)
                    if (r == SnackbarResult.ActionPerformed) n.run?.let(::doing)
                }
            }
        }
    }
}

@Composable
fun Notices(bars: SnackbarHostState, modifier: Modifier = Modifier) = SnackbarHost(bars, modifier.widthIn(max = 520.dp)) {
    Snackbar(it, shape = RoundedCornerShape(14.dp), actionColor = MaterialTheme.colorScheme.inversePrimary)
}

@Composable
private fun Pages(nav: NavHostController, go: Go, modifier: Modifier) {
    NavHost(
        nav, Tab.Home.route, modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.statusBars),
        enterTransition = { fadeIn(tween(180, delayMillis = 40)) }, exitTransition = { fadeOut(tween(90)) },
    ) {
        composable(Tab.Home.route) { HomePage(go) }
        composable(Tab.Videos.route) { VideosPage(go) }
        composable(Tab.Music.route) { MusicPage(go) }
        composable(Tab.Tv.route) { TvPage(go) }
        composable("folder?path={path}") { FolderPage(it.arguments?.getString("path").orEmpty(), go) }
        composable("music-folder?path={path}") { MusicFolderPage(it.arguments?.getString("path").orEmpty(), go) }
        composable("folders/{kind}") { FoldersPage(it.arguments?.getString("kind") != "music", go) }
        composable("album/{id}") { AlbumPage(it.arguments?.getString("id")?.toLongOrNull() ?: 0, go) }
        composable("artist?name={name}") { ArtistPage(it.arguments?.getString("name").orEmpty(), go) }
        composable("playlist?name={name}") { PlaylistPage(it.arguments?.getString("name").orEmpty(), go) }
        composable("channels") { ChannelsPage(go) }
        composable("search") { SearchPage(go) }
        composable("queue") { QueuePage(go) }
        composable("equalizer") { EqualizerPage(go) }
        composable("settings") { SettingsPage(go) }
        composable("home-settings") { HomeSettingsPage(go) }
        composable("legal") { LegalPage(go) }
        composable("car") { CarPage(go) }
    }
}

@Composable
private fun TabBar(tabs: List<Tab>, chosen: Tab, onPick: (Tab) -> Unit) {
    Row(Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.navigationBars).height(64.dp)) {
        tabs.forEach { t -> TabItem(t, t == chosen, Modifier.weight(1f).fillMaxHeight()) { onPick(t) } }
    }
}

@Composable
private fun Rail(tabs: List<Tab>, chosen: Tab, onPick: (Tab) -> Unit) {
    Column(
        Modifier.fillMaxHeight().background(sedge.bar).windowInsetsPadding(WindowInsets.statusBars.union(WindowInsets.navigationBars).union(WindowInsets.displayCutout).only(WindowInsetsSides.Vertical + WindowInsetsSides.Start))
            .width(88.dp).padding(top = 12.dp),
    ) {
        tabs.forEach { t -> TabItem(t, t == chosen, Modifier.fillMaxWidth().height(68.dp)) { onPick(t) } }
    }
}

@Composable
private fun TabItem(t: Tab, chosen: Boolean, modifier: Modifier, onClick: () -> Unit) {
    Column(
        modifier.selectable(chosen, role = Role.Tab, onClick = onClick), horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
    ) {
        Box(Modifier.size(56.dp, 30.dp).clip(CircleShape).background(if (chosen) sedge.tint else androidx.compose.ui.graphics.Color.Transparent), contentAlignment = Alignment.Center) {
            Glyph(if (chosen) t.chosen else t.icon, null, size = 22.dp, tint = if (chosen) sedge.ink else sedge.muted)
        }
        Text(t.label, Modifier.padding(top = 3.dp), style = MaterialTheme.typography.labelSmall, color = if (chosen) sedge.ink else sedge.muted, maxLines = 1)
    }
}
