package it.astraos.sysboard

import org.json.JSONArray
import org.json.JSONObject

/** What helpers should know about whom the phone belongs to. It is read from the pad for help calls, without the code: that is what it
 *  is for, and the page says so. It is kept outside of what the passcode closes, as it has to be there right after a start. */
internal class Aid(private val sh: Shell) {
    private val all = listOf("name" to "Name", "born" to "Date of birth", "blood" to "Blood group", "allergies" to "Allergies", "ill" to "Illnesses", "takes" to "Medicines", "calls" to "Whom to call", "more" to "Other things to know")
    private fun kept() = runCatching { JSONObject(sh.store().getString("aid", "") ?: "") }.getOrDefault(JSONObject())
    fun leaf(): Leaf { val l = Leaf("Emergency information"); val o = kept()
        l.group("", "Whoever holds this phone can read it without the code, from the pad for emergency calls. It stays on this phone.") { switch("shown", "Show it when the phone is locked", o.optBoolean("shown", true)) }
        for ((k, n) in all) l.group(n) { line("text", k, if (k == "calls") "Name and number" else n, "now" to o.optString(k)) }
        return l }
    fun did(id: String, x: String, on: Boolean) { val o = kept(); if (id == "shown") o.put("shown", on) else if (all.any { it.first == id }) o.put(id, x.trim().take(300)) else return; sh.store().edit().putString("aid", o.toString()).apply(); tell() }
    /** For the pad. */
    fun tell() { val o = kept(); val v = JSONArray(); if (o.optBoolean("shown", true)) for ((k, n) in all) o.optString(k).trim().let { if (it.isNotEmpty()) v.put(JSONArray(listOf(n, it))) }; sh.sys.say("aid" to v) }
}
