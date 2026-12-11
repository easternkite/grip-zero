package run.thespot.gripzero.engine

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import run.thespot.gripzero.physics.VehicleClass
import run.thespot.gripzero.physics.VehicleSimulationState
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

internal fun modelForVehicleClass(vehicleClass: VehicleClass): BakedVehicleModel = when (vehicleClass) {
    VehicleClass.SEDAN -> BakedMeshes3D.sedan
    VehicleClass.SPORTS_COUPE -> BakedMeshes3D.sportsCoupe
    VehicleClass.SUV -> BakedMeshes3D.suv
    VehicleClass.BUS -> BakedMeshes3D.bus
}

/**
 * Renders a complete baked 3D [BakedSubMesh] in world space with arbitrary Euler rotation
 * (local spin X, steer yaw Y, body roll Z / pitch X / yaw Y) and optional tint overrides.
 */
internal fun addBakedSubMeshToScene(
    scene: RenderSceneBuilder,
    mesh: BakedSubMesh,
    worldOrigin: Vec3,
    scaleX: Float,
    scaleY: Float,
    scaleZ: Float,
    yawRad: Float,
    pitchRad: Float = 0f,
    rollRad: Float = 0f,
    localSpinXRad: Float = 0f,
    localSteerYRad: Float = 0f,
    bodyPaintOverride: Color? = null,
    cullBackfaces: Boolean = true,
    shininess: Float = 28f,
    specStrength: Float = 0.24f,
) {
    val cosSpin = cos(localSpinXRad)
    val sinSpin = sin(localSpinXRad)
    val cosSteer = cos(localSteerYRad)
    val sinSteer = sin(localSteerYRad)
    val cosR = cos(rollRad)
    val sinR = sin(rollRad)
    val cosP = cos(pitchRad)
    val sinP = sin(pitchRad)
    val cosY = cos(yawRad)
    val sinY = sin(yawRad)

    fun xformPoint(lx: Float, ly: Float, lz: Float): Vec3 {
        // 1. Scale to target proportions.
        var x = lx * scaleX
        var y = ly * scaleY
        var z = lz * scaleZ

        // 2. Wheel rolling spin around local X.
        if (localSpinXRad != 0f) {
            val ys = y * cosSpin - z * sinSpin
            val zs = y * sinSpin + z * cosSpin
            y = ys
            z = zs
        }

        // 3. Front wheel steering pivot around local Y.
        if (localSteerYRad != 0f) {
            val xs = x * cosSteer + z * sinSteer
            val zs = -x * sinSteer + z * cosSteer
            x = xs
            z = zs
        }

        // 4. Vehicle suspension roll & pitch.
        if (rollRad != 0f) {
            val xr = x * cosR - y * sinR
            val yr = x * sinR + y * cosR
            x = xr
            y = yr
        }
        if (pitchRad != 0f) {
            val yp = y * cosP - z * sinP
            val zp = y * sinP + z * cosP
            y = yp
            z = zp
        }

        // 5. World heading yaw.
        val xw = x * cosY + z * sinY
        val zw = -x * sinY + z * cosY
        return Vec3(worldOrigin.x + xw, worldOrigin.y + y, worldOrigin.z + zw)
    }

    fun xformNormal(nx: Float, ny: Float, nz: Float): Vec3 {
        var x = nx
        var y = ny
        var z = nz
        if (localSpinXRad != 0f) {
            val ys = y * cosSpin - z * sinSpin
            val zs = y * sinSpin + z * cosSpin
            y = ys
            z = zs
        }
        if (localSteerYRad != 0f) {
            val xs = x * cosSteer + z * sinSteer
            val zs = -x * sinSteer + z * cosSteer
            x = xs
            z = zs
        }
        if (rollRad != 0f) {
            val xr = x * cosR - y * sinR
            val yr = x * sinR + y * cosR
            x = xr
            y = yr
        }
        if (pitchRad != 0f) {
            val yp = y * cosP - z * sinP
            val zp = y * sinP + z * cosP
            y = yp
            z = zp
        }
        val xw = x * cosY + z * sinY
        val zw = -x * sinY + z * cosY
        return Vec3(xw, y, zw)
    }

    val vCount = mesh.vx.size
    val worldPts = Array(vCount) { i ->
        xformPoint(mesh.vx[i], mesh.vy[i], mesh.vz[i])
    }

    val tCount = mesh.triCount
    for (t in 0 until tCount) {
        val p0 = worldPts[mesh.i0[t]]
        val p1 = worldPts[mesh.i1[t]]
        val p2 = worldPts[mesh.i2[t]]
        val n = xformNormal(mesh.nx[t], mesh.ny[t], mesh.nz[t])
        val baseCol = bodyPaintOverride?.let { overrideCol ->
            val orig = mesh.baseColors[t]
            // Replace Kenney's orange/red/teal primary paint hues while preserving glass/chrome/dark trim.
            if (isPaintColor(orig)) overrideCol else orig
        } ?: mesh.baseColors[t]

        scene.addWorldTriangle(
            p0 = p0,
            p1 = p1,
            p2 = p2,
            worldNormal = n,
            baseColor = baseCol,
            shininess = shininess,
            specStrength = specStrength,
            cullBackfaces = cullBackfaces,
        )
    }
}

