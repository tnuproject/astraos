package it.astraos.player

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.content.MutableContextWrapper
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Rect
import android.net.Uri
import android.net.http.SslError
import android.os.Environment
import android.os.Message
import android.util.Log
import android.view.ActionMode
import android.view.PixelCopy
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.ByteArrayInputStream
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject

/** What a page and our own drawing stand on. */
class Ground(c: Context) : FrameLayout(c) {
    private var ours = false
    override fun dispatchTouchEvent(e: android.view.MotionEvent): Boolean { if (!Web.under) return super.dispatchTouchEvent(e); if (e.actionMasked == android.view.MotionEvent.ACTION_DOWN) ours = Web.ours(e.x, e.y); return if (ours) getChildAt(0).dispatchTouchEvent(e) else super.dispatchTouchEvent(e) }
}

/**
 * The pages of a browser. What is around them (addresses, tabs, questions) is written in Lyra, which asks "web" for everything
 * and is told by "news" that something has changed; the page itself lies over it, as high as there is room between its bars.
 */
@SuppressLint("SetJavaScriptEnabled", "StaticFieldLeak")
object Web {
    private class Tab(val id: String, val quiet: Boolean) { var v: WebView? = null; var ctx: MutableContextWrapper? = null; var url = ""; var title = ""; var busy = 0; var icon = ""; var wrong = ""; var wide = false; var loud = false; var found = 0; var at = 0; var bad = false; var kept = 0; var own = false; var root: File? = null; var said: JSONObject? = null; var give: List<String> = emptyList() }
    /** Something the page wants to know: answered once. */
    private class Ask(val id: Int, val tab: String, val kind: String, val host: String, val text: String, val had: String, val answer: (Boolean, String) -> Unit)
    private const val FIELD = "(()=>{let e=document.activeElement;while(e&&e.shadowRoot&&e.shadowRoot.activeElement)e=e.shadowRoot.activeElement;if(!e||e.tagName!='INPUT')return '';if(e.type=='password')return 'word';if(!/^(text|email|tel)$/.test(e.type))return '';const f=e.form||document;return /user|e-?mail|login|account/i.test([e.autocomplete,e.name,e.id,e.placeholder].join(' '))||f.querySelector('input[type=password]')?'user':''})()"
    private const val WORD = "(()=>{let e=document.activeElement;while(e&&e.shadowRoot&&e.shadowRoot.activeElement)e=e.shadowRoot.activeElement;return e&&e.tagName=='INPUT'&&e.type=='password'&&e.value})()"
    /** Whether a page has a dark dress of its own; if not, it counts on white paper. */
    private const val DARK = "/dark/.test(getComputedStyle(document.documentElement).colorScheme+(document.querySelector('meta[name=color-scheme]')||{}).content)"
    /** In a page of our own, what can be done with chosen words is shown by the app: Android's bar over them stays away. */
    private class Leaf(c: Context, val t: Tab) : WebView(c) {
        /** The keyboard keeps names and passwords. Only the page knows what a field is for, and only we know whose page it is: a field in
         *  a frame of somebody else gets no answer, nor does a page that everybody on the way can read. */
        override fun onCreateInputConnection(o: android.view.inputmethod.EditorInfo): android.view.inputmethod.InputConnection? {
            val c = super.onCreateInputConnection(o); if (t.quiet) o.imeOptions = o.imeOptions or android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING; if (c == null || t.own) return c
            post { val u = Uri.parse(url ?: ""); if (u.scheme == "https" || u.host == "localhost") evaluateJavascript(FIELD) { r -> val role = r?.trim('"').orEmpty(); if (role == "user" || role == "word") context.getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.sendAppPrivateCommand(this, "it.astraos.site", android.os.Bundle().apply { putString("site", u.host.orEmpty()); putString("role", role) }); if (role == "word" && !t.quiet) heard(u.host.orEmpty(), ++turn) } }
            return c
        }
        private var turn = 0
        /** What stands in a field for a password: Chromium gives the keyboard only dots, so we say it, for as long as somebody is in it. Without that nothing could be kept. */
        private fun heard(site: String, n: Int) { if (n != turn || !isAttachedToWindow) return; evaluateJavascript(WORD) { r -> if (n != turn || r == null || r == "null" || r == "false") return@evaluateJavascript; val s = runCatching { JSONArray("[$r]").getString(0) }.getOrDefault("")
            if (s.isNotEmpty()) context.getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.sendAppPrivateCommand(this, "it.astraos.site", android.os.Bundle().apply { putString("site", site); putString("role", "word"); putString("text", s) }); postDelayed({ heard(site, n) }, 350) } }
        override fun startActionMode(b: ActionMode.Callback, kind: Int): ActionMode? { if (!t.own) return super.startActionMode(b, kind); return Bare(this, b).takeIf { b.onCreateActionMode(it, it.getMenu()) }?.also { b.onPrepareActionMode(it, it.getMenu()) } }
    }
    private class Bare(val v: View, val b: ActionMode.Callback) : ActionMode() {
        private val items = android.widget.PopupMenu(v.context, v).menu; private var over = false
        override fun setTitle(s: CharSequence?) {}
        override fun setTitle(n: Int) {}
        override fun setSubtitle(s: CharSequence?) {}
        override fun setSubtitle(n: Int) {}
        override fun setCustomView(x: View?) {}
        override fun invalidate() { b.onPrepareActionMode(this, items) }
        override fun finish() { if (!over) { over = true; b.onDestroyActionMode(this) } }
        override fun getMenu(): android.view.Menu = items
        override fun getTitle(): CharSequence = ""
        override fun getSubtitle(): CharSequence = ""
        override fun getCustomView(): View? = null
        override fun getMenuInflater() = android.view.MenuInflater(v.context)
    }
    private val tabs = LinkedHashMap<String, Tab>(); private var front = ""; private val asks = ArrayList<Ask>(); private var count = 0
    private var here: Activity? = null; private var ground: FrameLayout? = null; private var over: View? = null; private var gone: WebChromeClient.CustomViewCallback? = null
    private var on = false; private var top = 0; private var bottom = 0; private var high = 0; private var turns = false; private var edge = IntArray(4); private var pick: ValueCallback<Array<Uri>>? = null; private var may: (() -> Unit)? = null

