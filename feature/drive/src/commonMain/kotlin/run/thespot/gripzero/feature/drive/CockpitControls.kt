package run.thespot.gripzero.feature.drive

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import run.thespot.gripzero.engine.GripZeroGameWeftContribution
import run.thespot.gripzero.physics.GearPosition
import run.thespot.gripzero.physics.HandlingState
import run.thespot.gripzero.physics.TransmissionMode
import run.thespot.weft.core.Weft
import run.thespot.weft.core.WeftApp
import run.thespot.weft.core.designsystem.LocalWeftTheme
import run.thespot.weft.core.designsystem.WeftSurface
import run.thespot.weft.core.designsystem.WeftText
import run.thespot.weft.core.designsystem.WeftTextRole
import run.thespot.weft.core.designsystem.WeftThemeProvider
import run.thespot.weft.designsystem.montage.koin.MontageDesignSystemWeftContribution
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

@Composable
fun SteeringWheelControl(
    steerNormalized: Float,
    steerDeg: Float,
    handlingState: HandlingState,
    slipAngleDeg: Float,
    onSteerChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val theme = LocalWeftTheme.current
    val colors = theme.colors
    val spacing = theme.spacing
    val shapes = theme.shapes

    val counterCueText = when {
        handlingState == HandlingState.OVERSTEER && slipAngleDeg < -4f -> "◀ 카운터"
        handlingState == HandlingState.OVERSTEER && slipAngleDeg > 4f -> "카운터 ▶"
        else -> null
    }

    WeftSurface(
        color = colors.surface.copy(alpha = 0.88f),
        shape = shapes.large,
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.padding(spacing.sm),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(spacing.xs),
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(spacing.xs),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WeftText(
                    text = "${steerDeg.roundToInt()}°",
                    role = WeftTextRole.Amount,
                    color = if (counterCueText != null) colors.error else colors.onSurface,
                )
                if (counterCueText != null) {
                    WeftText(
                        text = counterCueText,
                        role = WeftTextRole.Caption,
                        color = colors.error,
                    )
                }
            }

            Box(
                modifier = Modifier
                    .size(118.dp)
                    .pointerInput(Unit) {
                        awaitPointerEventScope {
                            while (true) {
                                val event = awaitPointerEvent(PointerEventPass.Main)
                                val active = event.changes.firstOrNull { it.pressed }
                                if (active != null) {
                                    active.consume()
                                    val centerX = size.width * 0.5f
                                    val dx = active.position.x - centerX
                                    val normalized = (dx / (size.width * 0.44f)).coerceIn(-1f, 1f)
                                    onSteerChange(normalized)
                                } else {
                                    onSteerChange(0f)
                                }
                            }
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                val wheelAngleRad = steerNormalized * (120f * PI / 180.0).toFloat()
                val rimColor = colors.onSurface
                val spokeColor = colors.onSurfaceVariant
                val markerColor = if (handlingState.isHazard) colors.error else colors.primary
                val bgRing = colors.surfaceVariant

                Canvas(modifier = Modifier.fillMaxSize()) {
                    val radius = size.minDimension * 0.41f
                    val center = Offset(size.width * 0.5f, size.height * 0.5f)
                    val strokeW = radius * 0.19f

                    // Subtle backdrop disc.
                    drawCircle(color = bgRing.copy(alpha = 0.65f), radius = radius + strokeW * 0.4f, center = center)

                    // Outer steering wheel rim.
                    drawCircle(
                        color = rimColor,
                        radius = radius,
                        center = center,
                        style = Stroke(width = strokeW),
                    )

                    // Three spokes rotated by wheelAngleRad.
                    val spokeAngles = listOf(0f, 2.2f, -2.2f)
                    for (baseAngle in spokeAngles) {
                        val a = baseAngle + wheelAngleRad - (PI / 2.0).toFloat()
                        val end = Offset(
                            x = center.x + cos(a) * (radius - strokeW * 0.2f),
                            y = center.y + sin(a) * (radius - strokeW * 0.2f),
                        )
                        drawLine(
                            color = if (baseAngle == 0f) markerColor else spokeColor,
                            start = center,
                            end = end,
                            strokeWidth = strokeW * 0.68f,
                            cap = StrokeCap.Round,
                        )
                    }

                    // Top 12-o'clock center marker stripe on the rim.
                    val topAngle = wheelAngleRad - (PI / 2.0).toFloat()
                    val markerInner = Offset(
                        x = center.x + cos(topAngle) * (radius - strokeW * 0.52f),
                        y = center.y + sin(topAngle) * (radius - strokeW * 0.52f),
                    )
                    val markerOuter = Offset(
                        x = center.x + cos(topAngle) * (radius + strokeW * 0.52f),
                        y = center.y + sin(topAngle) * (radius + strokeW * 0.52f),
                    )
                    drawLine(
                        color = markerColor,
                        start = markerInner,
                        end = markerOuter,
                        strokeWidth = strokeW * 0.72f,
                        cap = StrokeCap.Butt,
                    )

                    // Center horn hub.
                    drawCircle(color = markerColor, radius = radius * 0.22f, center = center)
                }
            }

            WeftText(
                text = "스티어링 휠 (좌/우 드래그)",
                role = WeftTextRole.Caption,
                color = colors.onSurfaceVariant,
            )
        }
    }
}

