package run.thespot.gripzero.engine

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import run.thespot.gripzero.physics.ObstacleKind
import run.thespot.gripzero.physics.SurfaceType
import run.thespot.gripzero.physics.TrackSpline
import run.thespot.gripzero.physics.VehicleSimulationState
import run.thespot.gripzero.physics.WeatherKind
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.tan

internal fun DrawScope.drawSkyAndMountains(sim: VehicleSimulationState, camera: Camera3D) {
    val skyColors = when (sim.stage.weather) {
        WeatherKind.CLEAR_FROST -> listOf(Color(0xFF070D1A), Color(0xFF0F213D), Color(0xFF1E3A5F))
        WeatherKind.SNOWFALL -> listOf(Color(0xFF0B1324), Color(0xFF1A2942), Color(0xFF334766))
        WeatherKind.HEAVY_RAIN -> listOf(Color(0xFF060B14), Color(0xFF111C2D), Color(0xFF1E293B))
        WeatherKind.BLIZZARD -> listOf(Color(0xFF0E1726), Color(0xFF23354F), Color(0xFF475569))
    }

    val horizonY = (size.height * (0.5f + tan(camera.pitchRad) * 0.85f)).coerceIn(size.height * 0.2f, size.height * 0.78f)

    drawRect(
        brush = Brush.verticalGradient(skyColors, startY = 0f, endY = horizonY + 12f),
        topLeft = Offset.Zero,
        size = Size(size.width, horizonY + 12f),
    )

    val groundColor = when (sim.stage.weather) {
        WeatherKind.CLEAR_FROST -> Color(0xFF0E1929)
        WeatherKind.SNOWFALL, WeatherKind.BLIZZARD -> Color(0xFF1E293B)
        WeatherKind.HEAVY_RAIN -> Color(0xFF0B1320)
    }
    drawRect(
        color = groundColor,
        topLeft = Offset(0f, horizonY),
        size = Size(size.width, size.height - horizonY),
    )

    // Distant alpine mountain ridge shifting horizontally with camera yaw.
    val ridgePath = Path()
    val shift = (camera.yawRad / (2f * PI.toFloat())) * size.width * 2.2f
    ridgePath.moveTo(0f, horizonY + 4f)
    val steps = 18
    for (i in 0..steps) {
        val x = size.width * i / steps.toFloat()
        val theta = (x + shift) * 0.0085f
        val peak = (sin(theta) * 0.5f + cos(theta * 2.3f) * 0.3f + 0.8f) * size.height * 0.085f
        ridgePath.lineTo(x, horizonY - peak)
    }
    ridgePath.lineTo(size.width, horizonY + 4f)
    ridgePath.close()
    drawPath(ridgePath, color = Color(0xFF15253B))
}