    /** The page lies under what we draw (a map): it fills the screen, and a finger is ours only where we said that something of ours is. */
    @Volatile var under = false; private var keep: List<FloatArray> = emptyList()
    fun ours(x: Float, y: Float): Boolean { val k = ground?.resources?.displayMetrics?.density ?: return true; return keep.any { x >= it[0] * k && y >= it[1] * k && x <= (it[0] + it[2]) * k && y <= (it[1] + it[3]) * k } }
    fun seen(a: Activity, g: FrameLayout) { here = a; ground = g; tabs.values.forEach { it.ctx?.baseContext = a; (it.v?.parent as? ViewGroup)?.removeView(it.v) }; lay() }
    fun left(a: Activity) { if (here != a) return; tabs.values.forEach { t -> (t.v?.parent as? ViewGroup)?.removeView(t.v); t.ctx?.baseContext = Hands.app }; here = null; ground = null }
    private const val ID = "id.astraos.it"
    private const val HERE = "app.invalid"
    /** What a book may do in our page: be seen, and nothing else. */
    private const val STILL = "default-src 'self' data: blob:; style-src 'self' 'unsafe-inline' data:; script-src 'none'; connect-src 'none'; frame-src 'none'; object-src 'none'; form-action 'none'; base-uri 'none'"
    private fun mine(p: String, root: File?): WebResourceResponse {
        // (.../own/ is a folder of what the app keeps: a book that was unpacked there. It comes from somebody else)
        val o = p.indexOf("/own/"); if (root != null && o >= 0) { val f = File(root, p.substring(o + 5)).canonicalFile; val x = f.extension.lowercase()
            if (f.path.startsWith(root.path + "/") && f.isFile) return WebResourceResponse(when (x) { "xhtml", "xht" -> "application/xhtml+xml"; "html", "htm" -> "text/html"; "xml", "opf", "ncx" -> "application/xml"; "css" -> "text/css"; "svg" -> "image/svg+xml"; "jpg", "jpeg" -> "image/jpeg"; "png", "gif", "webp" -> "image/$x"; "ttf", "otf", "woff", "woff2" -> "font/$x"; else -> "application/octet-stream" }, if (x in setOf("jpg", "jpeg", "png", "gif", "webp", "ttf", "otf", "woff", "woff2")) null else "utf-8", 200, "OK", mapOf("Content-Security-Policy" to STILL), f.inputStream()) }
        val dir = File(Hands.app.noBackupFilesDir, "lyra/app").canonicalFile; val f = File(dir, p.trimStart('/')).canonicalFile; if (!f.path.startsWith(dir.path + "/") || !f.isFile) return WebResourceResponse("text/plain", "utf-8", 404, "Not here", emptyMap(), ByteArrayInputStream(ByteArray(0)))
        return WebResourceResponse(when (f.extension) { "html" -> "text/html"; "js", "mjs" -> "text/javascript"; "css" -> "text/css"; "json" -> "application/json"; "svg" -> "image/svg+xml"; "png" -> "image/png"; else -> "application/octet-stream" }, "utf-8", f.inputStream())
    }
    /** What of the screen is covered: the clock, the keyboard. */
    fun edges(e: IntArray) { edge = e; if (ground != null) lay() }
    private var said = false
    private fun news() { if (said) return; said = true; Hands.main.postDelayed({ said = false; Run.does { Engine.tell("news", "web") } }, 40) }
    private fun lay() {
        val g = ground ?: return; val k = g.resources.displayMetrics.density; for ((id, t) in tabs) { val v = t.v ?: continue; val full = under; val show = on && id == front && over == null && t.url.isNotEmpty() && t.wrong.isEmpty()
            if (id == front && v.parent == null) g.addView(v); if (v.parent != null) { v.layoutParams = if (full) FrameLayout.LayoutParams(-1, -1) else FrameLayout.LayoutParams(-1, if (high > 0) (high * k).toInt() else -1).apply { topMargin = edge[1] + (top * k).toInt(); bottomMargin = if (high > 0) 0 else edge[3] + (bottom * k).toInt(); leftMargin = edge[0]; rightMargin = edge[2] }; v.visibility = if (show) View.VISIBLE else View.INVISIBLE; if (show) v.onResume() else if (id != front) { g.removeView(v); v.onPause() } } }
    }

