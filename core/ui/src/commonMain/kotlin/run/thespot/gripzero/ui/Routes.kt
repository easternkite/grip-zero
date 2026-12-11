package run.thespot.gripzero.ui

import androidx.navigation3.runtime.NavKey
import kotlinx.serialization.Serializable
import org.koin.core.annotation.ComponentScan
import org.koin.core.annotation.Module

@Serializable
data object StageSelectRoute : NavKey

@Serializable
data class DrivingStageRoute(
    val stageId: String,
) : NavKey

@Module
@ComponentScan
class UiKoinModule