private fun isPaintColor(c: Color): Boolean {
    val maxC = maxOf(c.red, maxOf(c.green, c.blue))
    val minC = minOf(c.red, minOf(c.green, c.blue))
    val sat = if (maxC > 0.05f) (maxC - minC) / maxC else 0f
    // Exclude dark grays/glass/trim and bright pure taillights (red dominant with low blue/green).
    return sat > 0.35f && maxC > 0.32f && !(c.red > 0.72f && c.green < 0.25f && c.blue < 0.25f)
}

internal fun addVehicleMesh3D(
    scene: RenderSceneBuilder,
    sim: VehicleSimulationState,
    showVectors: Boolean,
    wheelSpinRad: Float,
) {
    val spec = sim.stage.vehicle
    val model = modelForVehicleClass(spec.vehicleClass)
    val sx = spec.widthM / model.bboxWidth
    val sy = spec.heightM / model.bboxHeight
    val sz = spec.lengthM / model.bboxLength

    val pos = Vec3(sim.worldX, sim.worldY, sim.worldZ)
    val yaw = sim.worldHeadingRad
    val sinY = sin(yaw)
    val cosY = cos(yaw)
    val right = Vec3(cosY, 0f, -sinY)
    val fwd = Vec3(sinY, 0f, cosY)

    // Layered soft ground contact shadow directly beneath vehicle.
    val shW = spec.widthM * 0.56f
    val shL = spec.lengthM * 0.53f
    scene.addQuadWorld(
        pos + Vec3(0f, 0.024f, 0f) - right * shW - fwd * shL,
        pos + Vec3(0f, 0.024f, 0f) + right * shW - fwd * shL,
        pos + Vec3(0f, 0.024f, 0f) + right * shW + fwd * shL,
        pos + Vec3(0f, 0.024f, 0f) - right * shW + fwd * shL,
        Color(0x99020617),
        unlit = true,
        depthBias = 0.35f,
    )

    // Render chassis body with suspension roll & pitch.
    val paintColor = Color(spec.bodyColorHex)
    addBakedSubMeshToScene(
        scene = scene,
        mesh = model.body,
        worldOrigin = pos,
        scaleX = sx,
        scaleY = sy,
        scaleZ = sz,
        yawRad = yaw,
        pitchRad = sim.pitchRad,
        rollRad = sim.rollRad,
        bodyPaintOverride = paintColor,
        cullBackfaces = true,
        shininess = 36f,
        specStrength = 0.35f,
    )

    // Render 4 wheels at their exact glTF anchors with rolling spin and front steering pivot.
    fun anchorWorld(a: Vec3): Vec3 =
        pos + right * (a.x * sx) + Vec3(0f, a.y * sy, 0f) + fwd * (a.z * sz)

    val frontWheelTint = when {
        sim.frontLocked -> Color(0xFFEF4444)
        sim.frontSpinning -> Color(0xFFF59E0B)
        else -> null
    }
    val rearWheelTint = when {
        sim.rearLocked -> Color(0xFFEF4444)
        sim.rearSpinning -> Color(0xFFF59E0B)
        else -> null
    }

    addBakedSubMeshToScene(
        scene = scene,
        mesh = model.wheelLeftMesh,
        worldOrigin = anchorWorld(model.flAnchor),
        scaleX = sx,
        scaleY = sy,
        scaleZ = sz,
        yawRad = yaw,
        localSpinXRad = wheelSpinRad,
        localSteerYRad = sim.steerAngleRad,
        bodyPaintOverride = frontWheelTint,
        cullBackfaces = true,
        shininess = 14f,
        specStrength = 0.12f,
    )
    addBakedSubMeshToScene(
        scene = scene,
        mesh = model.wheelRightMesh,
        worldOrigin = anchorWorld(model.frAnchor),
        scaleX = sx,
        scaleY = sy,
        scaleZ = sz,
        yawRad = yaw,
        localSpinXRad = wheelSpinRad,
        localSteerYRad = sim.steerAngleRad,
        bodyPaintOverride = frontWheelTint,
        cullBackfaces = true,
        shininess = 14f,
        specStrength = 0.12f,
    )
    addBakedSubMeshToScene(
        scene = scene,
        mesh = model.wheelLeftMesh,
        worldOrigin = anchorWorld(model.blAnchor),
        scaleX = sx,
        scaleY = sy,
        scaleZ = sz,
        yawRad = yaw,
        localSpinXRad = wheelSpinRad,
        bodyPaintOverride = rearWheelTint,
        cullBackfaces = true,
        shininess = 14f,
        specStrength = 0.12f,
    )
    addBakedSubMeshToScene(
        scene = scene,
        mesh = model.wheelRightMesh,
        worldOrigin = anchorWorld(model.brAnchor),
        scaleX = sx,
        scaleY = sy,
        scaleZ = sz,
        yawRad = yaw,
        localSpinXRad = wheelSpinRad,
        bodyPaintOverride = rearWheelTint,
        cullBackfaces = true,
        shininess = 14f,
        specStrength = 0.12f,
    )

    // Subtle slip vector indicator above roof when sliding significantly.
    if (showVectors && abs(sim.slipAngleDeg) > 9f) {
        val indicatorColor = if (sim.handlingState.isHazard) Color(0xFFEF4444) else Color(0xFF38BDF8)
        val slipDir = if (sim.slipAngleDeg > 0f) 1f else -1f
        val topAnchor = pos + Vec3(0f, spec.heightM + 0.35f, 0f)
        scene.addQuadWorld(
            topAnchor,
            topAnchor + right * (slipDir * 0.9f),
            topAnchor + right * (slipDir * 0.9f) + Vec3(0f, 0.12f, 0f),
            topAnchor + Vec3(0f, 0.12f, 0f),
            indicatorColor,
            unlit = true,
        )
    }
}