    /** From any thread but the main one. */
    fun ask(w: JSONObject): Any? { val f = FutureTask { does(w) }; Hands.main.post(f); return f.get(8, TimeUnit.SECONDS) }
    private fun does(w: JSONObject): Any? {
        val t = tabs[w.optString("id", front)]; when (w.optString("do")) {
            "look" -> {}
            "new" -> { val n = Tab(w.getString("id"), w.optBoolean("quiet")); n.wide = w.optBoolean("wide"); n.loud = w.optBoolean("sound"); tabs[n.id] = n; if (!w.optBoolean("behind")) front = n.id; if (w.optBoolean("later")) { n.url = w.optString("url"); n.title = w.optString("title"); if (front == n.id && n.url.isNotEmpty()) go(n, n.url) else lay() } else if (w.optString("url").isNotEmpty()) go(n, w.getString("url")) else lay() }
            "go" -> t?.let { go(it, w.getString("url")) }
            "back" -> t?.let { if (it.wrong.isNotEmpty() && it.v?.canGoBack() != true) it.wrong = "" else it.v?.goBack() }; "forward" -> t?.v?.goForward()
            "reload" -> t?.let { x -> if (x.v == null || x.wrong.isNotEmpty()) go(x, x.url) else x.v?.reload() }; "stop" -> t?.v?.stopLoading()
            "front" -> { front = w.getString("id"); tabs[front]?.let { if (it.v == null && it.url.isNotEmpty()) go(it, it.url) }; lay() }
            "close" -> { t?.let(::end); tabs.remove(t?.id); if (front == t?.id) front = tabs.keys.lastOrNull() ?: ""; lay() }
            "room" -> { top = w.optInt("top", top); bottom = w.optInt("bottom", bottom); high = w.optInt("high", 0); turns = w.optBoolean("turns"); if (w.has("on")) on = w.getBoolean("on"); under = on && w.optBoolean("under"); w.optJSONArray("keep")?.let { a -> keep = (0 until a.length()).map { i -> a.getJSONArray(i).let { r -> FloatArray(4) { n -> r.getDouble(n).toFloat() } } } }; Run.seen?.over(under); lay(); if (on && w.optBoolean("focus")) tabs[front]?.v?.requestFocus() }
            // (a page that the app itself has written, around a player that a site gives to others; what it has to say stands in its title)
            "page" -> t?.let { x -> x.own = true; x.wrong = ""; x.said = null; x.root = w.optString("root").takeIf { it.isNotEmpty() }?.let { File(it).canonicalFile }?.takeIf { it.path.startsWith(Hands.app.dataDir.canonicalPath + "/") }; x.url = w.optString("as").ifEmpty { "https://$HERE/" }; val v = x.v ?: make(x).also { x.v = it }; v.settings.mediaPlaybackRequiresUserGesture = false; v.setBackgroundColor(0xff000000.toInt())
                // (a page that lies among the files of the app itself: https://app.invalid/ is that folder, and is nowhere else)
                if (w.has("html")) v.loadDataWithBaseURL(x.url, w.getString("html"), "text/html", "utf-8", x.url) else { x.url = "https://$HERE/" + w.getString("file"); v.overScrollMode = View.OVER_SCROLL_NEVER; v.isVerticalScrollBarEnabled = false; v.loadUrl(x.url) }; lay() }
            // (what the call gives back stands under the name "as" in what this says of the page)
            "run" -> t?.let { x -> if (x.own) { val n = w.optString("as"); x.v?.evaluateJavascript(w.getString("js"), if (n.isEmpty()) null else ValueCallback { r -> x.said = (x.said ?: JSONObject()).put(n, runCatching { org.json.JSONTokener(r).nextValue() }.getOrNull() ?: JSONObject.NULL); news() }) } }
            // a file that our own script in the page may read, once, at https://HOST/.astra/KEY: what is to be sent
            "lend" -> lent[w.getString("key")] = w.getString("file")
            // (the next time this page asks for a file it gets these, and nobody is asked: a film that was just made here)
            "give" -> t?.give = w.optJSONArray("files")?.let { l -> List(l.length()) { l.getString(it) } } ?: emptyList()
            "find" -> t?.v?.let { v -> val s = w.optString("text"); if (s.isEmpty()) { v.clearMatches(); t.found = 0 } else if (w.has("next")) v.findNext(w.getBoolean("next")) else v.findAllAsync(s) }
            "wide" -> t?.let { it.wide = w.optBoolean("on"); it.v?.let { v -> way(v, it); v.reload() } }
            "zoom" -> t?.v?.settings?.textZoom = w.optInt("to", 100)
            "full" -> { gone?.onCustomViewHidden(); shut() }
            "answer" -> { val a = asks.find { it.id == w.getInt("ask") }; if (a != null) { asks.remove(a); a.answer(w.optBoolean("yes"), w.optString("text")) } }
            "clear" -> { val c = CookieManager.getInstance(); if (w.optBoolean("cookies", true)) { c.removeAllCookies(null); c.flush(); WebStorage.getInstance().deleteAllData(); GeolocationPermissions.getInstance().clearAll() }; tabs.values.forEach { it.v?.clearCache(true); it.v?.clearFormData() } }
            "dress" -> dress = w.optString("css")
            "fetch" -> fetch(w.getString("url"), "", w.optString("name"), t)
        }; news(); return look()
    }
    /**
     * The sites on which this app does something for whoever is signed in there ("accounts" in its app.json, with all below them). The
     * person signs in on the page of the site itself; the app then asks the page, which asks its own server as it always does.
     * On every other page the app can do nothing.
     */
    private val accounts by lazy { runCatching { JSONObject(Hands.app.assets.open("app/app.json").use { it.readBytes().decodeToString() }).optJSONArray("accounts")?.let { l -> List(l.length()) { l.getString(it) } } }.getOrNull() ?: emptyList() }
    private fun ours(u: String?): Boolean { val x = Uri.parse(u ?: ""); val h = x.host ?: return false; return x.scheme == "https" && accounts.any { h == it || h.endsWith(".$it") } }
    private val lent = java.util.concurrent.ConcurrentHashMap<String, String>()
    private val waits = java.util.concurrent.ConcurrentHashMap<Int, java.util.concurrent.CompletableFuture<Any?>>(); private val turn = java.util.concurrent.atomic.AtomicInteger()
    /** An app's own `start.js`, if it has one, is there before anything else of a page of those sites: it can hear what the page is answered from the beginning. */
    @SuppressLint("RequiresFeature") private fun early(v: WebView) { val f = File(Hands.app.noBackupFilesDir, "lyra/app/start.js"); if (accounts.isEmpty() || !f.isFile || !WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return
        runCatching { WebViewCompat.addDocumentStartJavaScript(v, f.readText(), accounts.flatMap { listOf("https://$it", "https://*.$it") }.toSet()) }.onFailure { Log.w("Lyra", "start.js: $it") } }
    @SuppressLint("RequiresFeature") private fun hear(v: WebView) { if (accounts.isEmpty() || !WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
        runCatching { WebViewCompat.addWebMessageListener(v, "astra", accounts.flatMap { listOf("https://$it", "https://*.$it") }.toSet()) { _, m, _, main, _ -> if (!main) return@addWebMessageListener; val j = runCatching { JSONObject(m.data ?: "") }.getOrNull() ?: return@addWebMessageListener
            if (!j.has("n")) { val s = j.toString(); Run.does { Engine.tell("news", "page:$s") } } else waits.remove(j.getInt("n"))?.let { f -> if (j.has("wrong")) f.completeExceptionally(Exception(j.getString("wrong"))) else f.complete(j.opt("is")) } } }.onFailure { Log.w("Lyra", "hear: $it") } }
    /** Runs the body of an async function in the page; `q` in it is what the app gives along. From any thread but the main one. */
    fun call(w: JSONObject): Any? {
        // (what is to run lies in a file of the app, or is said here)
        val dir = File(Hands.app.noBackupFilesDir, "lyra/app").canonicalFile; val js = w.optString("file").let { if (it.isEmpty()) w.getString("js") else File(dir, it).canonicalFile.also { f -> if (!f.path.startsWith(dir.path + "/")) throw Exception("There is no such file") }.readText() }
        val n = turn.incrementAndGet(); val f = java.util.concurrent.CompletableFuture<Any?>(); waits[n] = f
        Hands.main.post { val t = tabs[w.optString("id", front)]; val v = t?.v; if (v == null || !ours(v.url)) { waits.remove(n); f.completeExceptionally(Exception("This page does not belong to the app")); return@post }
            v.evaluateJavascript("(async()=>{const say=o=>astra.postMessage(JSON.stringify({n:$n,...o}));try{const r=await(async q=>{$js\n})(${(w.opt("with") ?: JSONObject.NULL).let { if (it is String) JSONObject.quote(it) else "$it" }.replace("\u2028", "\\u2028").replace("\u2029", "\\u2029")});say({is:r===undefined?null:r})}catch(e){say({wrong:String(e&&e.message||e)})}})()", null) }
        try { return f.get((w.optDouble("wait", 25.0) * 1000).toLong().coerceIn(500, 300_000), TimeUnit.MILLISECONDS) } catch (e: java.util.concurrent.TimeoutException) { throw Exception("The answer took too long") } catch (e: java.util.concurrent.ExecutionException) { throw Exception(e.cause?.message ?: "$e") } finally { waits.remove(n) }
    }
    private fun look(): JSONObject {
        val l = JSONArray(); for (t in tabs.values) l.put(JSONObject().put("id", t.id).put("url", t.url).put("title", t.title).put("busy", t.busy / 100.0).put("back", t.v?.canGoBack() == true).put("forward", t.v?.canGoForward() == true).put("quiet", t.quiet).put("wide", t.wide).put("icon", t.icon).put("wrong", t.wrong).put("safe", t.url.startsWith("https:") && !t.bad).put("found", t.found).put("at", t.at).put("kept", t.kept).apply { t.said?.let { put("said", it) } })
        val q = JSONArray(); for (a in asks) q.put(JSONObject().put("id", a.id).put("tab", a.tab).put("kind", a.kind).put("host", a.host).put("text", a.text).put("had", a.had)); return JSONObject().put("tabs", l).put("front", front).put("asks", q).put("apart", apart()).put("engine", engine().substringBefore('.')).put("full", over != null).put("loads", loads())
    }
    private fun end(t: Tab) { t.v?.let { (it.parent as? ViewGroup)?.removeView(it); it.stopLoading(); it.destroy() }; t.v = null; asks.removeAll { it.tab == t.id }; if (t.quiet && tabs.values.none { it.quiet && it != t }) Hands.main.postDelayed({ forget() }, 400) }
    /** Private tabs live in a place of their own, and with the last of them it is thrown away. */
    private fun apart() = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
    private fun forget() { if (apart() && tabs.values.none { it.quiet && it.v != null }) runCatching { ProfileStore.getInstance().deleteProfile("quiet") }.onFailure { runCatching { val p = ProfileStore.getInstance().getProfile("quiet") ?: return; p.cookieManager.removeAllCookies(null); p.webStorage.deleteAllData() } } }

    private fun go(t: Tab, url: String) { t.url = url; t.own = false; t.wrong = ""; t.bad = false; t.busy = 5; val v = t.v ?: make(t).also { t.v = it }; v.settings.mediaPlaybackRequiresUserGesture = !t.loud; v.loadUrl(url); lay() }
    private fun ask(t: Tab, kind: String, host: String, text: String, had: String = "", answer: (Boolean, String) -> Unit) { asks.add(Ask(++count, t.id, kind, host, text, had, answer)); news() }
    private fun host(u: String?) = Uri.parse(u ?: "").host?.removePrefix("www.") ?: ""
    private fun way(v: WebView, t: Tab) { v.settings.userAgentString = if (t.wide) "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${engine()} Safari/537.36 Planet/$VERSION" else "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${engine()} Mobile Safari/537.36 Planet/$VERSION" }
    private const val VERSION = "27"
    private fun engine() = (WebView.getCurrentWebViewPackage()?.versionName ?: "140").substringBefore('.') + ".0.0.0"

    /** How the pages of an app that shows one site move: a sheet of styles that every page gets before it is drawn. */
    private var dress = ""
    @SuppressLint("RequiresFeature") private fun dress(v: WebView) { if (dress.isEmpty() || !WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return; runCatching { WebViewCompat.addDocumentStartJavaScript(v, "(()=>{try{const s=new CSSStyleSheet();s.replaceSync(${JSONObject.quote(dress)});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}catch(e){}})()", setOf("*")) }.onFailure { Log.w("Lyra", "dress: $it") } }

    /**
     * "Continue with astraID" on a page: who is signed in on this phone need not write anything. The system asks (docs/astraid.md), and
     * what comes of it goes back to the site as the page of our server sends it. Nothing: that page itself is to be shown.
     */
    private fun enter(u: Uri): WebResourceResponse? {
        if (u.scheme != "https" || u.host != ID || u.path != "/enter" || u.isOpaque) return null; fun g(k: String) = u.getQueryParameter(k).orEmpty()
        if (g("code_challenge_method") != "S256" || g("response_type") !in setOf("", "code") || g("prompt") in setOf("none", "login", "select_account") || g("redirect_uri").isEmpty()) return null
        val o = JSONObject().put("state", g("state")).put("iss", "https://$ID")
        try { o.put("code", Me.look(Hands.app, JSONObject().put("client", g("client_id")).put("to", g("redirect_uri")).put("proof", g("code_challenge")).put("nonce", g("nonce")).put("mail", "email" in g("scope").split(" ")))!!.getString("code")) }
        catch (e: Exception) { Log.i("Lyra", "astraID: ${e.message}"); if (e.message != "They have said no") return null; o.put("error", "access_denied") }
        fun js(s: String) = s.replace("<", "\\u003c").replace("\u2028", "").replace("\u2029", "")
        val page = "<!doctype html><meta charset=utf-8><meta name=color-scheme content=\"light dark\"><script>const v=${js("$o")},to=${js(JSONObject.quote(g("redirect_uri")))};if(${g("response_mode") == "web_message"}&&opener){opener.postMessage({astra:'enter',...v},new URL(to).origin);close()}else{const u=new URL(to);for(const[k,x]of Object.entries(v))if(x)u.searchParams.set(k,x);location.replace(u)}</script>"
        return WebResourceResponse("text/html", "utf-8", 200, "OK", mapOf("Cache-Control" to "no-store", "Referrer-Policy" to "no-referrer"), ByteArrayInputStream(page.toByteArray()))
    }
    private fun make(t: Tab): WebView {
        val c = MutableContextWrapper(here ?: Hands.app); t.ctx = c; val v = Leaf(c, t); val s = v.settings; s.javaScriptEnabled = true; s.domStorageEnabled = true; s.useWideViewPort = true; s.loadWithOverviewMode = true; s.builtInZoomControls = true; s.displayZoomControls = false; s.setSupportMultipleWindows(true); s.javaScriptCanOpenWindowsAutomatically = false
        s.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW; s.allowFileAccess = false; s.allowContentAccess = false; s.mediaPlaybackRequiresUserGesture = true; s.setGeolocationEnabled(true); s.safeBrowsingEnabled = false; way(v, t); dress(v); hear(v); early(v); if (t.quiet) { s.cacheMode = WebSettings.LOAD_NO_CACHE }
        val own = if (t.quiet && apart()) { WebViewCompat.setProfile(v, "quiet"); WebViewCompat.getProfile(v).cookieManager } else CookieManager.getInstance(); own.setAcceptThirdPartyCookies(v, false); v.isNestedScrollingEnabled = true; v.setBackgroundColor(if (Run.dark(c)) 0xff1c1c1e.toInt() else -1)
        v.setFindListener { at, n, over -> if (over) { t.found = n; t.at = if (n > 0) at + 1 else 0; news() } }
        v.setDownloadListener { u, agent, how, kind, _ -> fetch(u, agent, URLUtil.guessFileName(u, how, kind), t) }
        v.setOnLongClickListener { val h = v.hitTestResult; val m = Hands.main; when (h.type) {
            WebView.HitTestResult.SRC_ANCHOR_TYPE, WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE, WebView.HitTestResult.IMAGE_TYPE -> { val r = Message.obtain(android.os.Handler(m.looper) { x -> val a = x.data.getString("url") ?: ""; val p = x.data.getString("src") ?: ""; if (a.isNotEmpty() || p.isNotEmpty()) ask(t, "link", host(a.ifEmpty { p }), a, p) { _, _ -> }; true }); v.requestFocusNodeHref(r); true }
            else -> false } }
        v.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean { val u = r.url
                // (a link to a site that an app of ours is there for, tapped on another site: it opens there)
                if (r.isForMainFrame && r.hasGesture() && !r.isRedirect && host("$u") != host(t.url) && Hands.client(u) != null) { Hands.open("$u"); return true }
                if (u.scheme == "http" || u.scheme == "https" || u.scheme == "about" || u.scheme == "blob" || u.scheme == "data" || u.scheme == "javascript") return false; if (r.isForMainFrame && r.hasGesture()) away(t, "$u"); return true }
            override fun onPageStarted(v: WebView, u: String, i: Bitmap?) { t.url = u; t.wrong = ""; t.bad = false; t.icon = ""; t.busy = 10; t.kept = 0; t.found = 0; lay(); news() }
            override fun onPageCommitVisible(v: WebView, u: String) { if (!t.own) v.evaluateJavascript(DARK) { r -> v.setBackgroundColor(if (r == "true" && Run.dark(c)) 0xff1c1c1e.toInt() else -1) } }
            override fun onPageFinished(v: WebView, u: String) { t.busy = 0; t.url = v.url ?: u; t.title = v.title ?: ""; if (!t.quiet) CookieManager.getInstance().flush(); news() }
            override fun doUpdateVisitedHistory(v: WebView, u: String, again: Boolean) { t.url = u; news() }
            override fun onReceivedError(v: WebView, r: WebResourceRequest, e: WebResourceError) { if (!r.isForMainFrame) return; t.url = "${r.url}"; t.busy = 0; t.wrong = when (e.errorCode) { ERROR_HOST_LOOKUP -> "name"; ERROR_CONNECT, ERROR_IO -> "connect"; ERROR_TIMEOUT -> "time"; ERROR_FAILED_SSL_HANDSHAKE -> "safe"; else -> "other" }; lay(); news() }
            override fun onReceivedSslError(v: WebView, h: SslErrorHandler, e: SslError) { h.cancel(); if (e.url == t.url || host(e.url) == host(t.url)) { t.wrong = "safe"; t.bad = true; t.busy = 0; lay(); news() } }
            override fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean { Log.w("Lyra", "a page has ended (${d.didCrash()})"); (v.parent as? ViewGroup)?.removeView(v); v.destroy(); t.v = null; t.busy = 0; t.wrong = "gone"; news(); return true }
            override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? { if (!r.isForMainFrame && r.url.path?.startsWith("/.astra/") == true && ours("${r.url}")) return lent.remove(r.url.lastPathSegment ?: "")?.let { p -> val f = File(p); if (f.isFile) WebResourceResponse(Door.kind(p), null, f.inputStream()) else null } ?: WebResourceResponse("text/plain", "utf-8", 404, "Not here", emptyMap(), ByteArrayInputStream(ByteArray(0))); if (r.isForMainFrame && !t.own && !t.quiet && r.method == "GET") enter(r.url)?.let { return it }; if (t.own && r.url.host == HERE) return mine(r.url.path ?: "", t.root); if (r.isForMainFrame || t.own) return null; val h = r.url.host ?: return null; if (!spies(h) || h.endsWith(".${host(t.url)}")) return null; t.kept++; return WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0))) }
        }
        v.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(v: WebView, n: Int) { t.busy = if (n >= 100) 0 else maxOf(n, 10); news() }
            override fun onReceivedTitle(v: WebView, s: String?) { t.title = s ?: ""; news() }
            override fun onReceivedIcon(v: WebView, i: Bitmap?) { if (i == null || i.width < 16) return; val f = File(Hands.app.filesDir, "icons/${host(t.url).ifEmpty { return }}.png"); val b = i.copy(Bitmap.Config.ARGB_8888, false) ?: return; Hands.slow.execute { runCatching { f.parentFile?.mkdirs(); f.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }; Hands.main.post { t.icon = f.path; news() } } } }
            override fun onCreateWindow(v: WebView, small: Boolean, touched: Boolean, m: Message): Boolean { if (!touched) return false; val n = Tab("w${System.nanoTime()}", t.quiet); n.v = make(n); tabs[n.id] = n; front = n.id; (m.obj as WebView.WebViewTransport).webView = n.v; m.sendToTarget(); n.url = "about:blank"; lay(); news(); return true }
            override fun onCloseWindow(v: WebView) { does(JSONObject().put("do", "close").put("id", t.id)) }
            override fun onShowCustomView(v: View, c: CustomViewCallback) { if (over != null) { c.onCustomViewHidden(); return }; over = v; gone = c; ground?.addView(v, FrameLayout.LayoutParams(-1, -1)); v.setBackgroundColor(0xff000000.toInt()); here?.window?.insetsController?.hide(android.view.WindowInsets.Type.systemBars()); if (turns) here?.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE; lay(); news() }
            override fun onHideCustomView() = shut()
            override fun onJsAlert(v: WebView, u: String, s: String, r: JsResult): Boolean { ask(t, "alert", host(u), s) { _, _ -> r.confirm() }; return true }
            override fun onJsConfirm(v: WebView, u: String, s: String, r: JsResult): Boolean { ask(t, "confirm", host(u), s) { y, _ -> if (y) r.confirm() else r.cancel() }; return true }
            override fun onJsBeforeUnload(v: WebView, u: String, s: String, r: JsResult): Boolean { ask(t, "leave", host(u), s) { y, _ -> if (y) r.confirm() else r.cancel() }; return true }
            override fun onJsPrompt(v: WebView, u: String, s: String, had: String?, r: JsPromptResult): Boolean { ask(t, "prompt", host(u), s, had ?: "") { y, x -> if (y) r.confirm(x) else r.cancel() }; return true }
            override fun onGeolocationPermissionsShowPrompt(o: String, c: GeolocationPermissions.Callback) { ask(t, "place", host(o), "") { y, _ -> if (!y) c.invoke(o, false, false) else allowed(listOf(Manifest.permission.ACCESS_COARSE_LOCATION)) { g -> c.invoke(o, g, false) } } }
            override fun onPermissionRequest(r: PermissionRequest) {
                val l = r.resources.toList(); val cam = PermissionRequest.RESOURCE_VIDEO_CAPTURE in l; val mic = PermissionRequest.RESOURCE_AUDIO_CAPTURE in l; if (!cam && !mic) { if (PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID in l) r.grant(arrayOf(PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID)) else r.deny(); return }
                ask(t, if (cam && mic) "both" else if (cam) "camera" else "microphone", r.origin.host ?: "", "") { y, _ -> if (!y) r.deny() else allowed(listOfNotNull(if (cam) Manifest.permission.CAMERA else null, if (mic) Manifest.permission.RECORD_AUDIO else null)) { g -> if (g) r.grant(l.filter { it == PermissionRequest.RESOURCE_VIDEO_CAPTURE || it == PermissionRequest.RESOURCE_AUDIO_CAPTURE }.toTypedArray()) else r.deny() } }
            }
            override fun onShowFileChooser(v: WebView, c: ValueCallback<Array<Uri>>, p: FileChooserParams): Boolean { if (t.give.isNotEmpty()) { c.onReceiveValue(t.give.map { Door.of(Hands.app, it) }.toTypedArray()); t.give = emptyList(); return true }; pick?.onReceiveValue(null); pick = c; val a = here ?: return false; return runCatching { a.startActivityForResult(p.createIntent().putExtra(Intent.EXTRA_ALLOW_MULTIPLE, p.mode == FileChooserParams.MODE_OPEN_MULTIPLE), PICK) }.onFailure { pick = null }.isSuccess }
        }; return v
    }
    const val PICK = 41; const val MAY = 42
    fun picked(r: Int, d: Intent?) { val c = pick ?: return; pick = null; val l = d?.clipData?.let { x -> List(x.itemCount) { x.getItemAt(it).uri } } ?: listOfNotNull(d?.data); c.onReceiveValue(if (r == Activity.RESULT_OK && l.isNotEmpty()) l.toTypedArray() else null) }
    /** The app itself has to be allowed first what a page wants. */
    private fun allowed(l: List<String>, then: (Boolean) -> Unit) { val a = here ?: return then(false); val all = { l.all { a.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED } }; if (all()) return then(true); may = { then(all()) }; a.requestPermissions(l.toTypedArray(), MAY) }
    fun may() { may?.invoke(); may = null }
    /** "camera", "microphone", "place": asked when it is needed. From any thread but the main one. */
    fun wants(l: List<String>): Boolean { val f = java.util.concurrent.CompletableFuture<Boolean>(); Hands.main.post { allowed(l.mapNotNull { when (it) { "camera" -> Manifest.permission.CAMERA; "microphone" -> Manifest.permission.RECORD_AUDIO; "place" -> Manifest.permission.ACCESS_COARSE_LOCATION; else -> null } }) { f.complete(it) } }; return runCatching { f.get(180, TimeUnit.SECONDS) }.getOrDefault(false) }
    /** What the site has given this phone to remember, for the films that it gives only to its own page. */
    fun memory(url: String): Map<String, String> = if (!ours(url)) emptyMap() else runCatching { CookieManager.getInstance().getCookie(url) }.getOrNull()?.takeIf { it.isNotEmpty() }?.let { mapOf("Cookie" to it, "Referer" to "https://" + (accounts.firstOrNull { a -> Uri.parse(url).host.orEmpty().endsWith(a) } ?: "").let { a -> if (a.count { it == '.' } == 1) "www.$a" else a } + "/") } ?: emptyMap()
    private fun shut() { val v = over ?: return; ground?.removeView(v); over = null; gone = null; here?.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED; here?.window?.insetsController?.show(android.view.WindowInsets.Type.systemBars()); lay(); news() }
    /** While a film fills the screen, going back leaves it. */
    fun back(): Boolean { if (over == null) return false; gone?.onCustomViewHidden(); shut(); return true }

    /** An address for another app (mail, a call, the Market): only when the person has touched something, and never one that names a part of an app. */
    private fun away(t: Tab, u: String) {
        val i = runCatching { if (u.startsWith("intent:")) Intent.parseUri(u, Intent.URI_INTENT_SCHEME) else Intent(Intent.ACTION_VIEW, Uri.parse(u)) }.getOrNull() ?: return; i.addCategory(Intent.CATEGORY_BROWSABLE); i.component = null; i.selector = null; i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK); i.flags = i.flags and (Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION).inv()
        val name = Hands.app.packageManager.resolveActivity(i, 0)?.loadLabel(Hands.app.packageManager)?.toString(); if (name == null) { i.getStringExtra("browser_fallback_url")?.let { if (it.startsWith("https:")) go(t, it) }; return }
        ask(t, "away", host(t.url), name) { y, _ -> if (y) runCatching { here?.startActivity(i) } }
    }

    // ---- what is fetched
    private val names = HashMap<Long, String>()
    private fun fetch(u: String, agent: String, name: String, t: Tab?) {
        if (u.startsWith("data:")) { Hands.slow.execute { runCatching { val k = u.substringAfter("data:").substringBefore(','); val b = u.substringAfter(','); val f = free(name.ifEmpty { "file" }); f.writeBytes(if (k.endsWith(";base64")) android.util.Base64.decode(b, 0) else Uri.decode(b).toByteArray()); Hands.main.post { ask(t ?: return@post, "came", "", f.name, f.path) { _, _ -> } } }.onFailure { Log.w("Lyra", "fetch: $it") } }; return }
        if (!u.startsWith("http")) return; val n = name.ifEmpty { URLUtil.guessFileName(u, null, null) }; val f = free(n); val r = DownloadManager.Request(Uri.parse(u)).setNotificationVisibility(DownloadManager.Request.VISIBILITY_HIDDEN).setTitle(f.name).setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, f.name); (if (t?.quiet == true && t.v != null && apart()) WebViewCompat.getProfile(t.v!!).cookieManager else CookieManager.getInstance()).getCookie(u)?.let { r.addRequestHeader("Cookie", it) }; r.addRequestHeader("User-Agent", agent.ifEmpty { t?.v?.settings?.userAgentString ?: "Planet" }); t?.url?.let { if (it.startsWith("http")) r.addRequestHeader("Referer", it) }
        runCatching { names[Hands.app.getSystemService(DownloadManager::class.java).enqueue(r)] = f.name; tick() }.onFailure { Log.w("Lyra", "fetch: $it") }
    }
    private fun free(n: String): File { val d = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS); d.mkdirs(); var f = File(d, n); var i = 2; while (f.exists()) f = File(d, "${n.substringBeforeLast('.')} ${i++}${if ('.' in n) "." + n.substringAfterLast('.') else ""}"); return f }
    private var ticks = false
    private fun tick() { if (ticks) return; ticks = true; Hands.main.postDelayed({ ticks = false; news(); if (names.isNotEmpty() && (0 until loads().length()).any { loads().getJSONObject(it).getString("state") == "goes" }) tick() }, 600) }
    private fun loads(): JSONArray {
        val o = JSONArray(); if (names.isEmpty()) return o; Hands.app.getSystemService(DownloadManager::class.java).query(DownloadManager.Query().setFilterById(*names.keys.toLongArray()))?.use { q -> while (q.moveToNext()) { val id = q.getLong(q.getColumnIndexOrThrow(DownloadManager.COLUMN_ID)); val s = q.getInt(q.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS)); val had = q.getLong(q.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR)); val of = q.getLong(q.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES))
            o.put(JSONObject().put("id", "$id").put("name", names[id]).put("state", when (s) { DownloadManager.STATUS_SUCCESSFUL -> "done"; DownloadManager.STATUS_FAILED -> "wrong"; else -> "goes" }).put("part", if (of > 0) had.toDouble() / of else 0.0).put("size", of).put("path", File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), names[id] ?: "").path)) } }; return o
    }
    /** The page as it is seen now, for the overview of the tabs. */
    fun shot(to: String): Boolean {
        val l = CountDownLatch(1); var ok = false; Hands.main.post { val v = tabs[front]?.v; val a = here; if (v == null || a == null || v.visibility != View.VISIBLE || v.width < 2) { l.countDown(); return@post }; val at = IntArray(2); v.getLocationInWindow(at); val k = 420f / v.width; val b = Bitmap.createBitmap(420, maxOf(2, (v.height * k).toInt()), Bitmap.Config.ARGB_8888)
            runCatching { PixelCopy.request(a.window, Rect(at[0], at[1], at[0] + v.width, at[1] + v.height), b, { r -> if (r == PixelCopy.SUCCESS) Hands.slow.execute { runCatching { File(to).parentFile?.mkdirs(); val t = File("$to.part"); t.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 80, it) }; ok = t.renameTo(File(to)) }; l.countDown() } else l.countDown() }, Hands.main) }.onFailure { l.countDown() } }
        l.await(2, TimeUnit.SECONDS); return ok
    }

    /** Whoever counts people over many sites is not asked anything. Their own pages open as all others. */
    private fun spies(h: String): Boolean { var x = h; while (true) { if (x in SPIES) return true; val i = x.indexOf('.'); if (i < 0) return false; x = x.substring(i + 1) } }
    private val SPIES = ("doubleclick.net googlesyndication.com googleadservices.com google-analytics.com googletagmanager.com googletagservices.com adservice.google.com app-measurement.com connect.facebook.net facebook.net amazon-adsystem.com adnxs.com adsrvr.org criteo.com criteo.net taboola.com outbrain.com pubmatic.com rubiconproject.com openx.net casalemedia.com indexww.com smartadserver.com adform.net teads.tv sharethrough.com 33across.com yieldmo.com triplelift.com 3lift.com bidswitch.net contextweb.com sovrn.com lijit.com gumgum.com media.net mgid.com revcontent.com zemanta.com quantserve.com quantcount.com scorecardresearch.com comscore.com chartbeat.com chartbeat.net parsely.com hotjar.com hotjar.io mouseflow.com fullstory.com crazyegg.com clarity.ms bat.bing.com mixpanel.com amplitude.com segment.io segment.com heapanalytics.com kissmetrics.com optimizely.com branch.io adjust.com appsflyer.com kochava.com " +
        "demdex.net omtrdc.net everesttech.net bluekai.com krxd.net exelator.com agkn.com rlcdn.com tapad.com crwdcntrl.net eyeota.net mathtag.com turn.com simpli.fi adroll.com perfectaudience.com ads-twitter.com analytics.twitter.com static.ads-twitter.com ads.linkedin.com px.ads.linkedin.com snap.licdn.com analytics.tiktok.com ct.pinterest.com tr.snapchat.com sc-static.net mc.yandex.ru an.yandex.ru top-fwz1.mail.ru moatads.com doubleverify.com adsafeprotected.com integralads.com flashtalking.com serving-sys.com innovid.com spotxchange.com spotx.tv springserve.com freewheel.tv fwmrm.net adcolony.com applovin.com unityads.unity3d.com inmobi.com vungle.com popads.net popcash.net propellerads.com exoclick.com juicyads.com trafficjunky.net id5-sync.com liadm.com permutive.com newrelic.com nr-data.net").split(' ').toHashSet()
}
