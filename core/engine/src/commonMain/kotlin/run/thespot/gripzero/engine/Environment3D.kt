package run.thespot.gripzero.engine

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import run.thespot.gripzero.physics.ObstacleKind
import run.thespot.gripzero.physics.RoadSample
import run.thespot.gripzero.physics.SurfaceType
import run.thespot.gripzero.physics.TrackSpline
import run.thespot.gripzero.physics.VehicleSimulationState
import run.thespot.gripzero.physics.WeatherKind
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.tan

internal fun DrawScope.drawSkyAndMountains(
    sim: VehicleSimulationState,
    camera: Camera3D,
    fog: FogProfile,
) {
    val skyStops = when (sim.stage.weather) {
        WeatherKind.CLEAR_FROST -> listOf(
            Color(0xFF040914),
            Color(0xFF0B1C36),
            Color(0xFF17355E),
            fog.color,
        )
        WeatherKind.SNOWFALL -> listOf(
            Color(0xFF0A1220),
            Color(0xFF182840),
            Color(0xFF283D5B),
            fog.color,
        )
        WeatherKind.HEAVY_RAIN -> listOf(
            Color(0xFF050912),
            Color(0xFF0E1726),
            Color(0xFF162336),
            fog.color,
        )
        WeatherKind.BLIZZARD -> listOf(
            Color(0xFF121C2E),
            Color(0xFF263852),
            Color(0xFF394E6B),
            fog.color,
        )
    }

    val horizonY = (size.height * (0.48f + tan(camera.pitchRad) * 0.85f))
        .coerceIn(size.height * 0.18f, size.height * 0.78f)

    drawRect(
        brush = Brush.verticalGradient(skyStops, startY = 0f, endY = horizonY + 14f),
        topLeft = Offset.Zero,
        size = Size(size.width, horizonY + 14f),
    )

    // Atmospheric low sun / moon glow in the upper-right sky.
    val sunX = (size.width * 0.72f - (camera.yawRad * size.width * 0.35f)) % (size.width * 1.4f)
    val sunCenter = Offset(sunX, horizonY * 0.42f)
    drawCircle(
        brush = Brush.radialGradient(
            colors = listOf(
                fog.sunColor.copy(alpha = 0.55f),
                fog.sunColor.copy(alpha = 0.16f),
                Color.Transparent,
            ),
            center = sunCenter,
            radius = size.minDimension * 0.28f,
        ),
        radius = size.minDimension * 0.28f,
        center = sunCenter,
    )
    drawCircle(
        color = fog.sunColor.copy(alpha = 0.85f),
        radius = size.minDimension * 0.022f,
        center = sunCenter,
    )

    // Ground backdrop below horizon.
    val groundColor = when (sim.stage.weather) {
        WeatherKind.CLEAR_FROST -> Color(0xFF0D1829)
        WeatherKind.SNOWFALL, WeatherKind.BLIZZARD -> Color(0xFF233247)
        WeatherKind.HEAVY_RAIN -> Color(0xFF0A111D)
    }
    drawRect(
        color = groundColor,
        topLeft = Offset(0f, horizonY),
        size = Size(size.width, size.height - horizonY),
    )

    // 3 parallax alpine mountain layers.
    drawMountainLayer(
        horizonY = horizonY,
        yawRad = camera.yawRad,
        parallax = 1.1f,
        freq = 0.0055f,
        amp = size.height * 0.135f,
        color = lerpColor(Color(0xFF1A2D49), fog.color, 0.55f),
        snowCapColor = Color(0x44E2E8F0),
    )
    drawMountainLayer(
        horizonY = horizonY,
        yawRad = camera.yawRad,
        parallax = 1.7f,
        freq = 0.0085f,
        amp = size.height * 0.095f,
        color = lerpColor(Color(0xFF14243A), fog.color, 0.25f),
        snowCapColor = Color(0x66F1F5F9),
    )
    drawMountainLayer(
        horizonY = horizonY,
        yawRad = camera.yawRad,
        parallax = 2.5f,
        freq = 0.014f,
        amp = size.height * 0.055f,
        color = Color(0xFF0F1B2E),
        snowCapColor = null,
    )
}

