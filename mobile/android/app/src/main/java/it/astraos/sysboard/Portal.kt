package it.astraos.sysboard

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.ApplicationInfo
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.CaptivePortal
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.util.Log
import android.view.Gravity
import android.view.WindowInsets
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import java.net.HttpURLConnection
import java.net.URL

/** A network that wants a page to be filled in first (a hotel, a train): that page, over that network only, in a process of its
 *  own. As soon as the internet answers it closes by itself. */
class Portal : Activity() {
    companion object { private const val TRY = "http://connectivitycheck.gstatic.com/generate_204"; private var named = false }
    private var net: Network? = null; private var door: CaptivePortal? = null; private lateinit var web: WebView; private var asks = false; private var open = false
    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(b: Bundle?) { super.onCreate(b); val m = getSystemService(ConnectivityManager::class.java)
        net = intent.getParcelableExtra(ConnectivityManager.EXTRA_NETWORK, Network::class.java); door = intent.getParcelableExtra(ConnectivityManager.EXTRA_CAPTIVE_PORTAL, CaptivePortal::class.java); val n = net; if (n == null || door == null || !m.bindProcessToNetwork(n)) { finish(); return }
        if (!named) { named = true; plain(); WebView.setDataDirectorySuffix("portal") }
        val k = resources.displayMetrics.widthPixels / 384f; fun d(x: Int) = (x * k).toInt()
        val bold = Typeface.create(Typeface.create("poppins", Typeface.NORMAL), 600, false); window.setDecorFitsSystemWindows(false); window.decorView.setBackgroundColor(Color.rgb(16, 15, 19))
        val title = TextView(this).apply { text = Rom.word("Sign in to the network"); typeface = bold; textSize = 17f; setTextColor(Color.WHITE); gravity = Gravity.CENTER }
        val shut = TextView(this).apply { text = "\u2715"; textSize = 15f; setTextColor(Color.WHITE); gravity = Gravity.CENTER; background = GradientDrawable().apply { cornerRadius = d(17).toFloat(); setColor(0x26ffffff) }; contentDescription = Rom.word("Close"); setOnClickListener { finish() } }
        val head = FrameLayout(this).apply { addView(title, FrameLayout.LayoutParams(-1, -1).apply { leftMargin = d(60); rightMargin = d(60) }); addView(shut, FrameLayout.LayoutParams(d(34), d(34), Gravity.END or Gravity.CENTER_VERTICAL).apply { rightMargin = d(16) }) }
        web = WebView(this).apply { settings.javaScriptEnabled = true; settings.domStorageEnabled = true; settings.useWideViewPort = true; settings.loadWithOverviewMode = true; settings.builtInZoomControls = true; settings.displayZoomControls = false; settings.allowFileAccess = false; settings.allowContentAccess = false
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest) = r.url.scheme.let { it != "http" && it != "https" }
                override fun onPageStarted(v: WebView, u: String?, i: Bitmap?) { look() }
                override fun onPageFinished(v: WebView, u: String?) { look() } } }
        val all = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; addView(head, LinearLayout.LayoutParams(-1, d(52))); addView(web, LinearLayout.LayoutParams(-1, 0, 1f)); setOnApplyWindowInsetsListener { v, i -> val s = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime() or WindowInsets.Type.displayCutout()); v.setPadding(0, maxOf(s.top, d(40)), 0, maxOf(s.bottom, d(22))); WindowInsets.CONSUMED } }
        setContentView(all); val u = intent.getStringExtra(ConnectivityManager.EXTRA_CAPTIVE_PORTAL_URL)?.takeIf { it.startsWith("http://") || it.startsWith("https://") } ?: TRY; web.loadUrl(u)
        onBackInvokedDispatcher.registerOnBackInvokedCallback(0) { if (web.canGoBack()) web.goBack() else finish() }
    }
    /** Such pages come without encryption. Everything else of SysBoard may not do that (res/xml/net.xml); this process may, before it asks. */
    private fun plain() { runCatching { val i = ApplicationInfo(applicationInfo); ApplicationInfo::class.java.getDeclaredField("networkSecurityConfigRes").apply { isAccessible = true }.setInt(i, 0); i.flags = i.flags or ApplicationInfo.FLAG_USES_CLEARTEXT_TRAFFIC; val c = object : ContextWrapper(applicationContext) { override fun getApplicationInfo() = i }
        val from = Class.forName("android.security.net.config.ManifestConfigSource").getConstructor(Context::class.java).newInstance(c); val now = Hidden.static("android.security.net.config.ApplicationConfig", "getDefaultInstance")!!; now.javaClass.getDeclaredField("mConfigSource").apply { isAccessible = true }.set(now, from) }.onFailure { Log.w(Shell.TAG, "portal: $it") } }
    /** Whether the network lets everything through now. */
    private fun look() { if (asks || open) return; asks = true; Thread { val y = runCatching { val c = net!!.openConnection(URL(TRY)) as HttpURLConnection; c.connectTimeout = 6000; c.readTimeout = 6000; c.instanceFollowRedirects = false; c.useCaches = false; try { c.responseCode == 204 } finally { c.disconnect() } }.getOrDefault(false); runOnUiThread { asks = false; if (y && !open) { open = true; door?.reportCaptivePortalDismissed(); finish() } } }.start() }
    override fun onDestroy() { if (::web.isInitialized) { web.stopLoading(); web.destroy() }; super.onDestroy() }
}