internal fun addRoadEnvironmentToScene(scene: RenderSceneBuilder, sim: VehicleSimulationState) {
    val stage = sim.stage
    val startS = (sim.sDistance - 8f).coerceAtLeast(-6f)
    val endS = (sim.sDistance + 175f).coerceAtMost(stage.finishDistanceM + 30f)
    val stepM = 4.5f

    val samples = ArrayList<Pair<Float, run.thespot.gripzero.physics.RoadSample>>()
    var s = startS
    while (s <= endS) {
        samples.add(s to TrackSpline.sampleAt(stage, s))
        s += stepM
    }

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

        // Outer snowy/asphalt shoulder.
        val shoulderWidth = 3.2f
        val snowColor = if (stage.weather == WeatherKind.HEAVY_RAIN) Color(0xFF16202E) else Color(0xFF334155)
        scene.addQuadWorld(c0 - right0 * (hw0 + shoulderWidth), l0, l1, c1 - right1 * (hw1 + shoulderWidth), snowColor)
        scene.addQuadWorld(rPt0, c0 + right0 * (hw0 + shoulderWidth), c1 + right1 * (hw1 + shoulderWidth), rPt1, snowColor)

        // Road surface color & specular sheen for Black Ice.
        val stripeEven = (s0 / stepM).toInt() % 2 == 0
        val roadColor = when (r0.surface) {
            SurfaceType.BLACK_ICE -> if (stripeEven) Color(0xFF1E3A5F) else Color(0xFF234570)
            SurfaceType.PACKED_SNOW -> if (stripeEven) Color(0xFFCBD5E1) else Color(0xFFE2E8F0)
            SurfaceType.WET_ASPHALT -> if (stripeEven) Color(0xFF1E293B) else Color(0xFF263348)
            SurfaceType.DRY_ASPHALT -> if (stripeEven) Color(0xFF27303F) else Color(0xFF2F394A)
        }
        scene.addQuadWorld(l0, rPt0, rPt1, l1, roadColor)

        // Specular glare strip on Black Ice so player visually identifies black ice ahead.
        if (r0.surface == SurfaceType.BLACK_ICE) {
            val glareW = hw0 * 0.42f
            val gColor = if (stripeEven) Color(0x387DD3FC) else Color(0x22BAE6FD)
            scene.addQuadWorld(
                c0 + Vec3(0f, 0.01f, 0f) - right0 * glareW,
                c0 + Vec3(0f, 0.01f, 0f) + right0 * glareW,
                c1 + Vec3(0f, 0.01f, 0f) + right1 * glareW,
                c1 + Vec3(0f, 0.01f, 0f) - right1 * glareW,
                gColor,
            )
        }

        // Edge lines + red/white curve rumble curbs.
        val curbColor = if (abs(r0.curvature) > 0.006f) {
            if (stripeEven) Color(0xFFEF4444) else Color(0xFFF8FAFC)
        } else {
            Color(0xFF94A3B8)
        }
        val curbW = 0.24f
        scene.addQuadWorld(
            l0 + Vec3(0f, 0.015f, 0f),
            l0 + right0 * curbW + Vec3(0f, 0.015f, 0f),
            l1 + right1 * curbW + Vec3(0f, 0.015f, 0f),
            l1 + Vec3(0f, 0.015f, 0f),
            curbColor,
        )
        scene.addQuadWorld(
            rPt0 - right0 * curbW + Vec3(0f, 0.015f, 0f),
            rPt0 + Vec3(0f, 0.015f, 0f),
            rPt1 + Vec3(0f, 0.015f, 0f),
            rPt1 - right1 * curbW + Vec3(0f, 0.015f, 0f),
            curbColor,
        )

        // Dashed yellow/white centerline.
        if (stripeEven) {
            val cw = 0.11f
            scene.addQuadWorld(
                c0 - right0 * cw + Vec3(0f, 0.018f, 0f),
                c0 + right0 * cw + Vec3(0f, 0.018f, 0f),
                c1 + right1 * cw + Vec3(0f, 0.018f, 0f),
                c1 - right1 * cw + Vec3(0f, 0.018f, 0f),
                Color(0xFFFACC15),
            )
        }

        // 3D Guardrails along both shoulders.
        val railBase = 0.42f
        val railTop = 0.72f
        val railColor = if (stripeEven) Color(0xFF64748B) else Color(0xFF475569)
        scene.addQuadWorld(
            l0 + Vec3(0f, railBase, 0f),
            l0 + Vec3(0f, railTop, 0f),
            l1 + Vec3(0f, railTop, 0f),
            l1 + Vec3(0f, railBase, 0f),
            railColor,
            strokeColor = Color(0xFF94A3B8),
        )
        scene.addQuadWorld(
            rPt0 + Vec3(0f, railBase, 0f),
            rPt0 + Vec3(0f, railTop, 0f),
            rPt1 + Vec3(0f, railTop, 0f),
            rPt1 + Vec3(0f, railBase, 0f),
            railColor,
            strokeColor = Color(0xFF94A3B8),
        )
    }

    // Skidmarks on the road surface.
    for (skid in sim.skidMarks) {
        if (skid.z < sim.worldZ - 12f) continue
        val half = 0.14f
        val p = Vec3(skid.x, skid.y, skid.z)
        scene.addQuadWorld(
            p + Vec3(-half, 0f, -0.25f),
            p + Vec3(half, 0f, -0.25f),
            p + Vec3(half, 0f, 0.25f),
            p + Vec3(-half, 0f, 0.25f),
            Color(0xFF090D16).copy(alpha = (skid.intensity * 0.65f).coerceIn(0.15f, 0.7f)),
        )
    }
}

