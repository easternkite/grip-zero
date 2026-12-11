package run.thespot.gripzero.feature.drive

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import run.thespot.gripzero.engine.CameraMode
import run.thespot.gripzero.engine.DrivingHudSnapshot
import run.thespot.gripzero.engine.GripZeroGameWeftContribution
import run.thespot.gripzero.engine.GripZeroRuntime
import run.thespot.gripzero.physics.GearPosition
import run.thespot.gripzero.physics.HandlingState
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.physics.StageDefinition
import run.thespot.gripzero.physics.StageOutcome
import run.thespot.gripzero.physics.SurfaceType
import run.thespot.gripzero.physics.TransmissionMode
import run.thespot.gripzero.ui.GripZeroIcons
import run.thespot.weft.core.Weft
import run.thespot.weft.core.WeftApp
import run.thespot.weft.core.designsystem.LocalWeftTheme
import run.thespot.weft.core.designsystem.WeftButton
import run.thespot.weft.core.designsystem.WeftButtonVariant
import run.thespot.weft.core.designsystem.WeftDialog
import run.thespot.weft.core.designsystem.WeftDivider
import run.thespot.weft.core.designsystem.WeftSurface
import run.thespot.weft.core.designsystem.WeftText
import run.thespot.weft.core.designsystem.WeftTextRole
import run.thespot.weft.core.designsystem.WeftThemeProvider
import run.thespot.weft.core.game.WeftGameController
import run.thespot.weft.core.game.WeftGameView
import run.thespot.weft.core.game.rememberWeftGameController
import run.thespot.weft.designsystem.montage.koin.MontageDesignSystemWeftContribution
import kotlin.math.roundToInt

@Composable
fun DrivingStageScreen(
    stageId: String,
    onNavigateStage: (String) -> Unit,
    onRecordClear: (stageId: String, stars: Int, timeSec: Float) -> Unit,
    onRecordFailure: (stageId: String) -> Unit,
    onExitToMenu: () -> Unit,
) {
    val stage = remember(stageId) { StageCatalog.findById(stageId) }
    val controller = rememberWeftGameController()
    val hud by GripZeroRuntime.hudState.collectAsState()

    var showBriefing by remember(stageId) { mutableStateOf(true) }
    var showPauseDialog by remember(stageId) { mutableStateOf(false) }

    LaunchedEffect(stageId) {
        controller.sendMessage("stage", "load", stageId)
        controller.pause()
        showBriefing = true
        showPauseDialog = false
    }

    LaunchedEffect(hud.outcome, stageId) {
        when (val outcome = hud.outcome) {
            is StageOutcome.Cleared -> onRecordClear(stageId, outcome.stars, outcome.elapsedSec)
            is StageOutcome.Failed -> onRecordFailure(stageId)
            StageOutcome.Running -> Unit
        }
    }

    DrivingStageContent(
        stage = stage,
        controller = controller,
        hud = hud,
        showBriefing = showBriefing,
        showPauseDialog = showPauseDialog,
        onDismissBriefing = {
            showBriefing = false
            controller.resume()
        },
        onOpenBriefing = {
            controller.pause()
            showBriefing = true
        },
        onTogglePause = {
            if (showPauseDialog) {
                showPauseDialog = false
                controller.resume()
            } else {
                controller.pause()
                showPauseDialog = true
            }
        },
        onRestart = {
            showPauseDialog = false
            showBriefing = false
            controller.sendMessage("stage", "restart", stageId)
            controller.resume()
        },
        onNextStage = { nextId ->
            onNavigateStage(nextId)
        },
        onExitToMenu = onExitToMenu,
    )
}

