package run.thespot.gripzero.physics

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class VehiclePhysicsEngineTest {

    @Test
    fun brakingHardOnBlackIceLocksWheelsAndDestroysSteeringVsNeutral() {
        val stage = StageCatalog.stages[0] // Stage 1: black ice bridge

        // Run A: slam full brake while steering left on black ice.
        val lockedEngine = VehiclePhysicsEngine(stage)
        var sawWheelLock = false
        repeat(100) {
            val s = lockedEngine.step(DriverInput(steer = -0.75f, throttle = 0f, brake = 1.0f))
            if (s.currentSurface == SurfaceType.BLACK_ICE && s.frontLocked) {
                sawWheelLock = true
            }
        }
        val lockedEnd = lockedEngine.currentState()

        // Run B: shift to Neutral (N) with zero brake while steering left smoothly.
        val neutralEngine = VehiclePhysicsEngine(stage)
        neutralEngine.selectGear(GearPosition.N)
        repeat(100) {
            neutralEngine.step(DriverInput(steer = -0.55f, throttle = 0f, brake = 0f))
        }
        val neutralEnd = neutralEngine.currentState()

        assertTrue(sawWheelLock, "Full braking on black ice must trigger wheel lockup.")
        assertTrue(
            neutralEnd.lateralOffset < lockedEnd.lateralOffset - 0.5f,
            "Neutral (N) steering must move further left (${neutralEnd.lateralOffset}) than locked wheels (${lockedEnd.lateralOffset}).",
        )
    }

    @Test
    fun downhillBlackIceManualM2EngineBrakingSlowsVehicleVsNeutralGravity() {
        val stage = StageCatalog.stages[1] // Stage 2: -9% downhill black ice SUV

        // Run A: Neutral (N) on -7.5% straight downhill accelerates.
        val neutralEngine = VehiclePhysicsEngine(stage)
        neutralEngine.selectGear(GearPosition.N)
        repeat(180) {
            neutralEngine.step(DriverInput(steer = 0f, throttle = 0f, brake = 0f))
        }
        val neutralSpeed = neutralEngine.currentState().speedKmh

        // Run B: Manual M2 engine braking decelerates safely without wheel lockup.
        val manualEngine = VehiclePhysicsEngine(stage)
        manualEngine.setTransmissionMode(TransmissionMode.MANUAL)
        manualEngine.selectGear(GearPosition.M2)
        var lockedDuringEngineBrake = false
        repeat(180) {
            val s = manualEngine.step(DriverInput(steer = 0f, throttle = 0f, brake = 0f))
            if (s.frontLocked || s.rearLocked) lockedDuringEngineBrake = true
        }
        val manualState = manualEngine.currentState()

        assertTrue(
            neutralSpeed > stage.initialSpeedKmh,
            "Neutral coasting on downhill must accelerate ($neutralSpeed > ${stage.initialSpeedKmh}).",
        )
        assertTrue(
            manualState.speedKmh < stage.initialSpeedKmh - 5f,
            "Manual M2 engine braking must decelerate on downhill black ice (${manualState.speedKmh} km/h).",
        )
        assertTrue(!lockedDuringEngineBrake, "Smooth M2 engine braking must not lock the wheels.")
    }

    @Test
    fun rwdCoupeOversteersOnThrottleInCurveWhileFwdSedanUndersteers() {
        val rwdStage = StageCatalog.stages[3] // Stage 4: RWD Coupe
        val rwdEngine = VehiclePhysicsEngine(rwdStage)
        var sawOversteer = false
        repeat(60) {
            val s = rwdEngine.step(DriverInput(steer = -0.7f, throttle = 1.0f, brake = 0f))
            if (s.handlingState == HandlingState.OVERSTEER || s.rearSpinning) {
                sawOversteer = true
            }
        }
        assertTrue(sawOversteer, "Full throttle on RWD coupe on ice must induce oversteer / rear spin.")

        val fwdStage = StageCatalog.stages[2] // Stage 3: FWD Sedan wet hairpin
        val fwdEngine = VehiclePhysicsEngine(fwdStage)
        var sawUndersteerOrFrontSpin = false
        repeat(120) {
            val s = fwdEngine.step(DriverInput(steer = 1.0f, throttle = 1.0f, brake = 0f))
            if (s.handlingState == HandlingState.UNDERSTEER || s.handlingState == HandlingState.WHEEL_SPIN) {
                sawUndersteerOrFrontSpin = true
            }
        }
        assertTrue(sawUndersteerOrFrontSpin, "Full throttle + hard steering on FWD sedan must saturate front tires.")
    }

    @Test
    fun busHasDistinctMassAndBodyRollComparedToSedan() {
        val bus = VehicleCatalog.RWD_BUS
        val sedan = VehicleCatalog.FWD_SEDAN
        assertTrue(bus.massKg > sedan.massKg * 5f)
        assertTrue(bus.rollStiffness < sedan.rollStiffness)
        assertTrue(bus.yawInertiaKgM2 > sedan.yawInertiaKgM2 * 10f)
    }

    @Test
    fun starRatingEvaluatorAssignsOneTwoAndThreeStarsAppropriately() {
        val stage = StageCatalog.stages[0]

        val threeStars = StarRatingEvaluator.evaluateClear(
            stage = stage,
            elapsedSec = stage.targetTime3StarSec - 0.5f,
            peakSlipDeg = stage.maxSafeSlipDeg - 3f,
            lockupDurationSec = 0.1f,
            grazeCount = 0,
        )
        assertEquals(3, threeStars.stars)

        val twoStars = StarRatingEvaluator.evaluateClear(
            stage = stage,
            elapsedSec = stage.parTimeSec - 0.5f,
            peakSlipDeg = stage.maxSafeSlipDeg + 4f,
            lockupDurationSec = 1.0f,
            grazeCount = 0,
        )
        assertEquals(2, twoStars.stars)

        val oneStar = StarRatingEvaluator.evaluateClear(
            stage = stage,
            elapsedSec = stage.parTimeSec + 4f,
            peakSlipDeg = stage.maxSafeSlipDeg + 20f,
            lockupDurationSec = 2.0f,
            grazeCount = 1,
        )
        assertEquals(1, oneStar.stars)
        assertTrue(abs(threeStars.elapsedSec - (stage.targetTime3StarSec - 0.5f)) < 0.01f)
    }
}
