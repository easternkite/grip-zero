package run.thespot.gripzero.feature.drive

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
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

    val counterDir = when {
        handlingState == HandlingState.OVERSTEER && slipAngleDeg < -4f -> -1
        handlingState == HandlingState.OVERSTEER && slipAngleDeg > 4f -> 1
        else -> 0
    }
    val counterCueText = when (counterDir) {
        -1 -> "◀ 카운터"
        1 -> "카운터 ▶"
        else -> null
    }

    WeftSurface(
        color = colors.surface.copy(alpha = 0.68f),
        shape = shapes.large,
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.xs),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(spacing.xxs),
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(spacing.xs),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WeftText(
                    text = "${steerDeg.roundToInt()}°",
                    role = WeftTextRole.Amount,
                    color = if (counterDir != 0) colors.error else colors.onSurface,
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
                    .size(116.dp)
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
                val markerColor = if (handlingState.isHazard) colors.error else colors.primary
                val outerRimColor = colors.onBackground
                val innerRimShade = colors.surfaceVariant
                val spokeMetallic = colors.onSurfaceVariant
                val hazardColor = colors.error

                Canvas(modifier = Modifier.fillMaxSize()) {
                    val radius = size.minDimension * 0.40f
                    val center = Offset(size.width * 0.5f, size.height * 0.5f)
                    val strokeW = radius * 0.21f

                    // Counter-steer guiding arc outside rim when oversteering.
                    if (counterDir != 0) {
                        val arcStart = if (counterDir < 0) 140f else -40f
                        drawArc(
                            color = hazardColor.copy(alpha = 0.85f),
                            startAngle = arcStart,
                            sweepAngle = 80f,
                            useCenter = false,
                            topLeft = Offset(center.x - radius - strokeW * 0.9f, center.y - radius - strokeW * 0.9f),
                            size = Size((radius + strokeW * 0.9f) * 2f, (radius + strokeW * 0.9f) * 2f),
                            style = Stroke(width = strokeW * 0.35f, cap = StrokeCap.Round),
                        )
                    }

                    // Backdrop dish.
                    drawCircle(
                        color = innerRimShade.copy(alpha = 0.55f),
                        radius = radius + strokeW * 0.35f,
                        center = center,
                    )

                    // Outer dark leather wheel rim + inner brushed highlight.
                    drawCircle(
                        color = outerRimColor.copy(alpha = 0.22f),
                        radius = radius,
                        center = center,
                        style = Stroke(width = strokeW),
                    )
                    drawCircle(
                        color = outerRimColor.copy(alpha = 0.85f),
                        radius = radius,
                        center = center,
                        style = Stroke(width = strokeW * 0.72f),
                    )

                    // 3 motorsport spokes rotated by wheelAngleRad.
                    val spokeAngles = listOf(0f, 2.05f, -2.05f)
                    for (baseAngle in spokeAngles) {
                        val a = baseAngle + wheelAngleRad - (PI / 2.0).toFloat()
                        val end = Offset(
                            x = center.x + cos(a) * (radius - strokeW * 0.18f),
                            y = center.y + sin(a) * (radius - strokeW * 0.18f),
                        )
                        drawLine(
                            color = spokeMetallic.copy(alpha = 0.88f),
                            start = center,
                            end = end,
                            strokeWidth = strokeW * 0.62f,
                            cap = StrokeCap.Round,
                        )
                    }

                    // Sculpted 9 & 3 o'clock thumb grip bolsters.
                    for (gripAngle in listOf(0f, PI.toFloat())) {
                        val a = gripAngle + wheelAngleRad
                        val gx = center.x + cos(a) * radius
                        val gy = center.y + sin(a) * radius
                        drawCircle(
                            color = outerRimColor,
                            radius = strokeW * 0.52f,
                            center = Offset(gx, gy),
                        )
                    }

                    // 12-o'clock glowing top alignment stripe.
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

                    // Center hub cap + 4 micro hex bolts.
                    drawCircle(color = innerRimShade, radius = radius * 0.28f, center = center)
                    drawCircle(color = markerColor, radius = radius * 0.17f, center = center)
                    for (b in 0 until 4) {
                        val ba = wheelAngleRad + b * (PI.toFloat() * 0.5f) + 0.4f
                        val bx = center.x + cos(ba) * (radius * 0.22f)
                        val by = center.y + sin(ba) * (radius * 0.22f)
                        drawCircle(color = outerRimColor.copy(alpha = 0.6f), radius = 1.6f, center = Offset(bx, by))
                    }
                }
            }

            WeftText(
                text = "스티어링 휠",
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
        color = colors.surface.copy(alpha = 0.70f),
        shape = shapes.large,
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.xs),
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

            // 8-LED RPM shift light bar.
            val rpmNorm = ((rpm - 900f) / 6300f).coerceIn(0f, 1f)
            val ledOff = colors.surfaceVariant
            val ledCyan = colors.primary
            val ledGreen = colors.success
            val ledRed = colors.error
            Canvas(modifier = Modifier.width(122.dp).height(8.dp)) {
                val leds = 8
                val gap = 3.5f
                val ledW = (size.width - gap * (leds - 1)) / leds
                val activeCount = (rpmNorm * leds).roundToInt()
                for (idx in 0 until leds) {
                    val lit = idx < activeCount
                    val col = when {
                        !lit -> ledOff
                        idx >= 6 -> ledRed
                        idx >= 3 -> ledGreen
                        else -> ledCyan
                    }
                    drawRoundRect(
                        color = col,
                        topLeft = Offset(idx * (ledW + gap), 0f),
                        size = Size(ledW, size.height),
                        cornerRadius = CornerRadius(2f, 2f),
                    )
                }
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
                WeftText(
                    text = "${rpm.roundToInt()} RPM",
                    role = WeftTextRole.Amount,
                    color = colors.onSurfaceVariant,
                )
            }

            // Shifter paddles / gates.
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
            modifier = Modifier.padding(horizontal = theme.spacing.sm, vertical = theme.spacing.xxs),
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
        color = colors.surface.copy(alpha = 0.68f),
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
                isBrake = true,
                onPressureChange = onBrakeChange,
                modifier = Modifier.width(68.dp).height(118.dp),
            )
            PedalPad(
                label = if (wheelSpinning) "SPIN!" else "악셀",
                pressure = throttlePressure,
                activeColor = colors.success,
                warning = wheelSpinning,
                isBrake = false,
                onPressureChange = onThrottleChange,
                modifier = Modifier.width(60.dp).height(136.dp),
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
    isBrake: Boolean,
    onPressureChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val theme = LocalWeftTheme.current
    val colors = theme.colors
    val shapes = theme.shapes

    WeftSurface(
        color = if (warning) colors.error.copy(alpha = 0.40f) else colors.surfaceVariant.copy(alpha = 0.85f),
        shape = shapes.medium,
        modifier = modifier.pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Main)
                    val active = event.changes.firstOrNull { it.pressed }
                    if (active != null) {
                        active.consume()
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
            val fillFrac = pressure.coerceIn(0f, 1f)
            val outlineColor = colors.outline
            val plateTint = colors.onSurfaceVariant
            Canvas(modifier = Modifier.fillMaxSize()) {
                // Brushed metal racing pedal sheen.
                drawRect(
                    brush = Brush.verticalGradient(
                        colors = listOf(plateTint.copy(alpha = 0.16f), Color.Transparent),
                    ),
                )

                // Active pressure fill + glowing edge.
                if (fillFrac > 0.01f) {
                    val h = size.height * fillFrac
                    drawRect(
                        color = activeColor.copy(alpha = 0.72f),
                        topLeft = Offset(0f, size.height - h),
                        size = Size(size.width, h),
                    )
                    drawLine(
                        color = activeColor,
                        start = Offset(0f, size.height - h),
                        end = Offset(size.width, size.height - h),
                        strokeWidth = 3f,
                    )
                }

                // Racing pedal holes (throttle) or horizontal grip ribs (brake).
                if (isBrake) {
                    for (row in 1..4) {
                        val y = size.height * row / 6.0f
                        drawRoundRect(
                            color = outlineColor,
                            topLeft = Offset(size.width * 0.16f, y),
                            size = Size(size.width * 0.68f, 4f),
                            cornerRadius = CornerRadius(2f, 2f),
                        )
                    }
                } else {
                    for (row in 1..3) {
                        val y = size.height * row / 4.8f
                        drawCircle(
                            color = outlineColor,
                            radius = 5.5f,
                            center = Offset(size.width * 0.35f, y),
                        )
                        drawCircle(
                            color = outlineColor,
                            radius = 5.5f,
                            center = Offset(size.width * 0.65f, y),
                        )
                    }
                }
            }
            WeftText(
                text = label,
                role = WeftTextRole.Label,
                color = if (warning || fillFrac > 0.4f) colors.onPrimary else colors.onSurface,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = theme.spacing.xs),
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
                rpm = 4850f,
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
                isBrake = true,
                onPressureChange = {},
                modifier = Modifier.width(68.dp).height(118.dp),
            )
        }
    }
}