@Composable
fun TransmissionConsole(
    mode: TransmissionMode,
    selector: GearPosition,
    gearLabel: String,
    rpm: Float,
    onModeChange: (TransmissionMode) -> Unit,
    onSelectGear: (GearPosition) -> Unit,
    onShiftUp: () -> Unit,
    onShiftDown: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val theme = LocalWeftTheme.current
    val colors = theme.colors
    val spacing = theme.spacing
    val shapes = theme.shapes

    WeftSurface(
        color = colors.surface.copy(alpha = 0.88f),
        shape = shapes.large,
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.padding(spacing.sm),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(spacing.xs),
        ) {
            // AUTO / MANUAL toggle bar.
            Row(
                horizontalArrangement = Arrangement.spacedBy(spacing.xs),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GearModeButton(
                    label = "AUTO",
                    selected = mode == TransmissionMode.AUTO,
                    onClick = { onModeChange(TransmissionMode.AUTO) },
                )
                GearModeButton(
                    label = "MANUAL",
                    selected = mode == TransmissionMode.MANUAL,
                    onClick = { onModeChange(TransmissionMode.MANUAL) },
                )
            }

            // Live Gear + RPM readout.
            Row(
                horizontalArrangement = Arrangement.spacedBy(spacing.sm),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WeftText(
                    text = gearLabel,
                    role = WeftTextRole.Headline,
                    color = if (selector == GearPosition.N) colors.success else colors.primary,
                )
                Column(verticalArrangement = Arrangement.spacedBy(spacing.xxs)) {
                    val rpmNorm = ((rpm - 800f) / 6400f).coerceIn(0f, 1f)
                    val rpmBarColor = if (rpm > 6000f) colors.error else colors.primary
                    val rpmTrackColor = colors.surfaceVariant
                    Canvas(modifier = Modifier.width(64.dp).height(8.dp)) {
                        drawRect(color = rpmTrackColor)
                        drawRect(color = rpmBarColor, size = Size(size.width * rpmNorm, size.height))
                    }
                    WeftText(
                        text = "${rpm.roundToInt()} RPM",
                        role = WeftTextRole.Caption,
                        color = colors.onSurfaceVariant,
                    )
                }
            }

            // Shifter controls.
            Row(
                horizontalArrangement = Arrangement.spacedBy(spacing.xs),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (mode == TransmissionMode.AUTO) {
                    listOf(GearPosition.R, GearPosition.N, GearPosition.D).forEach { pos ->
                        val active = selector == pos
                        WeftSurface(
                            color = when {
                                active && pos == GearPosition.N -> colors.success
                                active -> colors.primary
                                else -> colors.surfaceVariant
                            },
                            shape = shapes.medium,
                            modifier = Modifier.clickable { onSelectGear(pos) },
                        ) {
                            WeftText(
                                text = pos.displayCode,
                                role = WeftTextRole.Label,
                                color = if (active) colors.onPrimary else colors.onSurface,
                                modifier = Modifier.padding(horizontal = spacing.md, vertical = spacing.sm),
                            )
                        }
                    }
                } else {
                    // Manual: [-] downshift (engine brake), [N] neutral, [+] upshift.
                    WeftSurface(
                        color = colors.secondary,
                        shape = shapes.medium,
                        modifier = Modifier.clickable { onShiftDown() },
                    ) {
                        WeftText(
                            text = "- 저단",
                            role = WeftTextRole.Label,
                            color = colors.onSecondary,
                            modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.sm),
                        )
                    }
                    val nActive = selector == GearPosition.N
                    WeftSurface(
                        color = if (nActive) colors.success else colors.surfaceVariant,
                        shape = shapes.medium,
                        modifier = Modifier.clickable { onSelectGear(GearPosition.N) },
                    ) {
                        WeftText(
                            text = "N",
                            role = WeftTextRole.Label,
                            color = if (nActive) colors.onSuccess else colors.onSurface,
                            modifier = Modifier.padding(horizontal = spacing.md, vertical = spacing.sm),
                        )
                    }
                    WeftSurface(
                        color = colors.primary,
                        shape = shapes.medium,
                        modifier = Modifier.clickable { onShiftUp() },
                    ) {
                        WeftText(
                            text = "+ 고단",
                            role = WeftTextRole.Label,
                            color = colors.onPrimary,
                            modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.sm),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun GearModeButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val theme = LocalWeftTheme.current
    WeftSurface(
        color = if (selected) theme.colors.primary else theme.colors.surfaceVariant,
        shape = theme.shapes.small,
        modifier = Modifier.clickable(onClick = onClick),
    ) {
        WeftText(
            text = label,
            role = WeftTextRole.Caption,
            color = if (selected) theme.colors.onPrimary else theme.colors.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = theme.spacing.sm, vertical = theme.spacing.xs),
        )
    }
}

@Composable
fun PedalRack(
    brakePressure: Float,
    throttlePressure: Float,
    wheelLocked: Boolean,
    wheelSpinning: Boolean,
    onBrakeChange: (Float) -> Unit,
    onThrottleChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val theme = LocalWeftTheme.current
    val colors = theme.colors
    val spacing = theme.spacing
    val shapes = theme.shapes

    WeftSurface(
        color = colors.surface.copy(alpha = 0.88f),
        shape = shapes.large,
        modifier = modifier,
    ) {
        Row(
            modifier = Modifier.padding(spacing.sm),
            horizontalArrangement = Arrangement.spacedBy(spacing.sm),
            verticalAlignment = Alignment.Bottom,
        ) {
            PedalPad(
                label = if (wheelLocked) "LOCK!" else "브레이크",
                pressure = brakePressure,
                activeColor = colors.error,
                warning = wheelLocked,
                onPressureChange = onBrakeChange,
                modifier = Modifier.width(66.dp).height(132.dp),
            )
            PedalPad(
                label = if (wheelSpinning) "SPIN!" else "악셀",
                pressure = throttlePressure,
                activeColor = colors.success,
                warning = wheelSpinning,
                onPressureChange = onThrottleChange,
                modifier = Modifier.width(66.dp).height(146.dp),
            )
        }
    }
}

@Composable
private fun PedalPad(
    label: String,
    pressure: Float,
    activeColor: Color,
    warning: Boolean,
    onPressureChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val theme = LocalWeftTheme.current
    val colors = theme.colors
    val shapes = theme.shapes

    WeftSurface(
        color = if (warning) colors.error.copy(alpha = 0.35f) else colors.surfaceVariant,
        shape = shapes.medium,
        modifier = modifier.pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Main)
                    val active = event.changes.firstOrNull { it.pressed }
                    if (active != null) {
                        active.consume()
                        // Top of pedal = 0.35, bottom of pedal = 1.0 for progressive control.
                        val normY = (active.position.y / size.height.toFloat()).coerceIn(0f, 1f)
                        val level = (0.35f + normY * 0.65f).coerceIn(0f, 1f)
                        onPressureChange(level)
                    } else {
                        onPressureChange(0f)
                    }
                }
            }
        },
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            // Vertical fill bar showing live pedal force.
            val fillFrac = pressure.coerceIn(0f, 1f)
            Canvas(modifier = Modifier.fillMaxSize()) {
                if (fillFrac > 0.01f) {
                    val h = size.height * fillFrac
                    drawRect(
                        color = activeColor.copy(alpha = 0.72f),
                        topLeft = Offset(0f, size.height - h),
                        size = Size(size.width, h),
                    )
                }
                // Tread grooves.
                val grooveColor = colors.outline
                for (row in 1..4) {
                    val y = size.height * row / 5.5f
                    drawLine(
                        color = grooveColor,
                        start = Offset(size.width * 0.18f, y),
                        end = Offset(size.width * 0.82f, y),
                        strokeWidth = 2f,
                    )
                }
            }
            WeftText(
                text = label,
                role = WeftTextRole.Label,
                color = if (warning || fillFrac > 0.4f) colors.onPrimary else colors.onSurface,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = theme.spacing.sm),
            )
        }
    }
}

