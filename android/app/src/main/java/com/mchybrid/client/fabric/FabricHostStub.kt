package com.mchybrid.client.fabric

import java.io.File

/**
 * Modular runtime boundary prepared for Phase 4 (Embedded OpenJDK + Fabric Loader 1.21.1).
 * Pre-creates the isolated game/mods/runtime directory hierarchy in app-private storage.
 */
class FabricHostStub {

    companion object {
        const val TARGET_MINECRAFT_VERSION = "1.21.1"
        const val MAPPINGS_NAMESPACE = "intermediary"
    }

    fun prepareRuntimeDirectory(appFilesDir: File): File {
        val instanceRoot = File(appFilesDir, "mc_1_21_1_fabric")
        File(instanceRoot, "mods").mkdirs()
        File(instanceRoot, "config").mkdirs()
        File(instanceRoot, "runtime").mkdirs()
        return instanceRoot
    }
}
