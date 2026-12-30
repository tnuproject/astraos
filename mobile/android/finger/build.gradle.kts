// A finger that is being learnt: Android says how it goes to a class of its own kind, which its public kit does not name. So this
// is compiled without the kit, against the names alone; only what is ours goes along.
plugins { `java-library` }
java { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
tasks.jar { exclude("android/**") }
