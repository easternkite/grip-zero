package run.thespot.gripzero.engine

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.Serializable
import org.koin.core.annotation.Single
import run.thespot.gripzero.physics.DriverInput
import run.thespot.gripzero.physics.GearPosition
import run.thespot.gripzero.physics.HandlingState
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.physics.StageDefinition
import run.thespot.gripzero.physics.StageOutcome
import run.thespot.gripzero.physics.SurfaceType
import run.thespot.gripzero.physics.TransmissionMode
import run.thespot.gripzero.physics.TransmissionState
import run.thespot.gripzero.physics.VehiclePhysicsEngine
import run.thespot.gripzero.physics.VehicleSimulationState
import run.thespot.weft.core.Weft
import run.thespot.weft.core.WeftConfig
import run.thespot.weft.core.WeftContribution
import run.thespot.weft.core.game.WeftGameBridge
import run.thespot.weft.core.game.WeftGameController
import run.thespot.weft.core.game.WeftGameEngine
import run.thespot.weft.core.game.WeftGameMessage
import run.thespot.weft.core.game.WeftGamePlugin
import run.thespot.weft.core.game.WeftGameRenderer
import run.thespot.weft.core.game.WeftGameState
import kotlin.concurrent.Volatile

enum class CameraMode(val labelKo: String) {
    CHASE("3인칭 추격"),
    HOOD("보닛 뷰"),
}

@Serializable
data class GripZeroEngineConfig(
    var defaultStageId: String = "stage_1_ice_bridge",
    var defaultCameraMode: CameraMode = CameraMode.CHASE,
    var showPhysicsVectors: Boolean = true,
)

/** High-frequency HUD snapshot published by [GripZeroRuntime] without flooding controller messages. */
data class DrivingHudSnapshot(
    val stageId: String = "stage_1_ice_bridge",
    val speedKmh: Float = 0f,
    val rpm: Float = 900f,
    val gearLabel: String = "D1",
    val transmissionMode: TransmissionMode = TransmissionMode.AUTO,
    val selector: GearPosition = GearPosition.D,
    val surface: SurfaceType = SurfaceType.WET_ASPHALT,
    val handlingState: HandlingState = HandlingState.GRIP,
    val frontGripRatio: Float = 1f,
    val rearGripRatio: Float = 1f,
    val frontLocked: Boolean = false,
    val rearLocked: Boolean = false,
    val frontSpinning: Boolean = false,
    val rearSpinning: Boolean = false,
    val slipAngleDeg: Float = 0f,
    val steerDeg: Float = 0f,
    val progressFraction: Float = 0f,
    val remainingMeters: Float = 0f,
    val elapsedSec: Float = 0f,
    val grazeCount: Int = 0,
    val coachingTipKo: String = "",
    val cameraMode: CameraMode = CameraMode.CHASE,
    val outcome: StageOutcome = StageOutcome.Running,
) {
    companion object {
        fun from(sim: VehicleSimulationState, cameraMode: CameraMode): DrivingHudSnapshot = DrivingHudSnapshot(
            stageId = sim.stage.id,
            speedKmh = sim.speedKmh,
            rpm = sim.transmission.rpm,
            gearLabel = sim.transmission.displayLabel,
            transmissionMode = sim.transmission.mode,
            selector = sim.transmission.selector,
            surface = sim.currentSurface,
            handlingState = sim.handlingState,
            frontGripRatio = sim.frontGripRatio,
            rearGripRatio = sim.rearGripRatio,
            frontLocked = sim.frontLocked,
            rearLocked = sim.rearLocked,
            frontSpinning = sim.frontSpinning,
            rearSpinning = sim.rearSpinning,
            slipAngleDeg = sim.slipAngleDeg,
            steerDeg = (sim.steerAngleRad * 180f / kotlin.math.PI.toFloat()),
            progressFraction = sim.progressFraction,
            remainingMeters = (sim.stage.finishDistanceM - sim.sDistance).coerceAtLeast(0f),
            elapsedSec = sim.elapsedSec,
            grazeCount = sim.grazeCount,
            coachingTipKo = sim.activeCoachingTipKo,
            cameraMode = cameraMode,
            outcome = sim.outcome,
        )
    }
}

/**
 * Shared runtime state linking Compose HUD input controls and the 60Hz 3D physics/render loop.
 */
object GripZeroRuntime {
    @Volatile
    private var driverInput = DriverInput()

    @Volatile
    private var activePhysics: VehiclePhysicsEngine? = null

    @Volatile
    private var activeStage: StageDefinition = StageCatalog.stages.first()

    @Volatile
    private var cameraMode: CameraMode = CameraMode.CHASE

    @Volatile
    private var showVectors: Boolean = true

    private val _hudState = MutableStateFlow(DrivingHudSnapshot())
    val hudState: StateFlow<DrivingHudSnapshot> = _hudState.asStateFlow()

    private val _simulationState = MutableStateFlow(
        VehiclePhysicsEngine.createInitialState(StageCatalog.stages.first()),
    )
    internal val simulationState: StateFlow<VehicleSimulationState> = _simulationState.asStateFlow()

