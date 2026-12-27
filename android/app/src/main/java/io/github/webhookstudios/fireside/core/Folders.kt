package io.github.webhookstudios.fireside.core

/** For files that lie loose at the top of the phone or a card: they can be hidden without everything else. */
private const val LOOSE = "/*"

private fun String.holds(folder: String) = if (endsWith(LOOSE)) folder == removeSuffix(LOOSE) else folder == this || folder.startsWith("$this/")

/**
 * Which folders show. A hidden folder takes everything beneath it along, except what was added by
 * hand further in: whoever adds a folder wants to see it.
 */
class Rules(val hidden: List<String> = emptyList(), val added: List<String> = emptyList()) {
    fun show(folder: String): Boolean {
        val off = hidden.filter { it.holds(folder) }.maxOfOrNull { it.length } ?: return true
        return (added.filter { it.holds(folder) }.maxOfOrNull { it.length } ?: -1) > off
    }

    /** The hidden folder further up that takes this one along. */
    fun above(folder: String): String? = if (show(folder)) null else hidden.firstOrNull { it != folder && it.holds(folder) }
    fun beneath(folder: String) = hidden.filter { it != folder && folder.holds(it) }
}

/** A folder with videos or songs somewhere in it. */
class Branch(val path: String, val count: Int, val inside: List<Branch>) {
    val name get() = folderName(path)

    /** Where it is, when that isn't plain from where it's listed. */
    val place get() = path.removeSuffix(LOOSE).let { p -> p.removePrefix(volume(p)).trimStart('/').substringBeforeLast('/', "").ifEmpty { if (onPhone(p)) "" else "Card or USB drive" } }
}

private val VOLUME = Regex("^/storage/(emulated/[0-9]+|[^/]+)")
fun volume(path: String) = VOLUME.find(path)?.value.orEmpty()
fun folderName(path: String) = when {
    path.endsWith(LOOSE) -> "Not in a folder"
    path.isNotEmpty() && path == volume(path) -> if (onPhone(path)) "This phone" else "Card or USB drive"
    else -> path.substringAfterLast('/')
}
fun onPhone(path: String) = path.startsWith("/storage/emulated/")

private class Node(val path: String) {
    var own = 0
    val kids = sortedMapOf<String, Node>(String.CASE_INSENSITIVE_ORDER.thenBy { it })
    val all: Int get() = own + kids.values.sumOf { it.all }

    fun branch(): Branch {
        // A folder that only holds one other folder says nothing by itself.
        var at = this
        while (at.own == 0 && at.kids.size == 1) at = at.kids.values.first()
        return Branch(at.path, at.all, at.kids.values.map { it.branch() })
    }
}

/** The rows of a tree of folders with some of them opened, and how deep each one is. */
fun List<Branch>.rows(open: Collection<String>, deep: Int = 0): List<Pair<Branch, Int>> =
    flatMap { b -> listOf(b to deep) + if (b.path in open) b.inside.rows(open, deep + 1) else emptyList() }

/** Those right in a folder, and not in one further in. */
fun List<Track>.within(path: String) = path.removeSuffix(LOOSE).let { p -> filter { it.folder == p } }

/** Everything in a folder, however far in. */
fun List<Track>.under(path: String) = if (path.endsWith(LOOSE)) within(path) else filter { it.folder == path || it.folder.startsWith("$path/") }

/** The folders these are in, as a tree a person can open up. */
fun branches(tracks: List<Track>): List<Branch> {
    val tops = sortedMapOf<String, Node>(compareBy<String> { !onPhone(it) }.thenBy { it })
    for ((folder, n) in tracks.groupingBy { it.folder }.eachCount()) {
        val top = volume(folder)
        var at = tops.getOrPut(top) { Node(top) }
        for (part in folder.removePrefix(top).split('/')) if (part.isNotEmpty()) at = at.kids.getOrPut(part) { Node("${at.path}/$part") }
        at.own += n
    }
    return tops.values.flatMap { t -> t.kids.values.map { it.branch() } + if (t.own > 0) listOf(Branch(t.path + LOOSE, t.own, emptyList())) else emptyList() }
}
