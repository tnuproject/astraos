package it.astraos.sysboard

import android.util.Log

/** What Android has for its own parts and does not show to others. If something is not there (another version), nothing happens. */
object Hidden {
    fun cls(n: String): Class<*>? = runCatching { Class.forName(n) }.getOrNull()
    /** Calls the first method of that name which takes these arguments. */
    fun call(on: Any?, name: String, vararg a: Any?): Any? = if (on == null) null else go(on.javaClass, on, name, a)
    fun static(c: String, name: String, vararg a: Any?): Any? = cls(c)?.let { go(it, null, name, a) }
    private fun go(c: Class<*>, on: Any?, name: String, a: Array<out Any?>): Any? {
        var k: Class<*>? = c
        while (k != null) {
            for (m in k.declaredMethods) if (m.name == name && m.parameterCount == a.size && m.parameterTypes.withIndex().all { (i, t) -> fits(t, a[i]) }) {
                return try { m.isAccessible = true; m.invoke(on, *a) } catch (e: Throwable) { Log.w("SysBoard", "$name: ${e.cause ?: e}"); null }
            }
            k = k.superclass
        }
        val near = generateSequence<Class<*>>(c) { it.superclass }.flatMap { it.declaredMethods.asSequence() }.filter { it.name.contains(name.takeLast(9), true) }.take(6).joinToString { it.name + it.parameterTypes.joinToString(",", "(", ")") { t -> t.simpleName } }
        Log.w("SysBoard", "${c.name}.$name(${a.size}) is not there; there is: $near"); return null
    }
    private fun fits(t: Class<*>, v: Any?): Boolean = when {
        v == null -> !t.isPrimitive
        t == Int::class.javaPrimitiveType -> v is Int; t == Boolean::class.javaPrimitiveType -> v is Boolean; t == Long::class.javaPrimitiveType -> v is Long; t == Float::class.javaPrimitiveType -> v is Float
        else -> t.isInstance(v)
    }
    fun service(name: String, stub: String): Any? { val b = static("android.os.ServiceManager", "getService", name) ?: return null; return static("$stub\$Stub", "asInterface", b) }
}