@Composable
fun DrivingStageContent(
    stage: StageDefinition,
    controller: WeftGameController,
    hud: DrivingHudSnapshot,
    showBriefing: Boolean,
    showPauseDialog: Boolean,
    onDismissBriefing: () -> Unit,
    onOpenBriefing: () -> Unit,
    onTogglePause: () -> Unit,
    onRestart: () -> Unit,
    onNextStage: (String) -> Unit,
    onExitToMenu: () -> Unit,
) {
    var touchSteer by remember { mutableFloatStateOf(0f) }
    var touchThrottle by remember { mutableFloatStateOf(0f) }
    var touchBrake by remember { mutableFloatStateOf(0f) }

    var keyLeft by remember { mutableStateOf(false) }
    var keyRight by remember { mutableStateOf(false) }
    var keyThrottle by remember { mutableStateOf(false) }
    var keyBrake by remember { mutableStateOf(false) }

    val focusRequester = remember { FocusRequester() }
    LaunchedEffect(showBriefing, showPauseDialog) {
        if (!showBriefing && !showPauseDialog) {
            runCatching { focusRequester.requestFocus() }.let {}
        }
    }

    val combinedSteer = remember(touchSteer, keyLeft, keyRight) {
        val keyDir = (if (keyRight) 0.85f else 0f) - (if (keyLeft) 0.85f else 0f)
        if (keyDir != 0f) keyDir else touchSteer
    }
    val combinedThrottle = if (keyThrottle) 1f else touchThrottle
    val combinedBrake = if (keyBrake) 1f else touchBrake

    LaunchedEffect(combinedSteer, combinedThrottle, combinedBrake) {
        GripZeroRuntime.setDriverInput(
            steer = combinedSteer,
            throttle = combinedThrottle,
            brake = combinedBrake,
        )
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .focusRequester(focusRequester)
            .focusable()
            .onPreviewKeyEvent { event ->
                val isDown = event.type == KeyEventType.KeyDown
                val isUp = event.type == KeyEventType.KeyUp
                if (!isDown && !isUp) return@onPreviewKeyEvent false

                when (event.key) {
                    Key.A, Key.DirectionLeft -> { keyLeft = isDown; true }
                    Key.D, Key.DirectionRight -> { keyRight = isDown; true }
                    Key.W, Key.DirectionUp -> { keyThrottle = isDown; true }
                    Key.S, Key.DirectionDown, Key.Spacebar -> { keyBrake = isDown; true }
                    Key.Q, Key.Z -> {
                        if (isDown) controller.sendMessage("gear", "down")
                        true
                    }
                    Key.E, Key.X -> {
                        if (isDown) controller.sendMessage("gear", "up")
                        true
                    }
                    Key.M -> {
                        if (isDown) {
                            val next = if (hud.transmissionMode == TransmissionMode.AUTO) "MANUAL" else "AUTO"
                            controller.sendMessage("gear", "mode", next)
                        }
                        true
                    }
                    Key.N -> {
                        if (isDown) controller.sendMessage("gear", "select", GearPosition.N.displayCode)
                        true
                    }
                    Key.C -> {
                        if (isDown) controller.sendMessage("camera", "toggle")
                        true
                    }
                    Key.R -> {
                        if (isDown) onRestart()
                        true
                    }
                    Key.Escape -> {
                        if (isDown) onTogglePause()
                        true
                    }
                    else -> false
                }
            },
    ) {
        WeftGameView(
            controller = controller,
            modifier = Modifier.fillMaxSize(),
        ) {
            DrivingHudOverlay(
                stage = stage,
                hud = hud,
                combinedSteer = combinedSteer,
                combinedBrake = combinedBrake,
                combinedThrottle = combinedThrottle,
                onSteerChange = { touchSteer = it },
                onBrakeChange = { touchBrake = it },
                onThrottleChange = { touchThrottle = it },
                onModeChange = { mode -> controller.sendMessage("gear", "mode", mode.name) },
                onSelectGear = { pos -> controller.sendMessage("gear", "select", pos.displayCode) },
                onShiftUp = { controller.sendMessage("gear", "up") },
                onShiftDown = { controller.sendMessage("gear", "down") },
                onToggleCamera = { controller.sendMessage("camera", "toggle") },
                onOpenBriefing = onOpenBriefing,
                onPauseClick = onTogglePause,
                onRestartClick = onRestart,
            )
        }

        // Pre-stage Briefing Dialog.
        WeftDialog(
            visible = showBriefing && hud.outcome == StageOutcome.Running,
            onDismissRequest = onDismissBriefing,
            title = "STAGE ${stage.number} · ${stage.titleKo}",
            confirmButton = {
                WeftButton(
                    text = "주행 시작",
                    onClick = onDismissBriefing,
                    variant = WeftButtonVariant.Primary,
                )
            },
            dismissButton = {
                WeftButton(
                    text = "목록",
                    onClick = onExitToMenu,
                    variant = WeftButtonVariant.Text,
                )
            },
        ) {
            BriefingDialogBody(stage = stage)
        }

        // Pause Dialog.
        WeftDialog(
            visible = showPauseDialog && hud.outcome == StageOutcome.Running,
            onDismissRequest = onTogglePause,
            title = "일시정지",
            text = "${stage.titleKo} (${stage.vehicle.nameKo})",
            confirmButton = {
                WeftButton(
                    text = "계속 주행",
                    onClick = onTogglePause,
                    variant = WeftButtonVariant.Primary,
                )
            },
            dismissButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(LocalWeftTheme.current.spacing.sm)) {
                    WeftButton(
                        text = "다시 도전",
                        onClick = onRestart,
                        variant = WeftButtonVariant.Secondary,
                    )
                    WeftButton(
                        text = "나가기",
                        onClick = onExitToMenu,
                        variant = WeftButtonVariant.Text,
                    )
                }
            },
        )

        // Stage Clear / Accident Result Dialog.
        val outcome = hud.outcome
        val nextStage = remember(stage.id) { StageCatalog.nextAfter(stage.id) }
        WeftDialog(
            visible = outcome != StageOutcome.Running,
            onDismissRequest = onRestart,
            title = when (outcome) {
                is StageOutcome.Cleared -> "탈출 성공! (★ ${outcome.stars}/3)"
                is StageOutcome.Failed -> "사고 발생 · ${outcome.reason.titleKo}"
                StageOutcome.Running -> ""
            },
            confirmButton = {
                if (outcome is StageOutcome.Cleared && nextStage != null) {
                    WeftButton(
                        text = "다음 스테이지",
                        onClick = { onNextStage(nextStage.id) },
                        variant = WeftButtonVariant.Primary,
                    )
                } else {
                    WeftButton(
                        text = "다시 도전",
                        onClick = onRestart,
                        variant = WeftButtonVariant.Primary,
                    )
                }
            },
            dismissButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(LocalWeftTheme.current.spacing.sm)) {
                    if (outcome is StageOutcome.Cleared && nextStage != null) {
                        WeftButton(
                            text = "재도전",
                            onClick = onRestart,
                            variant = WeftButtonVariant.Secondary,
                        )
                    }
                    WeftButton(
                        text = "스테이지 목록",
                        onClick = onExitToMenu,
                        variant = WeftButtonVariant.Text,
                    )
                }
            },
        ) {
            ResultDialogBody(stage = stage, outcome = outcome)
        }
    }
}