internal fun DrawScope.drawVehicleLightBlooms(
    camera: Camera3D,
    sim: VehicleSimulationState,
) {
    val spec = sim.stage.vehicle
    val pos = Vec3(sim.worldX, sim.worldY, sim.worldZ)
    val yaw = sim.worldHeadingRad
    val right = Vec3(cos(yaw), 0f, -sin(yaw))
    val fwd = Vec3(sin(yaw), 0f, cos(yaw))

    val brakeActive = sim.brakeApplied > 0.05f || sim.frontLocked || sim.rearLocked
    val rearBase = pos - fwd * (spec.lengthM * 0.49f) + Vec3(0f, spec.heightM * 0.42f, 0f)
    val glowRadius = if (brakeActive) 34f else 18f
    val glowAlpha = if (brakeActive) 0.85f else 0.45f

    for (side in listOf(-1f, 1f)) {
        val lightWorld = rearBase + right * (side * spec.widthM * 0.33f)
        val pt = camera.projectWorld(lightWorld, size.width, size.height) ?: continue
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(
                    Color(0xFFFF4D4D).copy(alpha = glowAlpha),
                    Color(0xFFDC2626).copy(alpha = glowAlpha * 0.35f),
                    Color.Transparent,
                ),
                center = pt,
                radius = glowRadius,
            ),
            radius = glowRadius,
            center = pt,
        )
    }
}

internal fun addBox3D(
    scene: RenderSceneBuilder,
    baseCenter: Vec3,
    yawRad: Float,
    width: Float,
    height: Float,
    length: Float,
    topColor: Color,
    sideColor: Color,
    frontColor: Color = sideColor,
    unlit: Boolean = false,
) {
    val hw = width * 0.5f
    val hl = length * 0.5f
    val cosY = cos(yawRad)
    val sinY = sin(yawRad)

    fun pt(lx: Float, ly: Float, lz: Float): Vec3 = Vec3(
        baseCenter.x + lx * cosY + lz * sinY,
        baseCenter.y + ly,
        baseCenter.z - lx * sinY + lz * cosY,
    )

    val bfl = pt(-hw, 0f, hl)
    val bfr = pt(hw, 0f, hl)
    val brr = pt(hw, 0f, -hl)
    val brl = pt(-hw, 0f, -hl)
    val tfl = pt(-hw, height, hl)
    val tfr = pt(hw, height, hl)
    val trr = pt(hw, height, -hl)
    val trl = pt(-hw, height, -hl)

    scene.addQuadWorld(tfl, trl, trr, tfr, topColor, unlit = unlit, cullBackfaces = true)
    scene.addQuadWorld(brl, bfl, tfl, trl, sideColor, unlit = unlit, cullBackfaces = true)
    scene.addQuadWorld(bfr, brr, trr, tfr, sideColor, unlit = unlit, cullBackfaces = true)
    scene.addQuadWorld(brr, brl, trl, trr, frontColor, unlit = unlit, cullBackfaces = true)
    scene.addQuadWorld(bfl, bfr, tfr, tfl, frontColor, unlit = unlit, cullBackfaces = true)
}
