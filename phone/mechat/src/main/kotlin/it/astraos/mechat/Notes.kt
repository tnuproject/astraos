package it.astraos.mechat

import android.app.*
import android.app.job.*
import android.content.*
import android.graphics.*
import android.net.ConnectivityManager
import android.net.Network
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.*
import androidx.core.app.Person
import androidx.core.app.RemoteInput
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import org.json.JSONObject

/** What is told when one is not looking: who wrote, and an answer right there. */
object Notes {
    private const val ONE = 10; private val said = HashMap<String, ArrayList<NotificationCompat.MessagingStyle.Message>>(); private val m get() = NotificationManagerCompat.from(Hub.app)
    fun channels() { val n = Hub.app.getSystemService(NotificationManager::class.java); n.createNotificationChannel(NotificationChannel("words", t("Messages"), NotificationManager.IMPORTANCE_HIGH)); n.createNotificationChannel(NotificationChannel("asks", t("Message requests"), NotificationManager.IMPORTANCE_DEFAULT)); n.deleteNotificationChannel("line") }
    private fun gist(e: JSONObject): String { val x = e.getJSONObject("msg"); val or = { s: String, k: String -> s.ifEmpty { kindName(k) } }
        if (e.s("came") == "react") return t("Reacted {} to your message", x.s("emoji")); if (e.s("came") == "move") return t("It’s your turn"); val k = x.s("t")
        return when (k) { "text" -> if (x.s("effect") == "ink") t("Sent with invisible ink") else x.s("text"); "pic" -> x.s("text").ifEmpty { val n = x.optInt("files", 1); if (n > 1) t("{} photos", n) else if (x.optBoolean("video")) t("Video") else t("Photo") }; "game" -> t("Wants to play with you"); "named" -> t("Named the group “{}”", x.s("title")); "poll", "card" -> or("", if (k == "card") x.s("kind") else k) + if (x.s("title").isEmpty()) "" else ": " + x.s("title"); else -> or(x.s("text"), k) } }
    private fun round(p: String, name: String, id: String): Bitmap { val z = 168; val o = Bitmap.createBitmap(z, z, Bitmap.Config.ARGB_8888); val c = Canvas(o); val b = p.takeIf { it.isNotEmpty() }?.let { decode(it, 256) }; val q = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        if (b != null) { val k = z / minOf(b.width, b.height).toFloat(); q.shader = BitmapShader(b, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply { setLocalMatrix(Matrix().apply { setScale(k, k); postTranslate((z - b.width * k) / 2, (z - b.height * k) / 2) }) }; c.drawCircle(z / 2f, z / 2f, z / 2f, q) } else { q.color = android.graphics.Color.argb(255, (tint(id).red * 255).toInt(), (tint(id).green * 255).toInt(), (tint(id).blue * 255).toInt()); c.drawCircle(z / 2f, z / 2f, z / 2f, q); q.color = android.graphics.Color.WHITE; q.textSize = z * .4f; q.textAlign = Paint.Align.CENTER; q.typeface = Typeface.DEFAULT_BOLD; c.drawText(initials(name), z / 2f, z / 2f - (q.ascent() + q.descent()) / 2, q) }; return o }
    fun into(c: String) = Intent(Hub.app, Main::class.java).setAction("it.astraos.mechat.GO").putExtra("chat", c).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
    private fun act(c: String, what: String, change: Boolean = false) = PendingIntent.getBroadcast(Hub.app, (c + what).hashCode(), Intent(Hub.app, Pressed::class.java).setAction(what).putExtra("chat", c), (if (change) PendingIntent.FLAG_MUTABLE else PendingIntent.FLAG_IMMUTABLE) or PendingIntent.FLAG_UPDATE_CURRENT)
    @android.annotation.SuppressLint("MissingPermission") fun show(e: JSONObject) { val c = e.s("chat"); val asked = e.optBoolean("asked"); val group = e.optBoolean("group"); val name = Hub.people.values.firstOrNull { it.name == e.s("name") && it.mail.isNotEmpty() }?.let { Book.name(it.mail) }?.ifEmpty { null } ?: e.s("name")
        runCatching { Hub.app.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "mechat:came").acquire(12_000) }
        val face = IconCompat.createWithBitmap(round(e.s("face"), name, c)); val who = Person.Builder().setName(name.ifEmpty { t("Somebody") }).setIcon(face).setKey(c + name).build(); val text = if (asked) t("{} wants to write to you", name) else gist(e)
        val l = synchronized(said) { said.getOrPut(c) { ArrayList() }.apply { add(NotificationCompat.MessagingStyle.Message(text, System.currentTimeMillis(), who)); while (size > 7) removeAt(0) }.toList() }; val style = NotificationCompat.MessagingStyle(Person.Builder().setName(t("You")).build()).setGroupConversation(group); if (group) style.conversationTitle = e.s("title").ifEmpty { t("Group") }; l.forEach { style.addMessage(it) }
        val b = NotificationCompat.Builder(Hub.app, if (asked) "asks" else "words").setSmallIcon(R.drawable.mark).setColor(0xff17b83f.toInt()).setStyle(style).setCategory(NotificationCompat.CATEGORY_MESSAGE).setAutoCancel(true).setContentIntent(PendingIntent.getActivity(Hub.app, c.hashCode(), into(c), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)).setShortcutId(c).setGroup("chats").setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setPublicVersion(NotificationCompat.Builder(Hub.app, "words").setSmallIcon(R.drawable.mark).setColor(0xff17b83f.toInt()).setContentTitle("MeChat").setContentText(t("New message")).build())
        if (asked) b.setContentTitle(t("Message request")).setContentText(text) else b.addAction(NotificationCompat.Action.Builder(0, t("Reply"), act(c, "reply", true)).addRemoteInput(RemoteInput.Builder("text").setLabel(t("Message")).build()).setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_REPLY).setShowsUserInterface(false).setAllowGeneratedReplies(true).build()).addAction(NotificationCompat.Action.Builder(0, t("Mark as Read"), act(c, "read")).setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ).setShowsUserInterface(false).build())
        e.s("code").let { if (it.isNotEmpty()) b.addAction(NotificationCompat.Action.Builder(0, t("Copy {}", it), act(c, "copy $it")).setShowsUserInterface(false).build()) }
        runCatching { shortcut(c, if (group) e.s("title").ifEmpty { t("Group") } else name, face, who); m.notify(c, ONE, b.build()) }.onFailure { Hub.warn("note", it) } }
    /** It was read, here or on another device. */
    fun gone(c: String) { synchronized(said) { said.remove(c) }; m.cancel(c, ONE) }
    fun clear() { synchronized(said) { said.clear() }; m.cancelAll(); runCatching { ShortcutManagerCompat.removeAllDynamicShortcuts(Hub.app) } }
    @android.annotation.SuppressLint("MissingPermission") fun word(title: String, text: String) { runCatching { m.notify(3, NotificationCompat.Builder(Hub.app, "words").setSmallIcon(R.drawable.mark).setColor(0xff17b83f.toInt()).setContentTitle(title).setContentText(text).setAutoCancel(true).setContentIntent(PendingIntent.getActivity(Hub.app, 3, Intent(Hub.app, Main::class.java), PendingIntent.FLAG_IMMUTABLE)).build()) } }
    private fun shortcut(c: String, name: String, face: IconCompat, who: Person?) { ShortcutManagerCompat.pushDynamicShortcut(Hub.app, ShortcutInfoCompat.Builder(Hub.app, c).setShortLabel(name.ifEmpty { "MeChat" }).setLongLived(true).setIcon(face).setIntent(into(c)).setCategories(setOf("it.astraos.mechat.PERSON")).apply { if (who != null) setPerson(who) }.build()) }
    private var had = ""
    /** Those one writes with most lately stand where one shares something. */
    fun people(l: List<Room>) { val k = l.filter { it.state == "in" }.take(4); val s = k.joinToString { it.id + title(it) }; if (s == had) return; had = s; Hub.work.execute { runCatching { for (r in k.reversed()) { val f = if (r.group) r.pic else Hub.people[r.other]?.face.orEmpty(); shortcut(r.id, title(r), IconCompat.createWithBitmap(round(f, title(r), if (r.group) r.id else r.other)), null) } }.onFailure { Hub.warn("shortcuts", it) } } }
}
/** Something was pressed in a notification. */
class Pressed : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Hub.start(c); val chat = i.getStringExtra("chat") ?: return; val text = RemoteInput.getResultsFromIntent(i)?.getCharSequence("text")?.toString()?.trim().orEmpty(); val p = goAsync()
    if (i.action?.startsWith("copy ") == true) { c.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("MeChat", i.action!!.drop(5))); Hub.work.execute { runCatching { Hub.ask("chat.seen", obj("chat" to chat, "only" to true)) }; p.finish() }; return }
    Hub.work.execute { Hub.settle(); try { if (i.action == "reply" && text.isNotEmpty()) Hub.ask("chat.send", obj("chat" to chat, "body" to obj("t" to "text", "text" to text))); Notes.gone(chat); Hub.ask("chat.seen", obj("chat" to chat, "only" to true)); Thread.sleep(1500) } catch (e: Exception) { Hub.oops(e) } finally { p.finish() } } } }