internal fun addObstaclesAndFinishToScene(scene: RenderSceneBuilder, sim: VehicleSimulationState) {
    val stage = sim.stage

    // Escape Finish Arch Gantry.
    val finishS = stage.finishDistanceM
    if (finishS > sim.sDistance - 10f && finishS < sim.sDistance + 185f) {
        val f = TrackSpline.sampleAt(stage, finishS)
        val right = Vec3(cos(f.headingRad), 0f, -sin(f.headingRad))
        val center = Vec3(f.x, f.y, f.z)
        val hw = f.roadHalfWidthM
        val archH = 4.6f
        val postW = 0.45f
        val pillarColor = Color(0xFF10B981)
        // Left pillar.
        addBox3D(scene, center - right * (hw + 0.15f), f.headingRad, postW, archH, postW, pillarColor, Color(0xFF047857))
        // Right pillar.
        addBox3D(scene, center + right * (hw + 0.15f), f.headingRad, postW, archH, postW, pillarColor, Color(0xFF047857))
        // Overhead checkered banner.
        scene.addQuadWorld(
            center - right * hw + Vec3(0f, archH - 1.1f, 0f),
            center + right * hw + Vec3(0f, archH - 1.1f, 0f),
            center + right * hw + Vec3(0f, archH, 0f),
            center - right * hw + Vec3(0f, archH, 0f),
            Color(0xFF059669),
            strokeColor = Color(0xFFECFDF5),
            strokeWidth = 2f,
        )
    }

    // Track obstacles.
    for (obs in stage.obstacles) {
        if (obs.sDistance < sim.sDistance - 6f || obs.sDistance > sim.sDistance + 170f) continue
        val r = TrackSpline.sampleAt(stage, obs.sDistance)
        val right = Vec3(cos(r.headingRad), 0f, -sin(r.headingRad))
        val pos = Vec3(r.x, r.y, r.z) + right * obs.lateralOffset

        when (obs.kind) {
            ObstacleKind.TRAFFIC_CONE -> {
                // Proportional to inspected Kenney cone.glb (0.48 x 0.60 x 0.48 m).
                addBox3D(
                    scene,
                    pos,
                    r.headingRad,
                    width = 0.48f,
                    height = 0.58f,
                    length = 0.48f,
                    topColor = Color(0xFFF97316),
                    sideColor = Color(0xFFEA580C),
                    frontColor = Color(0xFFFB923C),
                )
            }
            ObstacleKind.ROAD_BARRIER -> {
                addBox3D(
                    scene,
                    pos,
                    r.headingRad,
                    width = obs.widthM,
                    height = 1.05f,
                    length = obs.lengthM,
                    topColor = Color(0xFFEF4444),
                    sideColor = Color(0xFFB91C1C),
                    frontColor = Color(0xFFFCA5A5),
                )
            }
            ObstacleKind.STOPPED_CAR -> {
                // Stopped hazard sedan with amber taillights.
                addBox3D(
                    scene,
                    pos,
                    r.headingRad,
                    width = obs.widthM,
                    height = 0.85f,
                    length = obs.lengthM,
                    topColor = Color(0xFF64748B),
                    sideColor = Color(0xFF475569),
                    frontColor = Color(0xFF334155),
                )
                addBox3D(
                    scene,
                    pos + Vec3(0f, 0.82f, 0f),
                    r.headingRad,
                    width = obs.widthM * 0.82f,
                    height = 0.55f,
                    length = obs.lengthM * 0.52f,
                    topColor = Color(0xFF94A3B8),
                    sideColor = Color(0xFF334155),
                    frontColor = Color(0xFF1E293B),
                )
            }
        }
    }
}

internal fun DrawScope.drawWeatherParticles(
    weather: WeatherKind,
    phase: Float,
    speedKmh: Float,
) {
    if (weather == WeatherKind.CLEAR_FROST) return
    val count = if (weather == WeatherKind.BLIZZARD || weather == WeatherKind.HEAVY_RAIN) 42 else 22
    val speedFactor = (1f + speedKmh / 65f)
    for (i in 0 until count) {
        val seed = i * 137.5f
        val xNorm = ((seed * 0.618f + phase * (if (weather == WeatherKind.BLIZZARD) 0.35f else 0.08f)) % 1f)
        val yNorm = ((seed * 0.313f + phase * 0.72f * speedFactor) % 1f)
        val x = xNorm * size.width
        val y = yNorm * size.height
        if (weather == WeatherKind.HEAVY_RAIN) {
            drawLine(
                color = Color(0x55BAE6FD),
                start = Offset(x, y),
                end = Offset(x - 6f, y + 22f),
                strokeWidth = 1.6f,
            )
        } else {
            drawCircle(
                color = Color(0x88F8FAFC),
                radius = 2.2f + (i % 3),
                center = Offset(x, y),
            )
        }
    }
}