private fun DrawScope.drawMountainLayer(
    horizonY: Float,
    yawRad: Float,
    parallax: Float,
    freq: Float,
    amp: Float,
    color: Color,
    snowCapColor: Color?,
) {
    val ridgePath = Path()
    val shift = (yawRad / (2f * PI.toFloat())) * size.width * parallax
    ridgePath.moveTo(0f, horizonY + 4f)
    val steps = 28
    val peakYs = FloatArray(steps + 1)
    for (i in 0..steps) {
        val x = size.width * i / steps.toFloat()
        val theta = (x + shift) * freq
        val h = (sin(theta) * 0.45f + cos(theta * 2.1f) * 0.32f + sin(theta * 3.7f) * 0.15f + 0.85f) * amp
        val y = horizonY - h
        peakYs[i] = y
        ridgePath.lineTo(x, y)
    }
    ridgePath.lineTo(size.width, horizonY + 4f)
    ridgePath.close()
    drawPath(ridgePath, color = color)

    if (snowCapColor != null) {
        val capPath = Path()
        capPath.moveTo(0f, peakYs[0] + amp * 0.22f)
        for (i in 0..steps) {
            val x = size.width * i / steps.toFloat()
            capPath.lineTo(x, peakYs[i])
        }
        for (i in steps downTo 0) {
            val x = size.width * i / steps.toFloat()
            capPath.lineTo(x, peakYs[i] + amp * 0.20f)
        }
        capPath.close()
        drawPath(capPath, color = snowCapColor)
    }
}

private fun sampleRoadSlices(sim: VehicleSimulationState): List<Pair<Float, RoadSample>> {
    val stage = sim.stage
    val startS = (sim.sDistance - 8f).coerceAtLeast(-6f)
    val endS = (sim.sDistance + 190f).coerceAtMost(stage.finishDistanceM + 35f)
    val samples = ArrayList<Pair<Float, RoadSample>>(64)
    var s = startS
    while (s <= endS) {
        samples.add(s to TrackSpline.sampleAt(stage, s))
        s += if (s - sim.sDistance < 65f) 3.2f else 5.2f
    }
    return samples
}