@Composable
fun DrivingHudOverlay(
    stage: StageDefinition,
    hud: DrivingHudSnapshot,
    combinedSteer: Float,
    combinedBrake: Float,
    combinedThrottle: Float,
    onSteerChange: (Float) -> Unit,
    onBrakeChange: (Float) -> Unit,
    onThrottleChange: (Float) -> Unit,
    onModeChange: (TransmissionMode) -> Unit,
    onSelectGear: (GearPosition) -> Unit,
    onShiftUp: () -> Unit,
    onShiftDown: () -> Unit,
    onToggleCamera: () -> Unit,
    onOpenBriefing: () -> Unit,
    onPauseClick: () -> Unit,
    onRestartClick: () -> Unit,
) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors
    val shapes = theme.shapes

    Box(modifier = Modifier.fillMaxSize()) {
        // Top Safe-Area Telemetry Strip.
        Column(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(horizontal = spacing.md, vertical = spacing.sm),
            verticalArrangement = Arrangement.spacedBy(spacing.xs),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(spacing.xs),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    HudIconChip(
                        icon = GripZeroIcons.Pause,
                        contentDescription = "일시정지",
                        onClick = onPauseClick,
                    )
                    HudIconChip(
                        icon = GripZeroIcons.Restart,
                        contentDescription = "재시작",
                        onClick = onRestartClick,
                    )
                    HudIconChip(
                        icon = GripZeroIcons.Info,
                        contentDescription = "브리핑",
                        onClick = onOpenBriefing,
                    )
                }

                // Speed & Timer Center Pill.
                WeftSurface(
                    color = colors.surface.copy(alpha = 0.88f),
                    shape = shapes.large,
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = spacing.md, vertical = spacing.xs),
                        horizontalArrangement = Arrangement.spacedBy(spacing.md),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            WeftText(
                                text = "${hud.speedKmh.roundToInt()} km/h",
                                role = WeftTextRole.Amount,
                                color = colors.onSurface,
                            )
                            WeftText(
                                text = "${stage.vehicle.drivetrain.shortCode} · ${hud.surface.labelKo}",
                                role = WeftTextRole.Caption,
                                color = if (hud.surface == SurfaceType.BLACK_ICE) colors.primary else colors.onSurfaceVariant,
                            )
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            WeftText(
                                text = formatTelemetrySec(hud.elapsedSec),
                                role = WeftTextRole.Amount,
                                color = colors.onSurface,
                            )
                            WeftText(
                                text = "탈출까지 ${hud.remainingMeters.roundToInt()}m",
                                role = WeftTextRole.Caption,
                                color = colors.onSurfaceVariant,
                            )
                        }
                    }
                }

                HudIconChip(
                    icon = GripZeroIcons.Camera,
                    contentDescription = hud.cameraMode.labelKo,
                    onClick = onToggleCamera,
                )
            }

            // Progress bar & Front/Rear grip indicator + Handling State Pill.
            WeftSurface(
                color = colors.surface.copy(alpha = 0.82f),
                shape = shapes.medium,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(horizontal = spacing.md, vertical = spacing.xs),
                    verticalArrangement = Arrangement.spacedBy(spacing.xs),
                ) {
                    val trackColor = colors.surfaceVariant
                    val progressColor = colors.success
                    Canvas(modifier = Modifier.fillMaxWidth().height(5.dp)) {
                        drawRect(color = trackColor)
                        drawRect(
                            color = progressColor,
                            size = Size(size.width * hud.progressFraction.coerceIn(0f, 1f), size.height),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        WeftSurface(
                            color = if (hud.handlingState.isHazard) colors.error else colors.surfaceVariant,
                            shape = shapes.small,
                        ) {
                            WeftText(
                                text = hud.handlingState.labelKo,
                                role = WeftTextRole.Caption,
                                color = if (hud.handlingState.isHazard) colors.onError else colors.onSurface,
                                modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.xxs),
                            )
                        }
                        WeftText(
                            text = "F ${(hud.frontGripRatio * 100).roundToInt()}% · R ${(hud.rearGripRatio * 100).roundToInt()}% · 슬립 ${hud.slipAngleDeg.roundToInt()}°",
                            role = WeftTextRole.Caption,
                            color = colors.onSurfaceVariant,
                        )
                    }
                }
            }

            // Live Coaching Banner.
            if (hud.coachingTipKo.isNotBlank()) {
                WeftSurface(
                    color = if (hud.handlingState.isHazard) {
                        colors.error.copy(alpha = 0.90f)
                    } else {
                        colors.surface.copy(alpha = 0.78f)
                    },
                    shape = shapes.medium,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    WeftText(
                        text = hud.coachingTipKo,
                        role = WeftTextRole.Caption,
                        color = if (hud.handlingState.isHazard) colors.onError else colors.onSurface,
                        modifier = Modifier.padding(horizontal = spacing.md, vertical = spacing.xs),
                        maxLines = 2,
                    )
                }
            }
        }

        // Bottom Multi-Touch Cockpit Controls.
        Row(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = spacing.md, vertical = spacing.sm),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Bottom,
        ) {
            SteeringWheelControl(
                steerNormalized = combinedSteer,
                steerDeg = hud.steerDeg,
                handlingState = hud.handlingState,
                slipAngleDeg = hud.slipAngleDeg,
                onSteerChange = onSteerChange,
            )

            TransmissionConsole(
                mode = hud.transmissionMode,
                selector = hud.selector,
                gearLabel = hud.gearLabel,
                rpm = hud.rpm,
                onModeChange = onModeChange,
                onSelectGear = onSelectGear,
                onShiftUp = onShiftUp,
                onShiftDown = onShiftDown,
            )

            PedalRack(
                brakePressure = combinedBrake,
                throttlePressure = combinedThrottle,
                wheelLocked = hud.frontLocked || hud.rearLocked,
                wheelSpinning = hud.frontSpinning || hud.rearSpinning,
                onBrakeChange = onBrakeChange,
                onThrottleChange = onThrottleChange,
            )
        }
    }
}