/** Keeps the line open, so that messages come at once and pass nobody else's hands: there is no push service of another company in between.
 *  It is no service "in the foreground": that one needs a notice that never goes away. Android lets this one go on when the person has allowed
 *  MeChat to work while the phone rests; otherwise it is stopped after a while, and `Again` brings what has come. */
class Stay : Service() {
    private val net = object : ConnectivityManager.NetworkCallback() { private var was: Network? = null; override fun onAvailable(n: Network) { if (was != null && was != n) Hub.wake() else Hub.work.execute { runCatching { Hub.ask("wake") } }; was = n } }
    override fun onBind(i: Intent?): IBinder? = null
    override fun onCreate() { super.onCreate(); runCatching { getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(net) } }
    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int { Hub.start(this); if (!Hub.signed) { stopSelf(); return START_NOT_STICKY }; return START_STICKY }
    override fun onDestroy() { runCatching { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(net) }; super.onDestroy() }
    companion object { fun go() { Again.plan(); runCatching { Hub.app.startService(Intent(Hub.app, Stay::class.java)) }.onFailure { Hub.warn("serve", it) } } }
}
/** Every quarter of an hour (Android does not do it more often): is the line still there? What has come meanwhile is fetched. */
class Again : JobService() {
    override fun onStartJob(p: JobParameters): Boolean { Hub.start(this); if (!Hub.signed) return false; Stay.go(); Hub.work.execute { Hub.settle(); Hub.wake(); Thread.sleep(20_000); jobFinished(p, false) }; return true }
    override fun onStopJob(p: JobParameters) = false
    companion object { private const val N = 7
        fun plan() { val j = Hub.app.getSystemService(JobScheduler::class.java); if (j.getPendingJob(N) == null) runCatching { j.schedule(JobInfo.Builder(N, ComponentName(Hub.app, Again::class.java)).setPeriodic(15 * 60_000L).setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setPersisted(true).build()) }.onFailure { Hub.warn("again", it) } }
        fun stop() { Hub.app.getSystemService(JobScheduler::class.java).cancel(N) } }
}
class Boot : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Hub.start(c); if (Hub.signed) Stay.go() } }
