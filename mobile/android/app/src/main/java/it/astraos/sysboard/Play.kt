package it.astraos.sysboard

import android.net.Uri
import android.text.Html
import android.util.Log
import com.aurora.gplayapi.PlayClient
import com.aurora.gplayapi.PlayException
import com.aurora.gplayapi.android.NativeDeviceProperties
import com.aurora.gplayapi.api.TopChartType
import com.aurora.gplayapi.device.DeviceRegistry
import com.aurora.gplayapi.engine.OkHttpEngine
import com.aurora.gplayapi.model.App
import com.aurora.gplayapi.model.AppFile
import com.aurora.gplayapi.model.Restriction
import com.aurora.gplayapi.model.Review
import com.aurora.gplayapi.session.DefaultPlaySessions
import com.aurora.gplayapi.web.WebPlayClient
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.util.Locale
import java.util.concurrent.TimeUnit

/** The apps of Google Play in the Market, without Google on the phone and without an account, or with that of the person (Google.kt): with gplayapi of the Aurora project
 *  (GPL-3.0-or-later, https://gitlab.com/AuroraOSS/gplayapi). What is asked goes from the phone to Google itself, nobody is in between.
 *  Without an account only what costs nothing can be fetched; with it, also what the person has bought. Answers have the shape that our server gives its own lists (mobile/sysboard/src/shop.rs). */
class Play(private val sh: Shell) {
    /** One file of an app: the app itself or a part of it, or a large one that lies beside it. */
    class Part(val name: String, val url: String, val size: Long, val sum: String, val beside: Boolean)
    /** What belongs together in one installation. */
    class Lot(val id: String, val code: Long, val parts: List<Part>)
    /** Why something cannot be had, in words that the page knows. */
    class No(why: String) : Exception(why)

    @Volatile private var tongue = "en"
    private fun locale(): Locale { val here = sh.resources.configuration.locales[0]; return Locale.Builder().setLanguage(Locale.forLanguageTag(tongue).language.ifEmpty { "en" }).setRegion(here.country.takeIf { it.length == 2 } ?: "US").build() }
    private val engine by lazy { OkHttpEngine(OkHttpClient.Builder().connectTimeout(15, TimeUnit.SECONDS).readTimeout(30, TimeUnit.SECONDS).callTimeout(60, TimeUnit.SECONDS).build()) }
    private val web by lazy { WebPlayClient(engine, { locale() }) }
    /** The phone as it is; it is looked at once, that takes a moment. */
    private val phone by lazy { runCatching { DeviceRegistry.parse("phone", NativeDeviceProperties.read(sh)) }.onFailure { Log.w(Shell.TAG, "market, this phone: $it") }.getOrDefault(DeviceRegistry.default) }
    private val client by lazy { PlayClient(engine, DefaultPlaySessions(engine, { phone }, { locale() }, authenticated = sh.google)) }
    /** With the account, if there is one; when Google does not know it any more, it is signed in once more first. */
    private suspend fun <T> asked(f: suspend () -> T): T { sh.google.ready(engine, phone, locale()); return try { f() } catch (e: PlayException.Unauthorized) { if (sh.google.mail.isEmpty()) throw e; sh.google.ready(engine, phone, locale(), true); f() } }

    /** "/play/home", "/play/cat/ID", "/play/find?q=", "/play/app/ID", "/play/said/ID", "/play/updates?have=a:1,b:2". */
    fun answer(path: String): Any {
        val u = Uri.parse(path); val l = u.pathSegments; u.getQueryParameter("lang")?.let { tongue = it }; val with = l.getOrElse(2) { "" }
        return try { runBlocking { asked { when (l.getOrNull(1)) {
            "home" -> coroutineScope { val a = async { chart("APPLICATION") }; val g = async { chart("GAME") }; JSONObject().put("apps", list(a.await())).put("games", list(g.await())) }
            "cat" -> JSONObject().put("apps", list(mixed(KINDS[with] ?: emptyList())))
            "find" -> JSONObject().put("apps", list(web.search.results(u.getQueryParameter("q").orEmpty()).clusters.flatMap { it.apps }))
            "app" -> page(client.apps.details(named(with)))
            "said" -> said(named(with))
            "updates" -> newer(u.getQueryParameter("have").orEmpty())
            else -> throw IOException("no such page")
        } } } } catch (e: PlayException.NotFound) { throw IOException("not there", e) } catch (e: PlayException) { throw IOException("Google Play: ${e.javaClass.simpleName} ${e.message?.take(120)}", e) }
    }
    private fun named(id: String): String { if (!Regex("[A-Za-z0-9_]+(\\.[A-Za-z0-9_]+)+").matches(id)) throw IOException("not a name"); return id }
    private suspend fun chart(kind: String): List<App> = web.charts.cluster(kind, TopChartType.TOP_SELLING_FREE).apps.ifEmpty { web.streams.categoryStream(kind).clusters.flatMap { it.apps } }
    /** Several charts as one list: the first of each, then the second of each. One that does not come is left out, as long as another does. */
    private suspend fun mixed(kinds: List<String>): List<App> = coroutineScope {
        val all = kinds.map { k -> async { runCatching { chart(k) } } }.awaitAll(); if (all.isNotEmpty() && all.all { it.isFailure }) all[0].getOrThrow(); val l = all.mapNotNull { it.getOrNull() }
        (0 until (l.maxOfOrNull { it.size } ?: 0)).flatMap { n -> l.mapNotNull { it.getOrNull(n) } }
    }
    private suspend fun newer(have: String): JSONArray {
        val old = have.split(',').mapNotNull { x -> x.split(':').takeIf { it.size == 2 }?.let { it[0] to (it[1].toLongOrNull() ?: return@let null) } }.toMap(); val o = JSONArray()
        for (l in old.keys.chunked(40)) for (a in client.apps.details(l)) if (a.versionCode > (old[a.packageName] ?: Long.MAX_VALUE) && no(a).isEmpty()) o.put(page(a)); return o
    }