@Composable
private fun HudIconChip(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
) {
    val theme = LocalWeftTheme.current
    WeftSurface(
        color = theme.colors.surface.copy(alpha = 0.88f),
        shape = theme.shapes.medium,
        modifier = Modifier.clickable(onClick = onClick),
    ) {
        Image(
            imageVector = icon,
            contentDescription = contentDescription,
            modifier = Modifier
                .padding(theme.spacing.sm)
                .size(20.dp),
            colorFilter = ColorFilter.tint(theme.colors.onSurface),
        )
    }
}

@Composable
private fun BriefingDialogBody(stage: StageDefinition) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors

    Column(verticalArrangement = Arrangement.spacedBy(spacing.sm)) {
        WeftSurface(color = colors.surfaceVariant, shape = theme.shapes.medium) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(spacing.md),
                verticalArrangement = Arrangement.spacedBy(spacing.xs),
            ) {
                WeftText(
                    text = "탑승 차량: ${stage.vehicle.nameKo} · ${stage.hazardTagKo}",
                    role = WeftTextRole.Label,
                    color = colors.primary,
                )
                WeftText(
                    text = "진입 속도 ${stage.initialSpeedKmh.roundToInt()} km/h · 탈출 거리 ${stage.finishDistanceM.roundToInt()}m",
                    role = WeftTextRole.Caption,
                    color = colors.onSurfaceVariant,
                )
            }
        }
        WeftText(text = stage.briefingKo, role = WeftTextRole.Body, color = colors.onSurface)
        WeftDivider()
        WeftText(
            text = "핵심 공략: ${stage.recommendedTechniqueKo}",
            role = WeftTextRole.Label,
            color = colors.success,
        )
    }
}

