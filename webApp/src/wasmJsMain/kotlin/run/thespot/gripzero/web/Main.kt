package run.thespot.gripzero.web

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.window.ComposeViewport
import run.thespot.gripzero.App
import run.thespot.gripzero.startGripZeroApp

@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    val weft = startGripZeroApp()
    ComposeViewport(viewportContainerId = "compose-root") {
        App(weft)
    }
}