    /** What people have written of it. */
    private suspend fun said(id: String): JSONArray { val o = JSONArray(); for (r in client.reviews.reviews(id, Review.Filter.ALL, 20).reviews) { val w = listOf(r.title.trim(), r.comment.trim()).filter { it.isNotEmpty() }.joinToString("\n"); if (w.isEmpty() || r.rating !in 1..5) continue; o.put(JSONObject().put("name", r.userName).put("stars", r.rating).put("text", w.take(1500)).put("time", r.timeStamp / 1000).put("answer", r.replyText.trim().take(1500))) }; return o }
    private fun plain(s: String) = if (s.isEmpty()) "" else Html.fromHtml(s, Html.FROM_HTML_MODE_COMPACT).toString().trim()
    private fun list(l: List<App>): JSONArray { val o = JSONArray(); l.asSequence().filter { it.packageName.isNotEmpty() && it.displayName.isNotEmpty() }.distinctBy { it.packageName }.take(60).forEach { o.put(short(it)) }; return o }
    private fun short(a: App) = JSONObject().put("id", a.packageName).put("name", a.displayName).put("by", a.developerName).put("about", plain(a.shortDescription)).put("icon", a.iconArtwork.url).put("version", a.versionName).put("price", if (a.isFree) "" else a.price.ifEmpty { "–" })
    /** Why it cannot be fetched; nothing when it can. */
    private fun no(a: App) = when { !a.isFree && sh.google.mail.isEmpty() -> "paid"; a.restriction == Restriction.UNAVAILABLE_COUNTRY || a.restriction == Restriction.UNAVAILABLE_COUNTRY_OR_CARRIER -> "country"
        a.restriction == Restriction.UNAVAILABLE_DEVICE_HARDWARE || a.restriction == Restriction.UNAVAILABLE_DEVICE_CARRIER || a.restriction == Restriction.UNAVAILABLE_INSUFFICIENT_RAM || a.restriction == Restriction.UNAVAILABLE_DEVICE_SDK_LEVEL -> "phone"
        a.restriction != Restriction.AVAILABLE || a.versionCode <= 0 -> "gone"; else -> "" }
    private fun page(a: App): JSONObject {
        val no = no(a); val but = JSONArray(); if (a.dependencies.dependentPackages.any { it == "com.google.android.gms" }) but.put("GMS"); if (a.containsAds) but.put("Ads"); if (a.inAppPurchases.isNotEmpty()) but.put("Buys")
        return short(a).put("code", a.versionCode).put("size", a.size).put("file", if (no.isEmpty()) "play" else "").put("sum", "play").put("no", no).put("long", a.description).put("notes", a.changes).put("stars", a.rating.average.toDouble()).put("rated", if (a.rating.average > 0f) 1 else 0).put("many_rated", a.rating.abbreviatedLabel).put("each", a.rating.run { JSONArray(listOf(oneStar, twoStar, threeStar, fourStar, fiveStar)) }).put("many", a.downloadString)
            .put("shots", JSONArray(a.screenshots.map { it.url }.filter { it.isNotEmpty() }.take(10))).put("may", JSONArray(a.permissions)).put("but", but).put("site", a.developerWebsite)
    }

    /** Where the files of it are, right now: these addresses hold for a while only. Libraries that it needs come first, the app is last. */
    fun files(id: String): List<Lot> = runBlocking { var bought = true
        try { asked {
            val a = client.apps.details(named(id)); no(a).let { if (it.isNotEmpty()) throw No(it) }; bought = a.isFree; val o = ArrayList<Lot>()
            for (l in a.dependencies.dependentLibraries) if (l.versionCode > 0 && l.packageName.isNotEmpty()) o += of(l.packageName, l.versionCode, l.offerType.takeIf { it > 0 } ?: 1)
            o += of(id, a.versionCode, a.offerType); o }
        } catch (e: PlayException.AppNotPurchased) { throw No(if (bought) "country" else "buy") } catch (e: PlayException.AppNotSupported) { throw No("phone") } catch (e: PlayException.AppRemoved) { throw No("gone") } catch (e: PlayException.NotFound) { throw No("gone") } catch (e: PlayException.NoFilesAvailable) { throw No("gone") } catch (e: PlayException) { throw IOException("Google Play: ${e.javaClass.simpleName} ${e.message?.take(120)}", e) }
    }
    private suspend fun of(id: String, code: Long, offer: Int) = Lot(id, code, client.delivery.resolve(id, code, offer).map { f -> val beside = f.type == AppFile.Type.OBB || f.type == AppFile.Type.PATCH; Part(f.name, f.url, f.size, f.sha256.ifEmpty { f.sha1 }, beside) })

    companion object {
        /** Our kinds (shop.rs, CATS) and what they are called there. */
        private val KINDS = mapOf("games" to listOf("GAME"), "create" to listOf("PHOTOGRAPHY", "ART_AND_DESIGN", "VIDEO_PLAYERS"), "work" to listOf("PRODUCTIVITY", "BUSINESS", "FINANCE"), "media" to listOf("MUSIC_AND_AUDIO", "ENTERTAINMENT"),
            "internet" to listOf("COMMUNICATION", "SOCIAL", "NEWS_AND_MAGAZINES"), "learn" to listOf("EDUCATION", "BOOKS_AND_REFERENCE"), "tools" to listOf("TOOLS"), "system" to listOf("PERSONALIZATION"))
    }
}
