package run.thespot.gripzero

import org.koin.core.annotation.ComponentScan
import org.koin.core.annotation.Configuration
import org.koin.core.annotation.KoinApplication
import org.koin.core.annotation.Module
import org.koin.core.annotation.Single
import org.koin.core.context.startKoin
import org.koin.mp.KoinPlatformTools
import run.thespot.gripzero.engine.GripZeroGameWeftContribution
import run.thespot.gripzero.feature.drive.DriveKoinModule
import run.thespot.gripzero.feature.home.HomeKoinModule
import run.thespot.gripzero.network.NetworkKoinModule
import run.thespot.gripzero.ui.UiKoinModule
import run.thespot.weft.core.Weft
import run.thespot.weft.core.WeftConfig
import run.thespot.weft.core.WeftContribution
import run.thespot.weft.designsystem.montage.MontageDesignSystem
import run.thespot.weft.navigation.WeftNavController

@Module(
    includes = [
        NetworkKoinModule::class,
        UiKoinModule::class,
        HomeKoinModule::class,
        DriveKoinModule::class,
    ],
)
@ComponentScan
@Configuration
class AppWeftModule {
    @Single
    fun weft(contributions: List<WeftContribution>): Weft = Weft(contributions)

    @Single(binds = [WeftContribution::class])
    fun montageContribution(): GripZeroMontageContribution = GripZeroMontageContribution()

    @Single(binds = [WeftContribution::class])
    fun gameEngineContribution(): GripZeroGameWeftContribution = GripZeroGameWeftContribution()

    @Single
    fun navController(): WeftNavController = WeftNavController()
}

@KoinApplication
class AppKoinApplication

class GripZeroMontageContribution : WeftContribution {
    override fun install(config: WeftConfig) {
        config.install(MontageDesignSystem) {
            darkTheme = true
        }
    }
}

fun startGripZeroApp(): Weft {
    val existing = KoinPlatformTools.defaultContext().getOrNull()
    val koin = existing ?: startKoin {
        modules(AppWeftModule().module())
    }.koin
    return koin.get<Weft>()
}
