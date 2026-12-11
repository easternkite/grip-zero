package run.thespot.gripzero.desktop

import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import run.thespot.gripzero.App
import run.thespot.gripzero.startGripZeroApp

fun main() = application {
    val weft = startGripZeroApp()
    Window(
        onCloseRequest = ::exitApplication,
        title = "GRIP ZERO — 극한 노면 3D 주행 탈출",
        state = rememberWindowState(width = 1280.dp, height = 800.dp),
    ) {
        App(weft)
    }
}
