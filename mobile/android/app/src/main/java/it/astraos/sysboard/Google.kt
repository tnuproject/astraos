package it.astraos.sysboard

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.ResultReceiver
import android.os.SystemClock
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import android.view.Gravity
import android.view.WindowInsets
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.aurora.gplayapi.PlayException
import com.aurora.gplayapi.device.DeviceProfile
import com.aurora.gplayapi.engine.OkHttpEngine
import com.aurora.gplayapi.session.AuthSessionSource
import com.aurora.gplayapi.session.AuthenticatedSession
import com.aurora.gplayapi.session.SessionFactory
import com.aurora.gplayapi.session.TokenType
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import okhttp3.FormBody
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.security.KeyStore
import java.util.Locale
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The Google account of the person, for the apps that they have at Google Play, the bought ones too. They sign in on Google's own page;
 * the password is never ours. What Google gives for it is kept on this phone only, closed with a key that the phone does not give away.
 * astraID hears the address of the account and nothing else, so that the other devices of the person know which one it is.
 * (How it is asked for is what the Aurora Store does, GPL-3.0-or-later, https://gitlab.com/AuroraOSS/AuroraStore.)
 */
class Google(private val sh: Shell) : AuthSessionSource {
    private class Who(val mail: String, val token: String)
    private val file get() = File(sh.filesDir, "google"); private val one = Mutex()
    @Volatile private var known: Who? = null; @Volatile private var read = false
    @Volatile private var session: AuthenticatedSession? = null; @Volatile private var made = 0L
    /** Why it does not go on, for the page of the settings. */
    @Volatile var wrong = ""; @Volatile var busy = false

    private fun key(): SecretKey { val s = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }; (s.getKey("google", null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(KeyGenParameterSpec.Builder("google", KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()) }.generateKey() }
    private fun who(): Who? { if (!read) synchronized(this) { if (!read) runCatching { if (!file.exists()) null else { val b = file.readBytes(); val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, b, 0, 12)) }; JSONObject(String(c.doFinal(b, 12, b.size - 12), Charsets.UTF_8)).let { Who(it.getString("mail"), it.getString("token")) } } }.onSuccess { known = it; read = true }.onFailure { Log.w(Shell.TAG, "google: ${it.javaClass.simpleName}") } }; return known }
    private fun keep(w: Who) { val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }; val b = c.iv + c.doFinal(JSONObject().put("mail", w.mail).put("token", w.token).toString().toByteArray()); val t = File(file.path + ".new"); t.writeBytes(b); t.renameTo(file); synchronized(this) { known = w; read = true }; session = null }

    /** The address of the account, if there is one. */
    val mail: String get() = who()?.mail.orEmpty()
    /** The account that the person has on another device, as their astraID says. (It is asked for when the page is opened.) */
    @Volatile var there = ""
    private val dir get() = File(sh.createDeviceProtectedStorageContext().filesDir, "me").path
    private fun tell(how: String, with: String) = Thread { runCatching { Rom.asks(dir, how, "/api/google", with) }.onFailure { Log.w(Shell.TAG, "google, astraID: $it") } }.start()
    fun look() { runCatching { there = JSONObject(Rom.asks(dir, "GET", "/api/google", "")).optString("mail") } }

    /** Shows Google's page. What comes back is good for once, and changed for what lasts. */
    fun sign(done: () -> Unit) { wrong = ""
        val ear = object : ResultReceiver(Handler(Looper.getMainLooper())) { override fun onReceiveResult(n: Int, b: Bundle?) { val m = b?.getString("mail").orEmpty(); val t = b?.getString("token").orEmpty(); if (n != 1 || m.isEmpty() || t.isEmpty()) return done(); busy = true; done()
            Thread { runCatching { val w = Who(m, last(m, t)); keep(w); tell("PUT", JSONObject().put("mail", m).toString()) }.onFailure { wrong = if (it is IOException) "Google does not answer. Try again later." else "Google did not accept this. Try again."; Log.w(Shell.TAG, "google, sign in: ${it.javaClass.simpleName}") }; busy = false; done() }.start() } }
        // (a receiver of our own class means nothing in another process: it goes there as the plain one)
        val p = android.os.Parcel.obtain(); ear.writeToParcel(p, 0); p.setDataPosition(0); val plain = ResultReceiver.CREATOR.createFromParcel(p); p.recycle()
        sh.startActivity(Intent(sh, GoogleIn::class.java).putExtra("ear", plain).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    fun leave() { file.delete(); synchronized(this) { known = null; read = true }; session = null; runCatching { KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.deleteEntry("google") }; there = ""; tell("DELETE", "") }

    private val web by lazy { OkHttpClient() }
    private fun last(mail: String, once: String): String {
        val l = Locale.getDefault(); val f = FormBody.Builder(); for ((k, v) in listOf("lang" to l.toLanguageTag(), "device_country" to l.country.lowercase(Locale.ROOT), "Email" to mail, "service" to "ac2dm", "get_accountid" to "1", "ACCESS_TOKEN" to "1", "add_account" to "1", "Token" to once, "sdk_version" to "28", "google_play_services_version" to "19629032", "callerPkg" to "com.google.android.gms", "callerSig" to "38918a453d07199354f8b19af05ec6562ced5788", "droidguard_results" to "null")) f.add(k, v)
        web.newCall(Request.Builder().url("https://android.clients.google.com/auth").header("app", "com.google.android.gms").header("User-Agent", "").post(f.build()).build()).execute().use { r -> val b = r.body.string(); return b.lineSequence().firstOrNull { it.startsWith("Token=") }?.substringAfter('=')?.takeIf { it.isNotEmpty() } ?: throw IllegalStateException("${r.code}") }
    }

    /** Asked for at every question to Google Play: only a look at what is there (`ready` has made it). */
    override suspend fun current(): AuthenticatedSession? = session
    /** Opens the shop with the account, when there is one; for some hours, and again when Google wants that. */
    suspend fun ready(e: OkHttpEngine, phone: DeviceProfile, l: Locale, again: Boolean = false) { val w = who() ?: run { session = null; return }
        one.withLock { val s = session; if (s == null || again || SystemClock.elapsedRealtime() - made > 6 * 3_600_000L || s.device.fingerprint != phone.fingerprint) {
            try { session = SessionFactory(e).authenticate(w.mail, w.token, TokenType.AAS, phone, l); made = SystemClock.elapsedRealtime(); wrong = "" }
            catch (x: PlayException.Unauthorized) { session = null; wrong = "Google wants you to sign in again."; Log.w(Shell.TAG, "google: not let in") }
        } else if (s.locale != l) session = s.copy(locale = l) }
    }
}

/** Google's own page for signing in, in a process of its own; nothing of it stays there afterwards. */
class GoogleIn : Activity() {
    companion object { private const val FIRST = "https://accounts.google.com/EmbeddedSetup"; private var named = false
        private val HOST = Regex("^(?:[a-z0-9-]+\\.)*(?:google\\.(?:com|[a-z]{2}|co\\.[a-z]{2}|com\\.[a-z]{2})|youtube\\.com)$")
        fun theirs(u: Uri) = u.scheme == "https" && HOST.matches(u.host.orEmpty().lowercase(Locale.ROOT)) }
    private lateinit var web: WebView; private var given = false; private var where: TextView? = null
    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(b: Bundle?) { super.onCreate(b); val ear = intent.getParcelableExtra("ear", ResultReceiver::class.java) ?: return finish()
        if (!named) { named = true; runCatching { WebView.setDataDirectorySuffix("google") } }
        val k = resources.displayMetrics.widthPixels / 384f; fun d(x: Int) = (x * k).toInt()
        val bold = Typeface.create(Typeface.create("poppins", Typeface.NORMAL), 600, false); window.setDecorFitsSystemWindows(false); window.decorView.setBackgroundColor(Color.rgb(16, 15, 19))
        val title = TextView(this).apply { text = Rom.word("Google account"); typeface = bold; textSize = 17f; setTextColor(Color.WHITE); gravity = Gravity.CENTER }
        // (whose page it is has to be seen: a page that asks for a password)
        val host = TextView(this).apply { text = "accounts.google.com"; textSize = 12f; setTextColor(0xa6ffffff.toInt()); gravity = Gravity.CENTER }; where = host
        val names = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; addView(title); addView(host) }
        val shut = TextView(this).apply { text = "\u2715"; textSize = 15f; setTextColor(Color.WHITE); gravity = Gravity.CENTER; background = GradientDrawable().apply { cornerRadius = d(17).toFloat(); setColor(0x26ffffff) }; contentDescription = Rom.word("Close"); setOnClickListener { finish() } }
        val head = FrameLayout(this).apply { addView(names, FrameLayout.LayoutParams(-1, -1).apply { leftMargin = d(60); rightMargin = d(60) }); addView(shut, FrameLayout.LayoutParams(d(34), d(34), Gravity.END or Gravity.CENTER_VERTICAL).apply { rightMargin = d(16) }) }
        val jar = CookieManager.getInstance(); jar.removeAllCookies(null)
        web = WebView(this).apply { jar.setAcceptThirdPartyCookies(this, true); settings.javaScriptEnabled = true; settings.domStorageEnabled = true; settings.allowFileAccess = false; settings.allowContentAccess = false
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean { if (!r.isForMainFrame || theirs(r.url)) return false; if (r.url.scheme == "https") runCatching { startActivity(Intent(Intent.ACTION_VIEW, r.url).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }; return true }
                override fun doUpdateVisitedHistory(v: WebView, u: String?, again: Boolean) { where?.text = u?.let(Uri::parse)?.host.orEmpty() }
                override fun onPageFinished(v: WebView, u: String) { if (given || !theirs(Uri.parse(u))) return; val t = jar.getCookie(u)?.split(';')?.map { it.trim() }?.firstOrNull { it.startsWith("oauth_token=") }?.substringAfter('=')?.takeIf { it.isNotEmpty() } ?: return; given = true
                    v.evaluateJavascript("(function(){var e=document.querySelector('[data-profile-identifier][data-email]');return e?e.getAttribute('data-email'):''})()") { m -> ear.send(1, Bundle().apply { putString("mail", m.trim('"')); putString("token", t) }); finish() } } } }
        val all = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; addView(head, LinearLayout.LayoutParams(-1, d(56))); addView(web, LinearLayout.LayoutParams(-1, 0, 1f)); setOnApplyWindowInsetsListener { v, i -> val s = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime() or WindowInsets.Type.displayCutout()); v.setPadding(0, maxOf(s.top, d(40)), 0, maxOf(s.bottom, d(22))); WindowInsets.CONSUMED } }
        setContentView(all); web.loadUrl(FIRST); onBackInvokedDispatcher.registerOnBackInvokedCallback(0) { if (web.canGoBack()) web.goBack() else finish() }
    }
    override fun onDestroy() { if (::web.isInitialized) { web.stopLoading(); web.clearCache(true); web.clearHistory(); web.destroy(); CookieManager.getInstance().apply { removeAllCookies(null); flush() }; WebStorage.getInstance().deleteAllData() }; super.onDestroy() }
}
