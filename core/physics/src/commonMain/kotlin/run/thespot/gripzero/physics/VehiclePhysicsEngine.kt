package run.thespot.gripzero.physics

import kotlinx.serialization.Serializable
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

/** Driver inputs sent to the physics simulator each frame. */
data class DriverInput(
    val steer: Float = 0f,       // -1f (left) .. +1f (right)
    val throttle: Float = 0f,    // 0f .. 1f
    val brake: Float = 0f,       // 0f .. 1f
)

/** Real-time handling diagnostic state computed from tire saturation & slip angles. */
@Serializable
enum class HandlingState(val labelKo: String, val isHazard: Boolean) {
    GRIP("정상 그립", false),
    COAST_NEUTRAL("중립(N) 조향 확보", false),
    ENGINE_BRAKE("엔진 브레이크 감속", false),
    UNDERSTEER("언더스티어!", true),
    OVERSTEER("오버스티어!", true),
    WHEEL_LOCK("브레이크 잠김 (LOCK)", true),
    WHEEL_SPIN("구동륜 헛바퀴 (SPIN)", true),
}

@Serializable
enum class AccidentReason(val titleKo: String) {
    GUARDRAIL_CRASH("가드레일 충돌"),
    OBSTACLE_COLLISION("장애물 추돌"),
    SPINOUT("차량 스핀아웃"),
}

sealed interface StageOutcome {
    data object Running : StageOutcome
    data class Cleared(
        val stars: Int,
        val elapsedSec: Float,
        val peakSlipDeg: Float,
        val lockupSec: Float,
        val grazeCount: Int,
        val diagnosisKo: String,
    ) : StageOutcome

    data class Failed(
        val reason: AccidentReason,
        val elapsedSec: Float,
        val diagnosisKo: String,
    ) : StageOutcome
}

data class SkidPoint(
    val x: Float,
    val y: Float,
    val z: Float,
    val intensity: Float,
)

/** Complete mutable-free snapshot emitted at 60Hz for rendering and HUD. */
data class VehicleSimulationState(
    val stage: StageDefinition,
    val elapsedSec: Float,
    val sDistance: Float,
    val lateralOffset: Float,
    val relHeadingRad: Float,
    val worldX: Float,
    val worldY: Float,
    val worldZ: Float,
    val worldHeadingRad: Float,
    val vxMs: Float,
    val vyMs: Float,
    val yawRateRad: Float,
    val steerAngleRad: Float,
    val rollRad: Float,
    val pitchRad: Float,
    val transmission: TransmissionState,
    val currentSurface: SurfaceType,
    val frontGripRatio: Float,
    val rearGripRatio: Float,
    val frontLocked: Boolean,
    val rearLocked: Boolean,
    val frontSpinning: Boolean,
    val rearSpinning: Boolean,
    val slipAngleDeg: Float,
    val handlingState: HandlingState,
    val activeCoachingTipKo: String,
    val peakSlipDeg: Float,
    val lockupDurationSec: Float,
    val grazeCount: Int,
    val hitObstacleIds: Set<String>,
    val skidMarks: List<SkidPoint>,
    val impactShake: Float,
    val outcome: StageOutcome,
    val throttleApplied: Float = 0f,
    val brakeApplied: Float = 0f,
) {
    val speedKmh: Float
        get() = sqrt(vxMs * vxMs + vyMs * vyMs) * 3.6f

    val progressFraction: Float
        get() = (sDistance / stage.finishDistanceM).coerceIn(0f, 1f)
}