@Composable
private fun ResultDialogBody(stage: StageDefinition, outcome: StageOutcome) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors

    when (outcome) {
        is StageOutcome.Cleared -> {
            Column(verticalArrangement = Arrangement.spacedBy(spacing.sm)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    for (i in 1..3) {
                        Image(
                            imageVector = GripZeroIcons.StarFilled,
                            contentDescription = "별 $i",
                            modifier = Modifier.padding(horizontal = spacing.xs).size(32.dp),
                            colorFilter = ColorFilter.tint(
                                if (i <= outcome.stars) colors.primary else colors.disabledContainer,
                            ),
                        )
                    }
                }
                WeftSurface(color = colors.surfaceVariant, shape = theme.shapes.medium) {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(spacing.md),
                        verticalArrangement = Arrangement.spacedBy(spacing.xs),
                    ) {
                        WeftText(
                            text = "탈출 시간: ${formatTelemetrySec(outcome.elapsedSec)} (별3 목표 ${formatTelemetrySec(stage.targetTime3StarSec)})",
                            role = WeftTextRole.Amount,
                        )
                        WeftText(
                            text = "최대 슬립각 ${outcome.peakSlipDeg.roundToInt()}° · 잠김/스핀 ${formatTelemetrySec(outcome.lockupSec)} · 접촉 ${outcome.grazeCount}회",
                            role = WeftTextRole.Caption,
                            color = colors.onSurfaceVariant,
                        )
                    }
                }
                WeftText(text = outcome.diagnosisKo, role = WeftTextRole.Body, color = colors.onSurface)
            }
        }
        is StageOutcome.Failed -> {
            Column(verticalArrangement = Arrangement.spacedBy(spacing.sm)) {
                WeftSurface(color = colors.error.copy(alpha = 0.2f), shape = theme.shapes.medium) {
                    WeftText(
                        text = "${outcome.reason.titleKo} (${formatTelemetrySec(outcome.elapsedSec)})",
                        role = WeftTextRole.Label,
                        color = colors.error,
                        modifier = Modifier.fillMaxWidth().padding(spacing.md),
                    )
                }
                WeftText(text = outcome.diagnosisKo, role = WeftTextRole.Body, color = colors.onSurface)
            }
        }
        StageOutcome.Running -> Unit
    }
}