internal fun addRoadEnvironmentToScene(
    scene: RenderSceneBuilder,
    sim: VehicleSimulationState,
    weatherPhase: Float,
) {
    val stage = sim.stage
    val samples = sampleRoadSlices(sim)

    for (i in 0 until samples.size - 1) {
        val (s0, r0) = samples[i]
        val (s1, r1) = samples[i + 1]
        val right0 = Vec3(cos(r0.headingRad), 0f, -sin(r0.headingRad))
        val right1 = Vec3(cos(r1.headingRad), 0f, -sin(r1.headingRad))

        val c0 = Vec3(r0.x, r0.y, r0.z)
        val c1 = Vec3(r1.x, r1.y, r1.z)

        val hw0 = r0.roadHalfWidthM
        val hw1 = r1.roadHalfWidthM

        val l0 = c0 - right0 * hw0
        val rPt0 = c0 + right0 * hw0
        val l1 = c1 - right1 * hw1
        val rPt1 = c1 + right1 * hw1

        val stripeIdx = (s0 / 3.5f).toInt()
        val stripeEven = stripeIdx % 2 == 0

        // Sloped alpine snowbanks / wet shoulders beside the road.
        val shoulderW = 4.5f
        val bankH = if (stage.weather == WeatherKind.HEAVY_RAIN) 0.15f else 0.85f
        val shoulderBase = if (stage.weather == WeatherKind.HEAVY_RAIN) {
            Color(0xFF141E2B)
        } else {
            if (stripeEven) Color(0xFFCBD5E1) else Color(0xFFB8C7D9)
        }
        scene.addQuadWorld(
            c0 - right0 * (hw0 + shoulderW) + Vec3(0f, bankH, 0f),
            l0,
            l1,
            c1 - right1 * (hw1 + shoulderW) + Vec3(0f, bankH, 0f),
            shoulderBase,
        )
        scene.addQuadWorld(
            rPt0,
            c0 + right0 * (hw0 + shoulderW) + Vec3(0f, bankH, 0f),
            c1 + right1 * (hw1 + shoulderW) + Vec3(0f, bankH, 0f),
            rPt1,
            shoulderBase,
        )

        // Main road asphalt / snow / ice deck.
        val roadColor = when (r0.surface) {
            SurfaceType.BLACK_ICE -> if (stripeEven) Color(0xFF12233B) else Color(0xFF162B47)
            SurfaceType.PACKED_SNOW -> if (stripeEven) Color(0xFFD5E0EC) else Color(0xFFC5D4E4)
            SurfaceType.WET_ASPHALT -> if (stripeEven) Color(0xFF1B2432) else Color(0xFF212B3B)
            SurfaceType.DRY_ASPHALT -> if (stripeEven) Color(0xFF262F3E) else Color(0xFF2D3748)
        }
        scene.addQuadWorld(l0, rPt0, rPt1, l1, roadColor, shininess = if (r0.surface == SurfaceType.BLACK_ICE) 48f else 14f, specStrength = if (r0.surface == SurfaceType.BLACK_ICE) 0.45f else 0.12f)

        // Tire wear grooves + glossy sky-reflection shimmer on Black Ice.
        if (r0.surface == SurfaceType.BLACK_ICE) {
            val sheenOffset = sin(s0 * 0.18f + weatherPhase * 0.4f) * (hw0 * 0.25f)
            val sheenW = hw0 * 0.34f
            val sheenCol = if (stripeEven) Color(0x557DD3FC) else Color(0x38BAE6FD)
            scene.addQuadWorld(
                c0 + Vec3(0f, 0.012f, 0f) + right0 * (sheenOffset - sheenW),
                c0 + Vec3(0f, 0.012f, 0f) + right0 * (sheenOffset + sheenW),
                c1 + Vec3(0f, 0.012f, 0f) + right1 * (sheenOffset + sheenW),
                c1 + Vec3(0f, 0.012f, 0f) + right1 * (sheenOffset - sheenW),
                sheenCol,
                unlit = true,
                depthBias = -0.15f,
            )
            // Frosty crystalline edge bands on black ice.
            val frostW = 0.65f
            scene.addQuadWorld(
                l0 + Vec3(0f, 0.014f, 0f),
                l0 + right0 * frostW + Vec3(0f, 0.014f, 0f),
                l1 + right1 * frostW + Vec3(0f, 0.014f, 0f),
                l1 + Vec3(0f, 0.014f, 0f),
                Color(0x55E0F2FE),
                unlit = true,
            )
            scene.addQuadWorld(
                rPt0 - right0 * frostW + Vec3(0f, 0.014f, 0f),
                rPt0 + Vec3(0f, 0.014f, 0f),
                rPt1 + Vec3(0f, 0.014f, 0f),
                rPt1 - right1 * frostW + Vec3(0f, 0.014f, 0f),
                Color(0x55E0F2FE),
                unlit = true,
            )
        } else {
            // Subtle darker tire-track wear lines on wet/snow roads.
            for (laneSign in listOf(-1f, 1f)) {
                val trackCenter = laneSign * hw0 * 0.38f
                val trackW = 0.42f
                scene.addQuadWorld(
                    c0 + right0 * (trackCenter - trackW) + Vec3(0f, 0.008f, 0f),
                    c0 + right0 * (trackCenter + trackW) + Vec3(0f, 0.008f, 0f),
                    c1 + right1 * (trackCenter + trackW) + Vec3(0f, 0.008f, 0f),
                    c1 + right1 * (trackCenter - trackW) + Vec3(0f, 0.008f, 0f),
                    Color(0x28090D16),
                    unlit = true,
                )
            }
        }

        // Edge lines & red/white curve rumble curbs.
        val curbColor = if (abs(r0.curvature) > 0.0055f) {
            if (stripeEven) Color(0xFFEF4444) else Color(0xFFF8FAFC)
        } else {
            Color(0xFFCBD5E1)
        }
        val curbW = 0.24f
        scene.addQuadWorld(
            l0 + Vec3(0f, 0.016f, 0f),
            l0 + right0 * curbW + Vec3(0f, 0.016f, 0f),
            l1 + right1 * curbW + Vec3(0f, 0.016f, 0f),
            l1 + Vec3(0f, 0.016f, 0f),
            curbColor,
        )
        scene.addQuadWorld(
            rPt0 - right0 * curbW + Vec3(0f, 0.016f, 0f),
            rPt0 + Vec3(0f, 0.016f, 0f),
            rPt1 + Vec3(0f, 0.016f, 0f),
            rPt1 - right1 * curbW + Vec3(0f, 0.016f, 0f),
            curbColor,
        )

        // Dashed yellow centerline.
        if (stripeEven) {
            val cw = 0.11f
            scene.addQuadWorld(
                c0 - right0 * cw + Vec3(0f, 0.018f, 0f),
                c0 + right0 * cw + Vec3(0f, 0.018f, 0f),
                c1 + right1 * cw + Vec3(0f, 0.018f, 0f),
                c1 - right1 * cw + Vec3(0f, 0.018f, 0f),
                Color(0xFFFACC15),
                unlit = true,
            )
        }
    }

    // Continuous skidmark ribbons behind slipping tires.
    val skids = sim.skidMarks
    for (i in 0 until skids.size - 2 step 2) {
        val aL = skids[i]
        val aR = skids[i + 1]
        val bL = skids[i + 2]
        val bR = skids[i + 3]
        if (abs(aL.z - bL.z) + abs(aL.x - bL.x) > 3.5f) continue
        val half = 0.13f
        val col = Color(0xFF060911).copy(alpha = (aL.intensity * 0.65f).coerceIn(0.18f, 0.72f))
        scene.addQuadWorld(
            Vec3(aL.x - half, aL.y, aL.z),
            Vec3(aL.x + half, aL.y, aL.z),
            Vec3(bL.x + half, bL.y, bL.z),
            Vec3(bL.x - half, bL.y, bL.z),
            col,
            unlit = true,
        )
        scene.addQuadWorld(
            Vec3(aR.x - half, aR.y, aR.z),
            Vec3(aR.x + half, aR.y, aR.z),
            Vec3(bR.x + half, bR.y, bR.z),
            Vec3(bR.x - half, bR.y, bR.z),
            col,
            unlit = true,
        )
    }
}