@Preview
@Composable
private fun SteeringWheelControlPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            SteeringWheelControl(
                steerNormalized = -0.35f,
                steerDeg = -12f,
                handlingState = HandlingState.OVERSTEER,
                slipAngleDeg = -14f,
                onSteerChange = {},
            )
        }
    }
}

@Preview
@Composable
private fun TransmissionConsolePreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            TransmissionConsole(
                mode = TransmissionMode.MANUAL,
                selector = GearPosition.M2,
                gearLabel = "M2",
                rpm = 4250f,
                onModeChange = {},
                onSelectGear = {},
                onShiftUp = {},
                onShiftDown = {},
            )
        }
    }
}

@Preview
@Composable
private fun PedalRackPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            PedalRack(
                brakePressure = 0.65f,
                throttlePressure = 0.25f,
                wheelLocked = true,
                wheelSpinning = false,
                onBrakeChange = {},
                onThrottleChange = {},
            )
        }
    }
}

@Preview
@Composable
private fun GearModeButtonPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            GearModeButton(label = "MANUAL", selected = true, onClick = {})
        }
    }
}

@Preview
@Composable
private fun PedalPadPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution(), GripZeroGameWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            PedalPad(
                label = "브레이크",
                pressure = 0.6f,
                activeColor = LocalWeftTheme.current.colors.error,
                warning = false,
                onPressureChange = {},
                modifier = Modifier.width(66.dp).height(120.dp),
            )
        }
    }
}
