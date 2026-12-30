package it.astraos.sysboard

import com.aurora.gplayapi.PlayClient
import com.aurora.gplayapi.api.TopChartType
import com.aurora.gplayapi.device.DeviceRegistry
import com.aurora.gplayapi.engine.OkHttpEngine
import com.aurora.gplayapi.session.DefaultPlaySessions
import com.aurora.gplayapi.web.WebPlayClient
import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.util.Locale

/** Asks Google Play itself, a few times, whether what Play.kt relies on is still so. Only when it is wanted: ASTRA_LIVE=1. No file is fetched. */
class PlayLiveTest {
    private val engine = OkHttpEngine(OkHttpClient()); private val web = WebPlayClient(engine, Locale.ITALY); private val play = PlayClient(engine, DefaultPlaySessions(engine, DeviceRegistry.default, Locale.ITALY))
    private fun live() = assumeTrue(System.getenv("ASTRA_LIVE") == "1")
    @Test fun charts() = runBlocking { live(); for (k in listOf("APPLICATION", "GAME", "TOOLS")) { val l = web.charts.cluster(k, TopChartType.TOP_SELLING_FREE).apps; println("live: chart $k ${l.size}, ${l.take(3).map { "${it.packageName}|${it.displayName}|${it.isFree}|${it.iconArtwork.url.take(40)}" }}"); assertTrue(k, l.size > 5) } }
    @Test fun search() = runBlocking { live(); val l = web.search.results("vlc").clusters.flatMap { it.apps }; println("live: search ${l.size}, ${l.take(4).map { it.displayName }}"); assertTrue(l.any { it.packageName == "org.videolan.vlc" }) }
    @Test fun page() = runBlocking { live(); val a = play.apps.details("org.videolan.vlc"); println("live: page ${a.displayName} ${a.versionName} ${a.versionCode} free=${a.isFree} ${a.restriction} ${a.size} offer=${a.offerType} shots=${a.screenshots.size} may=${a.permissions.size} needs=${a.dependencies.dependentPackages} stars=${a.rating.average} ${a.downloadString} site=${a.developerWebsite}"); assertTrue(a.versionCode > 0) }
    @Test fun several() = runBlocking { live(); val l = play.apps.details(listOf("org.videolan.vlc", "org.mozilla.firefox", "com.spotify.music")); println("live: several ${l.map { "${it.packageName} ${it.versionCode}" }}"); assertTrue(l.size == 3) }
    @Test fun files() = runBlocking { live(); for (p in listOf("org.videolan.vlc", "com.spotify.music")) { val a = play.apps.details(p); val l = play.delivery.resolve(p, a.versionCode, a.offerType); println("live: files of $p ${l.map { "${it.type} ${it.name} ${it.size} sha256=${it.sha256.length} sha1=${it.sha1.length} ${it.url.substringBefore('?').take(48)}" }}"); assertTrue(p, l.isNotEmpty() && l.all { it.url.startsWith("https://") && it.size > 0 && it.sha256.length + it.sha1.length > 0 }) } }
}
