pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "SysBoard"
include(":app", ":stubs", ":look", ":asks", ":finger", ":player")