internal fun DrawScope.drawRoadGlows(
    camera: Camera3D,
    sim: VehicleSimulationState,
    weatherPhase: Float,
) {
    // Headlight cone projected forward on road.
    val spec = sim.stage.vehicle
    val pos = Vec3(sim.worldX, sim.worldY + 0.04f, sim.worldZ)
    val yaw = sim.worldHeadingRad
    val right = Vec3(cos(yaw), 0f, -sin(yaw))
    val fwd = Vec3(sin(yaw), 0f, cos(yaw))

    val startL = pos + fwd * (spec.lengthM * 0.48f) - right * (spec.widthM * 0.34f)
    val startR = pos + fwd * (spec.lengthM * 0.48f) + right * (spec.widthM * 0.34f)
    val endL = startL + fwd * 18f - right * 2.4f
    val endR = startR + fwd * 18f + right * 2.4f

    val pSL = camera.projectWorld(startL, size.width, size.height)
    val pSR = camera.projectWorld(startR, size.width, size.height)
    val pEL = camera.projectWorld(endL, size.width, size.height)
    val pER = camera.projectWorld(endR, size.width, size.height)
    if (pSL != null && pSR != null && pEL != null && pER != null) {
        val beamPath = Path().apply {
            moveTo(pSL.x, pSL.y)
            lineTo(pSR.x, pSR.y)
            lineTo(pER.x, pER.y)
            lineTo(pEL.x, pEL.y)
            close()
        }
        drawPath(
            path = beamPath,
            brush = Brush.verticalGradient(
                colors = listOf(Color(0x00FEF9C3), Color(0x28FEF08A)),
                startY = minOf(pEL.y, pER.y),
                endY = maxOf(pSL.y, pSR.y),
            ),
        )
    }

    // Warm streetlamp pools projected onto asphalt every 36m.
    val firstLamp = ((sim.sDistance - 8f) / 36f).toInt().coerceAtLeast(0) * 36f
    var sLamp = firstLamp
    while (sLamp <= sim.sDistance + 165f && sLamp <= sim.stage.finishDistanceM) {
        if (sLamp >= 10f) {
            val r = TrackSpline.sampleAt(sim.stage, sLamp)
            val lampCenter = camera.projectWorld(Vec3(r.x, r.y + 0.05f, r.z), size.width, size.height)
            if (lampCenter != null) {
                val dist = (sLamp - sim.sDistance).coerceAtLeast(4f)
                val rad = (size.minDimension * 2.2f / dist).coerceIn(14f, 120f)
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(Color(0x26FDE68A), Color.Transparent),
                        center = lampCenter,
                        radius = rad,
                    ),
                    radius = rad,
                    center = lampCenter,
                )
            }
        }
        sLamp += 36f
    }
}