private fun formatTelemetrySec(sec: Float): String {
    val tenths = (sec * 10f + 0.5f).toInt()
    return "${tenths / 10}.${tenths % 10}s"
}

@Preview
@Composable
private fun DrivingStageScreenPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            DrivingStageScreen(
                stageId = StageCatalog.stages.first().id,
                onNavigateStage = {},
                onRecordClear = { _, _, _ -> },
                onRecordFailure = {},
                onExitToMenu = {},
            )
        }
    }
}

@Preview
@Composable
private fun DrivingStageContentPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            val controller = rememberWeftGameController()
            DrivingStageContent(
                stage = StageCatalog.stages.first(),
                controller = controller,
                hud = DrivingHudSnapshot(
                    speedKmh = 68f,
                    gearLabel = "N",
                    selector = GearPosition.N,
                    surface = SurfaceType.BLACK_ICE,
                    handlingState = HandlingState.COAST_NEUTRAL,
                    progressFraction = 0.42f,
                    remainingMeters = 138f,
                    elapsedSec = 6.4f,
                    coachingTipKo = "중립(N) 상태 — 조향 그립 100% 확보!",
                ),
                showBriefing = false,
                showPauseDialog = false,
                onDismissBriefing = {},
                onOpenBriefing = {},
                onTogglePause = {},
                onRestart = {},
                onNextStage = {},
                onExitToMenu = {},
            )
        }
    }
}

@Preview
@Composable
private fun DrivingHudOverlayPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            DrivingHudOverlay(
                stage = StageCatalog.stages.first(),
                hud = DrivingHudSnapshot(speedKmh = 72f, gearLabel = "M2", transmissionMode = TransmissionMode.MANUAL),
                combinedSteer = -0.3f,
                combinedBrake = 0.4f,
                combinedThrottle = 0f,
                onSteerChange = {},
                onBrakeChange = {},
                onThrottleChange = {},
                onModeChange = {},
                onSelectGear = {},
                onShiftUp = {},
                onShiftDown = {},
                onToggleCamera = {},
                onOpenBriefing = {},
                onPauseClick = {},
                onRestartClick = {},
            )
        }
    }
}

@Preview
@Composable
private fun HudIconChipPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            HudIconChip(icon = GripZeroIcons.Pause, contentDescription = "일시정지", onClick = {})
        }
    }
}

@Preview
@Composable
private fun BriefingDialogBodyPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            BriefingDialogBody(stage = StageCatalog.stages.first())
        }
    }
}

@Preview
@Composable
private fun ResultDialogBodyPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            ResultDialogBody(
                stage = StageCatalog.stages.first(),
                outcome = StageOutcome.Cleared(
                    stars = 3,
                    elapsedSec = 13.4f,
                    peakSlipDeg = 12f,
                    lockupSec = 0.2f,
                    grazeCount = 0,
                    diagnosisKo = "완벽한 탈출!",
                ),
            )
        }
    }
}
