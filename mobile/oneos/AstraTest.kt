package com.fahadali.oneos.core.root

import com.fahadali.oneos.core.model.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Setting astraOS up and starting it, step by step as PrepareJob and LaunchJob do it, on a pretended phone with the root script
 * itself; with the lists that are in the app (small files stand in for what they name). What is not tried: astraOS running.
 */
class AstraTest {
    private val image = Images.ASTRAOS
    private val profile = Profiles.BUILT_IN.single { it.codename == "e3q" }
    private val set = PackageSets.byId(profile.choice(image.id)!!.packageSetId)!!

    @Test fun oneSystemAndOnePhone() {
        assertEquals(listOf(image.id), profile.choices.map { it.imageId }); assertEquals(image.id, set.imageId); assertTrue(profile.enabled); assertEquals(image, Images.byId(image.id))
        assertFalse("root would refuse to hide what is not there", image.gmsHideable); assertEquals(emptyList<String>(), SessionEnv.validate(SessionEnv.generate(profile), image = image))
    }

    /** The other phones that may take it: each has astraOS alone, and what OneOS would start it with is in order. */
    @Test fun everyPhoneOfTheList() {
        val all = Profiles.BUILT_IN; assertTrue("${all.size} phones", all.size > 30); println("phones: ${all.size}: " + all.joinToString { it.codename })
        for (p in all) { assertEquals(p.label, listOf(image.id), p.choices.map { it.imageId }); assertEquals(p.label, FormFactor.BAR, p.form); assertEquals(p.label, emptyList<String>(), SessionEnv.validate(SessionEnv.generate(p), image = image)) }
    }

    /** What the build has put into the app: each file that the lists name is there, under its sum. */
    @Test fun allFilesAreInTheApp() {
        val at = File(System.getenv("ASTRA_ASSETS") ?: return, "oneos"); fun list(n: String) = at.walk().first { it.name == "$n.sha256" }.readText().let(ShaList::parse).also { assertEquals(emptyList<String>(), it.problems) }.entries
        val sums = list(set.id); assertEquals(emptyList<String>(), set.check(ShaList.render(sums))); val scripts = list("scripts"); assertEquals(emptySet<String>(), RootScript.SCRIPTS.toSet() - scripts.keys); assertTrue((scripts.keys - RootScript.SCRIPTS.toSet()).size == 1)
        val gone = (sums + scripts).filter { (_, h) -> !File(at, "files/$h").isFile }.keys; assertEquals(emptySet<String>(), gone); for ((n, h) in sums + scripts) assertEquals(n, h, Hashes.sha256(File(at, "files/$h").readBytes()))
        val j = File(at, "patch-sources.json").readText(); assertFalse(j, j.contains("profile"))
    }

    @Test fun setUpAndStart() {
        val shells = TestShell.available(); assertTrue("no shell to try it with", shells.isNotEmpty())
        for (s in shells) FakeRoot(s, Shipped.rootScript.readBytes()).use { fr ->
            fr.props.putAll(mapOf("ro.build.fingerprint" to "samsung/e3qxeea/e3q:17/CP2A.260605.012/S928BXXU6EZIF:user/release-keys", "ro.product.model" to "SM-S928B", "ro.product.device" to "e3q", "ro.soc.model" to "SM8650", "ro.build.version.sdk" to "37")); fr.writeProps()
            val raw = ByteArray(70_000) { (it % 251).toByte() }; fr.env["ONEOS_TEST_RAW"] = "${raw.size} ${Hashes.sha256(raw)}"; val files = (RootScript.SCRIPTS + set.names).associateWith { if (it == "host_installd.txt") Shipped.installdFixture.readBytes() else "$it stands here\n".toByteArray() }
            fun ok(r: FakeRoot.Run) { assertEquals("[${s.name}] $r", 0, r.exit); assertNotNull("[${s.name}] $r", r.reply.ok) }
            fun lay(mode: String) {
                ok(fr.run(RootScript.Verb.BEGIN, mode, profile.id, image.id, set.id, "4")); for ((n, b) in files) ok(fr.run(RootScript.Verb.RECEIVE, n, "${b.size}", Hashes.sha256(b), stdin = b)); ok(fr.run(RootScript.Verb.RECEIVE, "system.raw", "${raw.size}", Hashes.sha256(raw), stdin = raw))
                val t = InstalldTableFormat.write(fr.props.getValue("ro.build.fingerprint"), "/system/framework/framework.jar", Hashes.sha256(fr.frameworkJar), InstalldTableFormat.parseLegacy(Shipped.installdFixture.readText())).toByteArray(); ok(fr.run(RootScript.Verb.TABLE, "${t.size}", stdin = t))
                val e = SessionEnv.generate(profile).toByteArray(); ok(fr.run(RootScript.Verb.ENV, "${e.size}", stdin = e)); ok(fr.run(RootScript.Verb.FINISH, profile.id, image.id, set.id, "4"))
            }
            // (on a pretended phone the script stops after its last check, before anything starts)
            fun start() { val r = fr.run(RootScript.Verb.LAUNCH, "session", "4", "0123456789abcdef", "0", "1", "0", "0", "0"); assertTrue("[${s.name}] $r", r.reply.refused.orEmpty().contains("test root: every launch check passed")) }
            lay("new"); start(); val m = StageMarker.parse(File(fr.stage, StageMarker.FILE_NAME).readText())!!; assertEquals(listOf(profile.id, image.id, set.id), listOf(m.profileId, m.imageId, m.setId))
            // a newer version over it, with what the person has in astraOS
            File(fr.stage, "data/system").mkdirs(); File(fr.stage, "data/system/packages.xml").writeText("<package name=\"it.astraos.sysboard\"/>"); lay("keep"); start()
        }
    }
}