internal fun addSceneryAndObstaclesToScene(
    scene: RenderSceneBuilder,
    sim: VehicleSimulationState,
    weatherPhase: Float,
) {
    val stage = sim.stage
    val samples = sampleRoadSlices(sim)

    // 1. Metallic guardrails + posts + reflective delineators.
    for (i in 0 until samples.size - 1) {
        val (s0, r0) = samples[i]
        val (_, r1) = samples[i + 1]
        val right0 = Vec3(cos(r0.headingRad), 0f, -sin(r0.headingRad))
        val right1 = Vec3(cos(r1.headingRad), 0f, -sin(r1.headingRad))
        val c0 = Vec3(r0.x, r0.y, r0.z)
        val c1 = Vec3(r1.x, r1.y, r1.z)
        val l0 = c0 - right0 * (r0.roadHalfWidthM + 0.25f)
        val rPt0 = c0 + right0 * (r0.roadHalfWidthM + 0.25f)
        val l1 = c1 - right1 * (r1.roadHalfWidthM + 0.25f)
        val rPt1 = c1 + right1 * (r1.roadHalfWidthM + 0.25f)

        val stripeEven = (s0 / 3.5f).toInt() % 2 == 0
        val railCol = if (stripeEven) Color(0xFF94A3B8) else Color(0xFF64748B)
        scene.addQuadWorld(
            l0 + Vec3(0f, 0.42f, 0f),
            l0 + Vec3(0f, 0.72f, 0f),
            l1 + Vec3(0f, 0.72f, 0f),
            l1 + Vec3(0f, 0.42f, 0f),
            railCol,
        )
        scene.addQuadWorld(
            rPt0 + Vec3(0f, 0.42f, 0f),
            rPt0 + Vec3(0f, 0.72f, 0f),
            rPt1 + Vec3(0f, 0.72f, 0f),
            rPt1 + Vec3(0f, 0.42f, 0f),
            railCol,
        )

        if (i % 2 == 0) {
            addBox3D(scene, l0 - right0 * 0.12f, r0.headingRad, 0.14f, 0.78f, 0.14f, Color(0xFF475569), Color(0xFF334155))
            addBox3D(scene, rPt0 + right0 * 0.12f, r0.headingRad, 0.14f, 0.78f, 0.14f, Color(0xFF475569), Color(0xFF334155))
            // Glowing orange/red guardrail reflector dots.
            addBox3D(scene, l0 + Vec3(0f, 0.54f, 0f), r0.headingRad, 0.08f, 0.10f, 0.18f, Color(0xFFF97316), Color(0xFFEA580C), unlit = true)
            addBox3D(scene, rPt0 + Vec3(0f, 0.54f, 0f), r0.headingRad, 0.08f, 0.10f, 0.18f, Color(0xFFEF4444), Color(0xFFDC2626), unlit = true)
        }
    }

    // 2. Stage 1 Suspension Bridge Pylons vs Alpine Snow Pine Trees + Curve Chevrons + Streetlamps.
    val isBridgeStage = stage.id == "stage_1_ice_bridge"
    val startUnit = ((sim.sDistance - 4f) / 14f).toInt().coerceAtLeast(1)
    val endUnit = ((sim.sDistance + 175f) / 14f).toInt()
    for (u in startUnit..endUnit) {
        val sPos = u * 14f
        if (sPos > stage.finishDistanceM + 10f) break
        val r = TrackSpline.sampleAt(stage, sPos)
        val right = Vec3(cos(r.headingRad), 0f, -sin(r.headingRad))
        val center = Vec3(r.x, r.y, r.z)

        if (isBridgeStage) {
            // Iconic suspension bridge towers every 56m + vertical hanger cables every 14m.
            if (u % 4 == 0) {
                for (side in listOf(-1f, 1f)) {
                    val base = center + right * (side * (r.roadHalfWidthM + 1.1f))
                    addBox3D(scene, base, r.headingRad, 0.85f, 11.5f, 0.95f, Color(0xFF94A3B8), Color(0xFF475569))
                }
                // Cross-beam overhead truss.
                addBox3D(
                    scene,
                    center + Vec3(0f, 9.6f, 0f),
                    r.headingRad,
                    width = (r.roadHalfWidthM + 1.2f) * 2f,
                    height = 0.75f,
                    length = 0.75f,
                    topColor = Color(0xFFCBD5E1),
                    sideColor = Color(0xFF64748B),
                )
            } else {
                for (side in listOf(-1f, 1f)) {
                    val base = center + right * (side * (r.roadHalfWidthM + 0.9f))
                    addBox3D(scene, base + Vec3(0f, 0.7f, 0f), r.headingRad, 0.08f, 6.2f, 0.08f, Color(0xFF64748B), Color(0xFF64748B))
                }
            }
        } else {
            // Real baked Kenney snowy pine trees lining mountain shoulders!
            val pineScale = 2.6f + (u % 3) * 0.55f
            val leftTreePos = center - right * (r.roadHalfWidthM + 2.8f + (u % 2) * 1.1f)
            val rightTreePos = center + right * (r.roadHalfWidthM + 2.9f + ((u + 1) % 2) * 1.2f)
            addBakedSubMeshToScene(
                scene = scene,
                mesh = BakedMeshes3D.pineSnow,
                worldOrigin = leftTreePos,
                scaleX = pineScale,
                scaleY = pineScale,
                scaleZ = pineScale,
                yawRad = r.headingRad + (u * 0.7f),
                cullBackfaces = false,
                shininess = 8f,
                specStrength = 0.05f,
            )
            addBakedSubMeshToScene(
                scene = scene,
                mesh = BakedMeshes3D.pineSnow,
                worldOrigin = rightTreePos,
                scaleX = pineScale * 0.95f,
                scaleY = pineScale * 1.05f,
                scaleZ = pineScale * 0.95f,
                yawRad = r.headingRad - (u * 0.5f),
                cullBackfaces = false,
                shininess = 8f,
                specStrength = 0.05f,
            )
        }

        // Yellow curve chevron signposts on outside of tight bends.
        if (abs(r.curvature) > 0.005f && u % 2 == 0) {
            val outerSide = if (r.curvature > 0f) -1f else 1f
            val signBase = center + right * (outerSide * (r.roadHalfWidthM + 0.9f))
            addBox3D(scene, signBase, r.headingRad, 0.10f, 1.5f, 0.10f, Color(0xFF64748B), Color(0xFF475569))
            addBox3D(
                scene,
                signBase + Vec3(0f, 1.5f, 0f),
                r.headingRad,
                width = 0.95f,
                height = 0.78f,
                length = 0.08f,
                topColor = Color(0xFFFACC15),
                sideColor = Color(0xFFCA8A04),
                frontColor = Color(0xFFFDE047),
                unlit = true,
            )
        }

        // Highway streetlamp poles every 36m (~every 3 units at 14m -> u % 3 == 0 -> 42m).
        if (u % 3 == 0) {
            val side = if ((u / 3) % 2 == 0) -1f else 1f
            val polePos = center + right * (side * (r.roadHalfWidthM + 0.65f))
            addBox3D(scene, polePos, r.headingRad, 0.14f, 5.4f, 0.14f, Color(0xFF64748B), Color(0xFF475569))
            addBox3D(
                scene,
                polePos - right * (side * 0.95f) + Vec3(0f, 5.25f, 0f),
                r.headingRad,
                width = 1.9f,
                height = 0.14f,
                length = 0.16f,
                topColor = Color(0xFF94A3B8),
                sideColor = Color(0xFF64748B),
            )
            addBox3D(
                scene,
                polePos - right * (side * 1.75f) + Vec3(0f, 5.10f, 0f),
                r.headingRad,
                width = 0.42f,
                height = 0.14f,
                length = 0.24f,
                topColor = Color(0xFFFEF08A),
                sideColor = Color(0xFFFDE047),
                unlit = true,
            )
        }
    }

    // 3. Illuminated Escape Finish Arch.
    val finishS = stage.finishDistanceM
    if (finishS > sim.sDistance - 10f && finishS < sim.sDistance + 190f) {
        val f = TrackSpline.sampleAt(stage, finishS)
        val right = Vec3(cos(f.headingRad), 0f, -sin(f.headingRad))
        val center = Vec3(f.x, f.y, f.z)
        val hw = f.roadHalfWidthM
        val archH = 5.0f
        addBox3D(scene, center - right * (hw + 0.25f), f.headingRad, 0.55f, archH, 0.55f, Color(0xFF10B981), Color(0xFF047857))
        addBox3D(scene, center + right * (hw + 0.25f), f.headingRad, 0.55f, archH, 0.55f, Color(0xFF10B981), Color(0xFF047857))
        addBox3D(
            scene,
            center + Vec3(0f, archH - 1.0f, 0f),
            f.headingRad,
            width = hw * 2f + 1.0f,
            height = 1.15f,
            length = 0.65f,
            topColor = Color(0xFF10B981),
            sideColor = Color(0xFF059669),
            frontColor = Color(0xFF34D399),
            unlit = true,
        )
    }

    // 4. Obstacles rendered with real Kenney baked .glb meshes!
    val blinkOn = ((weatherPhase * 3.0f).toInt() % 2) == 0
    for (obs in stage.obstacles) {
        if (obs.sDistance < sim.sDistance - 6f || obs.sDistance > sim.sDistance + 175f) continue
        val r = TrackSpline.sampleAt(stage, obs.sDistance)
        val right = Vec3(cos(r.headingRad), 0f, -sin(r.headingRad))
        val pos = Vec3(r.x, r.y, r.z) + right * obs.lateralOffset

        when (obs.kind) {
            ObstacleKind.TRAFFIC_CONE -> {
                addBakedSubMeshToScene(
                    scene = scene,
                    mesh = BakedMeshes3D.cone,
                    worldOrigin = pos,
                    scaleX = 1.45f,
                    scaleY = 1.45f,
                    scaleZ = 1.45f,
                    yawRad = r.headingRad,
                    cullBackfaces = true,
                    shininess = 18f,
                    specStrength = 0.2f,
                )
            }
            ObstacleKind.ROAD_BARRIER -> {
                addBox3D(
                    scene,
                    pos,
                    r.headingRad,
                    width = obs.widthM,
                    height = 0.95f,
                    length = obs.lengthM,
                    topColor = Color(0xFFEF4444),
                    sideColor = Color(0xFFB91C1C),
                    frontColor = Color(0xFFFCA5A5),
                )
                // White hazard stripe band + amber beacon on top.
                addBox3D(
                    scene,
                    pos + Vec3(0f, 0.35f, 0f),
                    r.headingRad,
                    width = obs.widthM * 0.96f,
                    height = 0.26f,
                    length = obs.lengthM * 1.04f,
                    topColor = Color(0xFFF8FAFC),
                    sideColor = Color(0xFFE2E8F0),
                )
                if (blinkOn) {
                    addBox3D(
                        scene,
                        pos + Vec3(0f, 0.96f, 0f),
                        r.headingRad,
                        width = 0.26f,
                        height = 0.20f,
                        length = 0.26f,
                        topColor = Color(0xFFF59E0B),
                        sideColor = Color(0xFFFBBF24),
                        unlit = true,
                    )
                }
            }
            ObstacleKind.STOPPED_CAR -> {
                val m = BakedMeshes3D.sedan
                val sx = obs.widthM / m.bboxWidth
                val sy = 1.45f / m.bboxHeight
                val sz = obs.lengthM / m.bboxLength
                addBakedSubMeshToScene(
                    scene = scene,
                    mesh = m.body,
                    worldOrigin = pos,
                    scaleX = sx,
                    scaleY = sy,
                    scaleZ = sz,
                    yawRad = r.headingRad + 0.08f,
                    bodyPaintOverride = Color(0xFF94A3B8),
                    cullBackfaces = true,
                )
                fun aPos(a: Vec3): Vec3 {
                    val c = cos(r.headingRad + 0.08f)
                    val s = sin(r.headingRad + 0.08f)
                    return pos + Vec3(a.x * sx * c + a.z * sz * s, a.y * sy, -a.x * sx * s + a.z * sz * c)
                }
                addBakedSubMeshToScene(scene, m.wheelLeftMesh, aPos(m.flAnchor), sx, sy, sz, r.headingRad + 0.08f)
                addBakedSubMeshToScene(scene, m.wheelRightMesh, aPos(m.frAnchor), sx, sy, sz, r.headingRad + 0.08f)
                addBakedSubMeshToScene(scene, m.wheelLeftMesh, aPos(m.blAnchor), sx, sy, sz, r.headingRad + 0.08f)
                addBakedSubMeshToScene(scene, m.wheelRightMesh, aPos(m.brAnchor), sx, sy, sz, r.headingRad + 0.08f)
            }
        }
    }
}