    fun setDriverInput(steer: Float, throttle: Float, brake: Float) {
        driverInput = DriverInput(
            steer = steer.coerceIn(-1f, 1f),
            throttle = throttle.coerceIn(0f, 1f),
            brake = brake.coerceIn(0f, 1f),
        )
    }

    fun currentInput(): DriverInput = driverInput

    fun shouldShowVectors(): Boolean = showVectors

    fun currentCameraMode(): CameraMode = cameraMode

    internal fun configure(config: GripZeroEngineConfig) {
        cameraMode = config.defaultCameraMode
        showVectors = config.showPhysicsVectors
        loadStage(config.defaultStageId)
    }

    fun loadStage(stageId: String) {
        val stage = StageCatalog.findById(stageId)
        activeStage = stage
        val engine = VehiclePhysicsEngine(stage)
        activePhysics = engine
        driverInput = DriverInput()
        val initial = engine.currentState()
        _simulationState.value = initial
        _hudState.value = DrivingHudSnapshot.from(initial, cameraMode)
    }

    fun restartStage() {
        loadStage(activeStage.id)
    }

    fun setTransmissionMode(mode: TransmissionMode) {
        val updated = activePhysics?.setTransmissionMode(mode) ?: return
        _simulationState.value = updated
        _hudState.value = DrivingHudSnapshot.from(updated, cameraMode)
    }

    fun selectGear(position: GearPosition) {
        val updated = activePhysics?.selectGear(position) ?: return
        _simulationState.value = updated
        _hudState.value = DrivingHudSnapshot.from(updated, cameraMode)
    }

    fun shiftUp() {
        val updated = activePhysics?.shiftUp() ?: return
        _simulationState.value = updated
        _hudState.value = DrivingHudSnapshot.from(updated, cameraMode)
    }

    fun shiftDown() {
        val updated = activePhysics?.shiftDown() ?: return
        _simulationState.value = updated
        _hudState.value = DrivingHudSnapshot.from(updated, cameraMode)
    }

    fun toggleCameraMode() {
        cameraMode = if (cameraMode == CameraMode.CHASE) CameraMode.HOOD else CameraMode.CHASE
        _hudState.value = DrivingHudSnapshot.from(_simulationState.value, cameraMode)
    }

    internal fun stepSimulation(dt: Float): VehicleSimulationState {
        val engine = activePhysics ?: VehiclePhysicsEngine(activeStage).also { activePhysics = it }
        val next = engine.step(driverInput, dt)
        _simulationState.value = next
        _hudState.value = DrivingHudSnapshot.from(next, cameraMode)
        return next
    }
}

/**
 * Weft game-engine plugin implementing the cross-platform 3D driving surface.
 */
object GripZeroGame : WeftGamePlugin<GripZeroEngineConfig>() {
    override val pluginName: String = "GripZero3D"

    override fun prepare(block: GripZeroEngineConfig.() -> Unit): WeftGameEngine {
        val config = GripZeroEngineConfig().apply(block)
        GripZeroRuntime.configure(config)
        return GripZeroGameEngine()
    }
}

class GripZeroGameEngine : WeftGameEngine {
    override val id: String = "grip-zero-3d"
    override val displayName: String = "GRIP ZERO 3D"

    override fun createController(): WeftGameController = WeftGameController(WeftGameState.Initializing)

    override val renderer: WeftGameRenderer = { controller, modifier ->
        GripZero3DViewport(controller = controller, modifier = modifier)
    }
}

@Single(binds = [WeftContribution::class])
class GripZeroGameWeftContribution : WeftContribution {
    override fun install(config: WeftConfig) {
        config.install(GripZeroGame)
    }
}

internal class GripZeroBridge(
    private val controller: WeftGameController,
    private val onPauseChanged: (Boolean) -> Unit,
) : WeftGameBridge {
    override fun send(message: WeftGameMessage) {
        when ("${message.target}/${message.method}") {
            "stage/load" -> GripZeroRuntime.loadStage(message.payload)
            "stage/restart" -> GripZeroRuntime.restartStage()
            "camera/toggle" -> GripZeroRuntime.toggleCameraMode()
            "gear/mode" -> when (message.payload.uppercase()) {
                "AUTO" -> GripZeroRuntime.setTransmissionMode(TransmissionMode.AUTO)
                "MANUAL" -> GripZeroRuntime.setTransmissionMode(TransmissionMode.MANUAL)
            }
            "gear/select" -> GearPosition.entries.firstOrNull { it.displayCode == message.payload }
                ?.let(GripZeroRuntime::selectGear)
            "gear/up" -> GripZeroRuntime.shiftUp()
            "gear/down" -> GripZeroRuntime.shiftDown()
        }
    }

    override fun pause() {
        onPauseChanged(true)
    }

    override fun resume() {
        onPauseChanged(false)
    }

    override fun dispose() {
        GripZeroRuntime.setDriverInput(0f, 0f, 0f)
    }
}

@Preview
@Composable
private fun GripZeroEnginePreview() {
    val sampleState = VehiclePhysicsEngine.createInitialState(StageCatalog.stages.first())
    Canvas(modifier = Modifier.fillMaxSize()) {
        draw3DDrivingFrame(
            sim = sampleState,
            cameraMode = CameraMode.CHASE,
            showVectors = true,
            weatherPhase = 0.25f,
        )
    }
}
