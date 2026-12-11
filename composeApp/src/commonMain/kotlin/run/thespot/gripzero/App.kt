package run.thespot.gripzero

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import run.thespot.weft.core.Weft
import run.thespot.weft.core.WeftApp
import run.thespot.weft.core.designsystem.WeftScaffold
import run.thespot.weft.core.designsystem.WeftText
import run.thespot.weft.core.designsystem.WeftThemeProvider

@Composable
fun App(
    weft: Weft,
    content: @Composable () -> Unit = { AppNavigation() },
) {
    WeftApp(weft) {
        WeftThemeProvider(isDarkTheme = true) {
            content()
        }
    }
}

@Preview
@Composable
private fun AppPreview() {
    App(Weft(listOf(GripZeroMontageContribution()))) {
        WeftScaffold { padding ->
            WeftText("GRIP ZERO", modifier = Modifier.padding(padding))
        }
    }
}
