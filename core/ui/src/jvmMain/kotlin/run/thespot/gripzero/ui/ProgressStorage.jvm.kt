package run.thespot.gripzero.ui

import java.io.File

private fun progressFile(): File {
    val home = System.getProperty("user.home").orEmpty()
    val dir = File(home, ".grip-zero")
    if (!dir.exists()) dir.mkdirs()
    return File(dir, "progress.json")
}

actual fun readPersistedProgressJson(): String? {
    val file = progressFile()
    return if (file.isFile) file.readText() else null
}

actual fun writePersistedProgressJson(json: String) {
    progressFile().writeText(json)
}