internal fun DrawScope.drawPostEffectsAndWeather(
    camera: Camera3D,
    sim: VehicleSimulationState,
    cameraMode: CameraMode,
    weatherPhase: Float,
) {
    if (cameraMode == CameraMode.CHASE) {
        drawVehicleLightBlooms(camera, sim)
    }

    // Blinking hazard lights on stopped cars + streetlamp halos.
    val blinkOn = ((weatherPhase * 3.0f).toInt() % 2) == 0
    if (blinkOn) {
        for (obs in sim.stage.obstacles) {
            if (obs.kind != ObstacleKind.STOPPED_CAR) continue
            if (obs.sDistance < sim.sDistance || obs.sDistance > sim.sDistance + 140f) continue
            val r = TrackSpline.sampleAt(sim.stage, obs.sDistance)
            val right = Vec3(cos(r.headingRad), 0f, -sin(r.headingRad))
            val pos = Vec3(r.x, r.y + 0.65f, r.z) + right * obs.lateralOffset
            for (side in listOf(-0.65f, 0.65f)) {
                val pt = camera.projectWorld(pos + right * side, size.width, size.height) ?: continue
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(Color(0xDDF59E0B), Color.Transparent),
                        center = pt,
                        radius = 22f,
                    ),
                    radius = 22f,
                    center = pt,
                )
            }
        }
    }

    // Tire spray plumes when slipping/spinning on snow or wet asphalt.
    if (abs(sim.slipAngleDeg) > 6.5f || sim.frontSpinning || sim.rearSpinning || sim.frontLocked) {
        val spec = sim.stage.vehicle
        val pos = Vec3(sim.worldX, sim.worldY + 0.22f, sim.worldZ)
        val yaw = sim.worldHeadingRad
        val right = Vec3(cos(yaw), 0f, -sin(yaw))
        val fwd = Vec3(sin(yaw), 0f, cos(yaw))
        val sprayColor = when (sim.currentSurface) {
            SurfaceType.PACKED_SNOW, SurfaceType.BLACK_ICE -> Color(0x66E2E8F0)
            else -> Color(0x5594A3B8)
        }
        for (side in listOf(-1f, 1f)) {
            for (k in 1..4) {
                val jitter = sin(weatherPhase * 23f + k * 2.1f + side) * 0.25f
                val plumeWorld = pos - fwd * (spec.lengthM * 0.42f + k * 0.55f) +
                    right * (side * spec.widthM * 0.44f + jitter) +
                    Vec3(0f, k * 0.14f, 0f)
                val pt = camera.projectWorld(plumeWorld, size.width, size.height) ?: continue
                drawCircle(color = sprayColor, radius = (10f + k * 4.5f), center = pt)
            }
        }
    }

    // Weather particles (snowflakes / heavy rain).
    if (sim.stage.weather != WeatherKind.CLEAR_FROST) {
        val count = if (sim.stage.weather == WeatherKind.BLIZZARD || sim.stage.weather == WeatherKind.HEAVY_RAIN) 48 else 24
        val speedFactor = (1f + sim.speedKmh / 65f)
        for (i in 0 until count) {
            val seed = i * 137.5f
            val xNorm = ((seed * 0.618f + weatherPhase * (if (sim.stage.weather == WeatherKind.BLIZZARD) 0.35f else 0.08f)) % 1f)
            val yNorm = ((seed * 0.313f + weatherPhase * 0.72f * speedFactor) % 1f)
            val x = xNorm * size.width
            val y = yNorm * size.height
            if (sim.stage.weather == WeatherKind.HEAVY_RAIN) {
                drawLine(
                    color = Color(0x55BAE6FD),
                    start = Offset(x, y),
                    end = Offset(x - 6f, y + 24f),
                    strokeWidth = 1.6f,
                )
            } else {
                drawCircle(
                    color = Color(0x88F8FAFC),
                    radius = 2.0f + (i % 3),
                    center = Offset(x, y),
                )
            }
        }
    }
}