class VehiclePhysicsEngine(
    private val stage: StageDefinition,
) {
    private var state: VehicleSimulationState = createInitialState(stage)

    fun currentState(): VehicleSimulationState = state

    fun reset(): VehicleSimulationState {
        state = createInitialState(stage)
        return state
    }

    fun setTransmissionMode(mode: TransmissionMode): VehicleSimulationState {
        val currentTx = state.transmission
        if (currentTx.mode == mode) return state
        val newSelector = when (mode) {
            TransmissionMode.AUTO -> if (currentTx.selector == GearPosition.N || currentTx.selector == GearPosition.R) {
                currentTx.selector
            } else {
                GearPosition.D
            }
            TransmissionMode.MANUAL -> GearPosition.manualGear(currentTx.activeForwardGear)
        }
        state = state.copy(
            transmission = currentTx.copy(mode = mode, selector = newSelector),
        )
        return state
    }

    fun selectGear(position: GearPosition): VehicleSimulationState {
        val newMode = if (position.isManual) TransmissionMode.MANUAL else state.transmission.mode
        val forwardIdx = position.forwardGearIndex ?: state.transmission.activeForwardGear
        state = state.copy(
            transmission = state.transmission.copy(
                mode = newMode,
                selector = position,
                activeForwardGear = forwardIdx,
            ),
        )
        return state
    }

    fun shiftUp(): VehicleSimulationState {
        val tx = state.transmission
        val next = (tx.activeForwardGear + 1).coerceAtMost(stage.vehicle.gearRatios.size)
        return selectGear(GearPosition.manualGear(next))
    }

    fun shiftDown(): VehicleSimulationState {
        val tx = state.transmission
        val next = (tx.activeForwardGear - 1).coerceAtLeast(1)
        return selectGear(GearPosition.manualGear(next))
    }

    fun step(input: DriverInput, dt: Float = FIXED_DT): VehicleSimulationState {
        if (state.outcome != StageOutcome.Running) return state

        val spec = stage.vehicle
        val steerInput = input.steer.coerceIn(-1f, 1f)
        val throttle = input.throttle.coerceIn(0f, 1f)
        val brake = input.brake.coerceIn(0f, 1f)

        val road = TrackSpline.sampleAt(stage, state.sDistance)
        val mu = road.surface.frictionMu
        val targetSteer = steerInput * spec.maxSteerAngleRad
        // Heavy bus steers slightly slower than nimble coupe.
        val steerRate = if (spec.vehicleClass == VehicleClass.BUS) 4.5f else 7.5f
        val steerAngle = state.steerAngleRad + (targetSteer - state.steerAngleRad) * (steerRate * dt).coerceAtMost(1f)

        // Update transmission & engine braking.
        val tx = TransmissionLogic.stepTransmission(state.transmission, state.vxMs, throttle, spec)

        // Normal axle loads with longitudinal load transfer from previous step's accel.
        val weightN = spec.massKg * GRAVITY
        val estLongAccel = ((throttle * 3.5f) - (brake * 6.5f)).coerceIn(-8f, 6f)
        val loadTransferN = (spec.massKg * estLongAccel * spec.cgHeightM / spec.wheelbaseM)
            .coerceIn(-weightN * 0.25f, weightN * 0.25f)
        val frontNormalN = (weightN * spec.frontWeightRatio - loadTransferN).coerceAtLeast(weightN * 0.15f)
        val rearNormalN = (weightN * (1f - spec.frontWeightRatio) + loadTransferN).coerceAtLeast(weightN * 0.15f)

        // Longitudinal engine force at wheels.
        val activeRatio = spec.gearRatios[(tx.activeForwardGear - 1).coerceIn(0, spec.gearRatios.lastIndex)] *
            spec.finalDriveRatio
        val wheelRadius = if (spec.vehicleClass == VehicleClass.BUS) 0.48f else 0.34f
        val driveForceTotal = when (tx.selector) {
            GearPosition.P -> 0f
            GearPosition.N -> 0f
            GearPosition.R -> -throttle * spec.maxEngineTorqueNm * activeRatio / wheelRadius * 0.45f
            else -> throttle * spec.maxEngineTorqueNm * activeRatio / wheelRadius * 0.55f
        }

        // Hydraulic brake demand split 65% front / 35% rear, plus engine braking on driven axle(s).
        val brakeTotalN = if (tx.selector == GearPosition.P) spec.maxBrakeForceN else brake * spec.maxBrakeForceN
        val frontBrakeDemand = brakeTotalN * 0.64f + tx.engineBrakeForceN * spec.frontTorqueShare
        val rearBrakeDemand = brakeTotalN * 0.36f + tx.engineBrakeForceN * spec.rearTorqueShare

        val frontDriveDemand = driveForceTotal * spec.frontTorqueShare
        val rearDriveDemand = driveForceTotal * spec.rearTorqueShare

        val frontMaxGripN = mu * frontNormalN
        val rearMaxGripN = mu * rearNormalN

        // Lockup check: hydraulic braking above 92% of mu*N locks the wheels; pure engine braking
        // keeps slight ABS-like modulation unless violently shift-locked on high RPM RWD.
        val frontHydraulicLock = brake > 0.06f && (brakeTotalN * 0.64f) > frontMaxGripN * 0.92f
        val rearHydraulicLock = brake > 0.06f && (brakeTotalN * 0.36f) > rearMaxGripN * 0.92f
        val shiftLockedRear = tx.shiftLockImpulse > 0.45f && spec.drivetrain == Drivetrain.RWD && mu < 0.4f

        val frontLocked = frontHydraulicLock
        val rearLocked = rearHydraulicLock || shiftLockedRear

        val frontSpinning = abs(frontDriveDemand) > frontMaxGripN * 0.98f && throttle > 0.12f
        val rearSpinning = abs(rearDriveDemand) > rearMaxGripN * 0.98f && throttle > 0.12f

        // Effective longitudinal forces (clipped by friction limit).
        val fxFrontDrive = if (frontDriveDemand >= 0f) {
            minOf(frontDriveDemand, frontMaxGripN * 0.92f)
        } else {
            maxOf(frontDriveDemand, -frontMaxGripN * 0.92f)
        }
        val fxRearDrive = if (rearDriveDemand >= 0f) {
            minOf(rearDriveDemand, rearMaxGripN * 0.92f)
        } else {
            maxOf(rearDriveDemand, -rearMaxGripN * 0.92f)
        }

        val speedSign = if (state.vxMs >= 0.1f) 1f else if (state.vxMs <= -0.1f) -1f else 0f
        val frontBrakeActual = if (speedSign != 0f) {
            val capped = minOf(frontBrakeDemand, frontMaxGripN * (if (frontLocked) 0.78f else 0.90f))
            -speedSign * capped
        } else {
            0f
        }
        val rearBrakeActual = if (speedSign != 0f) {
            val capped = minOf(rearBrakeDemand, rearMaxGripN * (if (rearLocked) 0.78f else 0.90f))
            -speedSign * capped
        } else {
            0f
        }

        val fxFront = fxFrontDrive + frontBrakeActual
        val fxRear = fxRearDrive + rearBrakeActual

        // Kamm's friction circle: remaining lateral grip capacity after longitudinal force is used.
        val frontLatCapBase = sqrt((frontMaxGripN * frontMaxGripN - fxFront * fxFront).coerceAtLeast(0f))
        val rearLatCapBase = sqrt((rearMaxGripN * rearMaxGripN - fxRear * fxRear).coerceAtLeast(0f))

        // Locked or spinning tires lose dramatic lateral cornering force!
        val frontLatPenalty = when {
            frontLocked -> 0.14f
            frontSpinning -> 0.28f
            else -> 1.0f
        }
        val rearLatPenalty = when {
            rearLocked -> 0.18f
            rearSpinning -> 0.24f
            else -> 1.0f
        }

        val frontLatMax = frontLatCapBase * frontLatPenalty
        val rearLatMax = rearLatCapBase * rearLatPenalty

        val a = spec.wheelbaseM * (1f - spec.frontWeightRatio)
        val b = spec.wheelbaseM * spec.frontWeightRatio

        val safeVx = state.vxMs.coerceAtLeast(1.8f)
        val alphaFront = if (state.vxMs > 0.6f) {
            atan2(state.vyMs + a * state.yawRateRad, safeVx) - steerAngle
        } else {
            0f
        }
        val alphaRear = if (state.vxMs > 0.6f) {
            atan2(state.vyMs - b * state.yawRateRad, safeVx)
        } else {
            0f
        }

        // Simplified Pacejka lateral curve.
        val stiffnessB = if (road.surface == SurfaceType.BLACK_ICE) 5.2f else 8.4f
        val shapeC = 1.35f
        val fyFront = -frontLatMax * sin(shapeC * atan(stiffnessB * alphaFront))
        val fyRear = -rearLatMax * sin(shapeC * atan(stiffnessB * alphaRear))

        // Gravity on slope & aerodynamic/rolling drag.
        val slopeAngle = atan(road.slopeGrade)
        val fGravityLong = -spec.massKg * GRAVITY * sin(slopeAngle)
        val fDrag = -0.35f * state.vxMs * abs(state.vxMs) - spec.massKg * 0.012f * state.vxMs

        // Total longitudinal & lateral forces in vehicle body frame.
        val totalFx = fxFront * cos(steerAngle) - fyFront * sin(steerAngle) + fxRear + fGravityLong + fDrag
        val totalFy = fyFront * cos(steerAngle) + fxFront * sin(steerAngle) + fyRear

        // Yaw torque around CG.
        val yawTorque = a * (fyFront * cos(steerAngle) + fxFront * sin(steerAngle)) - b * fyRear -
            state.yawRateRad * spec.yawInertiaKgM2 * (0.28f + 0.32f * mu)

        val ax = totalFx / spec.massKg
        val ay = totalFy / spec.massKg + state.vxMs * state.yawRateRad // centripetal term? Wait: body-frame kinematics:
        // In rotating body frame: dv_x/dt = Fx/m + vy*r, dv_y/dt = Fy/m - vx*r!
        val dvx = ax + state.vyMs * state.yawRateRad
        val dvy = (totalFy / spec.massKg) - state.vxMs * state.yawRateRad
        val dYaw = yawTorque / spec.yawInertiaKgM2

        var newVx = (state.vxMs + dvx * dt).coerceIn(0f, 52f)
        val newVy = (state.vyMs + dvy * dt).coerceIn(-25f, 25f)
        val newYawRate = (state.yawRateRad + dYaw * dt).coerceIn(-3.5f, 3.5f)
        if (newVx < 0.05f && throttle < 0.05f && road.slopeGrade >= -0.005f) {
            newVx = 0f
        }

        // Integrate road-relative coordinates.
        val nextRelHeading = state.relHeadingRad + (newYawRate - road.curvature * newVx) * dt
        val ds = (newVx * cos(nextRelHeading) - newVy * sin(nextRelHeading)) * dt
        val dLat = (newVx * sin(nextRelHeading) + newVy * cos(nextRelHeading)) * dt

        val newS = state.sDistance + ds
        var newLat = state.lateralOffset + dLat
        var finalRelHeading = nextRelHeading
        var finalVy = newVy
        var finalYawRate = newYawRate
        var grazeCount = state.grazeCount
        var impactShake = (state.impactShake - dt * 3.0f).coerceAtLeast(0f)

        val updatedRoad = TrackSpline.sampleAt(stage, newS)
        val halfVehicleW = spec.widthM * 0.5f
        val maxLateral = updatedRoad.roadHalfWidthM - halfVehicleW

        var outcome: StageOutcome = StageOutcome.Running

        // Guardrail check.
        if (abs(newLat) > maxLateral) {
            val lateralImpactSpeed = abs(dLat / dt)
            val isHardImpact = lateralImpactSpeed > 4.2f || abs(finalRelHeading) > 0.58f
            if (isHardImpact) {
                outcome = StageOutcome.Failed(
                    reason = AccidentReason.GUARDRAIL_CRASH,
                    elapsedSec = state.elapsedSec + dt,
                    diagnosisKo = buildFailureDiagnosis(
                        reason = AccidentReason.GUARDRAIL_CRASH,
                        surface = updatedRoad.surface,
                        frontLocked = frontLocked,
                        rearLocked = rearLocked,
                        slipDeg = abs(atan2(newVy, safeVx) * 180f / PI.toFloat()),
                        stage = stage,
                    ),
                )
            } else {
                // Glancing guardrail scrape: bounce gently back into lane and record graze.
                newLat = newLat.coerceIn(-maxLateral, maxLateral)
                finalVy *= -0.25f
                finalYawRate *= 0.4f
                finalRelHeading *= 0.65f
                newVx *= 0.88f
                grazeCount += 1
                impactShake = 0.7f
                if (grazeCount >= 4) {
                    outcome = StageOutcome.Failed(
                        reason = AccidentReason.GUARDRAIL_CRASH,
                        elapsedSec = state.elapsedSec + dt,
                        diagnosisKo = "가드레일 연속 접촉으로 차체가 통제 불능 상태가 되었습니다. 진입 속도를 줄이고 조향을 부드럽게 유지하세요.",
                    )
                }
            }
        }

        // Obstacle collision check.
        val hitIds = state.hitObstacleIds.toMutableSet()
        if (outcome == StageOutcome.Running) {
            for (obs in stage.obstacles) {
                if (obs.id in hitIds) continue
                val dz = abs(newS - obs.sDistance)
                val dx = abs(newLat - obs.lateralOffset)
                if (dz < (spec.lengthM * 0.45f + obs.lengthM * 0.5f) &&
                    dx < (halfVehicleW * 0.85f + obs.widthM * 0.5f)
                ) {
                    hitIds.add(obs.id)
                    impactShake = 0.9f
                    if (obs.kind.isFatalCollision) {
                        outcome = StageOutcome.Failed(
                            reason = AccidentReason.OBSTACLE_COLLISION,
                            elapsedSec = state.elapsedSec + dt,
                            diagnosisKo = buildFailureDiagnosis(
                                reason = AccidentReason.OBSTACLE_COLLISION,
                                surface = updatedRoad.surface,
                                frontLocked = frontLocked,
                                rearLocked = rearLocked,
                                slipDeg = abs(atan2(newVy, safeVx) * 180f / PI.toFloat()),
                                stage = stage,
                            ),
                        )
                        break
                    } else {
                        grazeCount += 1
                        newVx *= 0.93f
                    }
                }
            }
        }

        // Spinout check.
        val relHeadingDeg = abs(finalRelHeading * 180f / PI.toFloat())
        if (outcome == StageOutcome.Running && relHeadingDeg > 102f) {
            outcome = StageOutcome.Failed(
                reason = AccidentReason.SPINOUT,
                elapsedSec = state.elapsedSec + dt,
                diagnosisKo = buildFailureDiagnosis(
                    reason = AccidentReason.SPINOUT,
                    surface = updatedRoad.surface,
                    frontLocked = frontLocked,
                    rearLocked = rearLocked,
                    slipDeg = abs(atan2(newVy, safeVx) * 180f / PI.toFloat()),
                    stage = stage,
                ),
            )
        }

        // World 3D coordinates derived cleanly from road spline + lateral offset.
        val rightX = cos(updatedRoad.headingRad)
        val rightZ = -sin(updatedRoad.headingRad)
        val worldX = updatedRoad.x + rightX * newLat
        val worldZ = updatedRoad.z + rightZ * newLat
        val worldY = updatedRoad.y
        val worldHeading = updatedRoad.headingRad + finalRelHeading

        // Body roll & pitch visuals.
        val targetRoll = ((totalFy / spec.massKg) / GRAVITY * 0.11f / spec.rollStiffness).coerceIn(-0.18f, 0.18f)
        val targetPitch = (-ax / GRAVITY * 0.045f).coerceIn(-0.08f, 0.08f)
        val rollRad = state.rollRad + (targetRoll - state.rollRad) * 0.22f
        val pitchRad = state.pitchRad + (targetPitch - state.pitchRad) * 0.22f

        val slipAngleDeg = if (newVx > 2f) atan2(finalVy, newVx) * 180f / PI.toFloat() else 0f
        val absSlip = abs(slipAngleDeg)
        val frontSlipDeg = abs(alphaFront * 180f / PI.toFloat())
        val rearSlipDeg = abs(alphaRear * 180f / PI.toFloat())

        val frontGripRatio = if (frontMaxGripN > 1f) (frontLatMax / frontMaxGripN).coerceIn(0f, 1f) else 0f
        val rearGripRatio = if (rearMaxGripN > 1f) (rearLatMax / rearMaxGripN).coerceIn(0f, 1f) else 0f

        val handlingState = classifyHandling(
            tx = tx,
            frontLocked = frontLocked,
            rearLocked = rearLocked,
            frontSpinning = frontSpinning,
            rearSpinning = rearSpinning,
            frontSlipDeg = frontSlipDeg,
            rearSlipDeg = rearSlipDeg,
            absSlipDeg = absSlip,
            steerInput = steerInput,
        )

        val peakSlip = maxOf(state.peakSlipDeg, absSlip)
        val lockDuration = state.lockupDurationSec + if (frontLocked || rearLocked || frontSpinning || rearSpinning) dt else 0f
        val newElapsed = state.elapsedSec + dt

        // Skidmarks when slipping or locked.
        val skids = if (absSlip > 7.5f || frontLocked || rearLocked || rearSpinning) {
            val intensity = ((absSlip / 22f).coerceIn(0.25f, 1f))
            val halfTrack = spec.trackWidthM * 0.46f
            val rearOffset = -spec.wheelbaseM * 0.45f
            val sinH = sin(worldHeading)
            val cosH = cos(worldHeading)
            val rx = worldX + sinH * rearOffset
            val rz = worldZ + cosH * rearOffset
            val leftSkid = SkidPoint(rx - cosH * halfTrack, worldY + 0.03f, rz + sinH * halfTrack, intensity)
            val rightSkid = SkidPoint(rx + cosH * halfTrack, worldY + 0.03f, rz - sinH * halfTrack, intensity)
            (state.skidMarks + leftSkid + rightSkid).takeLast(220)
        } else {
            state.skidMarks
        }

        // Finish line evaluation.
        if (outcome == StageOutcome.Running && newS >= stage.finishDistanceM) {
            outcome = StarRatingEvaluator.evaluateClear(
                stage = stage,
                elapsedSec = newElapsed,
                peakSlipDeg = peakSlip,
                lockupDurationSec = lockDuration,
                grazeCount = grazeCount,
            )
        }

        val coachingTip = buildCoachingTip(
            stage = stage,
            surface = updatedRoad.surface,
            handlingState = handlingState,
            slipDeg = slipAngleDeg,
            speedKmh = newVx * 3.6f,
            slopeGrade = updatedRoad.slopeGrade,
            tx = tx,
        )

        state = state.copy(
            elapsedSec = newElapsed,
            sDistance = newS,
            lateralOffset = newLat,
            relHeadingRad = finalRelHeading,
            worldX = worldX,
            worldY = worldY,
            worldZ = worldZ,
            worldHeadingRad = worldHeading,
            vxMs = newVx,
            vyMs = finalVy,
            yawRateRad = finalYawRate,
            steerAngleRad = steerAngle,
            rollRad = rollRad,
            pitchRad = pitchRad,
            transmission = tx,
            currentSurface = updatedRoad.surface,
            frontGripRatio = frontGripRatio,
            rearGripRatio = rearGripRatio,
            frontLocked = frontLocked,
            rearLocked = rearLocked,
            frontSpinning = frontSpinning,
            rearSpinning = rearSpinning,
            slipAngleDeg = slipAngleDeg,
            handlingState = handlingState,
            activeCoachingTipKo = coachingTip,
            peakSlipDeg = peakSlip,
            lockupDurationSec = lockDuration,
            grazeCount = grazeCount,
            hitObstacleIds = hitIds,
            skidMarks = skids,
            impactShake = impactShake,
            outcome = outcome,
            throttleApplied = throttle,
            brakeApplied = brake,
        )
        return state
    }

    private fun classifyHandling(
        tx: TransmissionState,
        frontLocked: Boolean,
        rearLocked: Boolean,
        frontSpinning: Boolean,
        rearSpinning: Boolean,
        frontSlipDeg: Float,
        rearSlipDeg: Float,
        absSlipDeg: Float,
        steerInput: Float,
    ): HandlingState = when {
        frontLocked || rearLocked -> HandlingState.WHEEL_LOCK
        frontSpinning || rearSpinning -> HandlingState.WHEEL_SPIN
        rearSlipDeg > frontSlipDeg + 4.5f && absSlipDeg > 7f -> HandlingState.OVERSTEER
        frontSlipDeg > rearSlipDeg + 4.5f && abs(steerInput) > 0.25f -> HandlingState.UNDERSTEER
        tx.selector == GearPosition.N -> HandlingState.COAST_NEUTRAL
        tx.engineBrakeForceN > 450f -> HandlingState.ENGINE_BRAKE
        else -> HandlingState.GRIP
    }

    private fun buildCoachingTip(
        stage: StageDefinition,
        surface: SurfaceType,
        handlingState: HandlingState,
        slipDeg: Float,
        speedKmh: Float,
        slopeGrade: Float,
        tx: TransmissionState,
    ): String = when (handlingState) {
        HandlingState.WHEEL_LOCK -> "바퀴 잠김! 브레이크에서 발을 떼고 N(중립) 또는 수동 M2로 조향을 확보하세요."
        HandlingState.WHEEL_SPIN -> "타이어 헛바퀴! 악셀을 줄여 구동륜 그립을 회복하세요."
        HandlingState.OVERSTEER -> if (slipDeg < 0f) {
            "오버스티어! 왼쪽(◀)으로 카운터스티어하고 급브레이크는 피하세요."
        } else {
            "오버스티어! 오른쪽(▶)으로 카운터스티어하며 부드럽게 복구하세요."
        }
        HandlingState.UNDERSTEER -> "언더스티어! 악셀을 떼고 저단 변속(M2)으로 앞바퀴 하중을 실어주세요."
        HandlingState.ENGINE_BRAKE -> "수동 엔진브레이크 작동 중 (${tx.displayLabel}) — 안정적으로 감속되고 있습니다."
        HandlingState.COAST_NEUTRAL -> "중립(N) 상태 — 횡방향 조향 그립 최대 확보!"
        HandlingState.GRIP -> when {
            surface == SurfaceType.BLACK_ICE && slopeGrade < -0.05f && speedKmh > 65f ->
                "내리막 블랙아이스! MANUAL M2~M3 저단 엔진브레이크로 감속하세요."
            surface == SurfaceType.BLACK_ICE ->
                "블랙아이스 구간! 급가속·급브레이크 금지, N(중립)으로 부드럽게 조향하세요."
            else -> stage.recommendedTechniqueKo
        }
    }

    private fun buildFailureDiagnosis(
        reason: AccidentReason,
        surface: SurfaceType,
        frontLocked: Boolean,
        rearLocked: Boolean,
        slipDeg: Float,
        stage: StageDefinition,
    ): String = when {
        frontLocked || rearLocked ->
            "${surface.labelKo} 위에서 과도한 브레이크로 타이어가 잠겨 조향력을 상실했습니다. 풋브레이크 대신 중립(N) 또는 수동 저단(M2) 엔진브레이크를 사용하세요."
        reason == AccidentReason.SPINOUT ->
            "차체 슬립각(${slipDeg.toInt()}°)이 한계를 넘어 스핀했습니다. 뒤가 흐를 때는 미끄러지는 쪽으로 카운터스티어를 유지하세요."
        stage.vehicle.drivetrain == Drivetrain.FWD ->
            "전륜구동 한계를 넘은 오버스피드 진입으로 언더스티어 사고가 발생했습니다. 코너 진입 전 악셀 오프 하중이동을 활용하세요."
        else ->
            "${stage.vehicle.nameKo}의 무게 중심과 노면 마찰(${surface.labelKo})을 고려해 진입 속도를 낮추고 부드럽게 회피하세요."
    }

    companion object {
        const val FIXED_DT = 1f / 60f
        private const val GRAVITY = 9.81f

        fun createInitialState(stage: StageDefinition): VehicleSimulationState {
            val initRoad = TrackSpline.sampleAt(stage, 0f)
            val initSpeedMs = stage.initialSpeedKmh / 3.6f
            val relHeading = (stage.initialYawOffsetDeg * PI / 180.0).toFloat()
            val yawRate = (stage.initialYawRateDegPerSec * PI / 180.0).toFloat()
            val tx = TransmissionState(
                mode = stage.initialMode,
                selector = stage.initialGear,
                activeForwardGear = stage.initialGear.forwardGearIndex ?: 3,
                rpm = TransmissionLogic.estimateRpm(
                    initSpeedMs,
                    stage.initialGear.forwardGearIndex ?: 3,
                    stage.vehicle,
                ),
                engineBrakeForceN = 0f,
            )
            val rightX = cos(initRoad.headingRad)
            val rightZ = -sin(initRoad.headingRad)
            return VehicleSimulationState(
                stage = stage,
                elapsedSec = 0f,
                sDistance = 0f,
                lateralOffset = stage.initialLateralOffsetM,
                relHeadingRad = relHeading,
                worldX = initRoad.x + rightX * stage.initialLateralOffsetM,
                worldY = initRoad.y,
                worldZ = initRoad.z + rightZ * stage.initialLateralOffsetM,
                worldHeadingRad = initRoad.headingRad + relHeading,
                vxMs = initSpeedMs,
                vyMs = 0f,
                yawRateRad = yawRate,
                steerAngleRad = 0f,
                rollRad = 0f,
                pitchRad = 0f,
                transmission = tx,
                currentSurface = initRoad.surface,
                frontGripRatio = 1f,
                rearGripRatio = 1f,
                frontLocked = false,
                rearLocked = false,
                frontSpinning = false,
                rearSpinning = false,
                slipAngleDeg = 0f,
                handlingState = HandlingState.GRIP,
                activeCoachingTipKo = stage.recommendedTechniqueKo,
                peakSlipDeg = 0f,
                lockupDurationSec = 0f,
                grazeCount = 0,
                hitObstacleIds = emptySet(),
                skidMarks = emptyList(),
                impactShake = 0f,
                outcome = StageOutcome.Running,
            )
        }
    }
}
