package run.thespot.gripzero.physics

/** Grades a clean escape from 1 to 3 stars based on stability, lockup discipline, and time. */
object StarRatingEvaluator {
    fun evaluateClear(
        stage: StageDefinition,
        elapsedSec: Float,
        peakSlipDeg: Float,
        lockupDurationSec: Float,
        grazeCount: Int,
    ): StageOutcome.Cleared {
        val cleanRun = grazeCount == 0
        val stableSlip = peakSlipDeg <= stage.maxSafeSlipDeg
        val lowLockup = lockupDurationSec <= 0.75f
        val fastClear = elapsedSec <= stage.targetTime3StarSec

        val stars = when {
            cleanRun && stableSlip && lowLockup && fastClear -> 3
            cleanRun && (peakSlipDeg <= stage.maxSafeSlipDeg + 12f || elapsedSec <= stage.parTimeSec) -> 2
            else -> 1
        }

        val diagnosisKo = when (stars) {
            3 -> "완벽한 탈출! 노면 한계 그립 안에서 슬립과 변속을 정밀하게 제어했습니다."
            2 -> buildTwoStarFeedback(stage, elapsedSec, peakSlipDeg, lockupDurationSec)
            else -> buildOneStarFeedback(grazeCount, peakSlipDeg, lockupDurationSec)
        }

        return StageOutcome.Cleared(
            stars = stars,
            elapsedSec = elapsedSec,
            peakSlipDeg = peakSlipDeg,
            lockupSec = lockupDurationSec,
            grazeCount = grazeCount,
            diagnosisKo = diagnosisKo,
        )
    }

    private fun buildTwoStarFeedback(
        stage: StageDefinition,
        elapsedSec: Float,
        peakSlipDeg: Float,
        lockupDurationSec: Float,
    ): String = when {
        lockupDurationSec > 0.75f ->
            "무사히 탈출했지만 바퀴 잠김/스핀 구간(${formatOneDecimal(lockupDurationSec)}초)이 있었습니다. 브레이크 대신 중립(N)이나 엔진브레이크를 써보세요."
        peakSlipDeg > stage.maxSafeSlipDeg ->
            "탈출 성공! 최대 슬립각(${peakSlipDeg.toInt()}°)을 ${stage.maxSafeSlipDeg.toInt()}° 이하로 줄이면 별 3개를 달성할 수 있습니다."
        else ->
            "안정적인 주행이었습니다! 탈출 시간(${formatOneDecimal(elapsedSec)}초)을 ${formatOneDecimal(stage.targetTime3StarSec)}초 이내로 단축하면 별 3개입니다."
    }

    private fun buildOneStarFeedback(
        grazeCount: Int,
        peakSlipDeg: Float,
        lockupDurationSec: Float,
    ): String = when {
        grazeCount > 0 ->
            "사고 없이 완주했지만 라바콘/가드레일 스침(${grazeCount}회)이 있었습니다. 무접촉 주행으로 별 2~3개에 도전하세요."
        lockupDurationSec > 1.2f ->
            "완주는 성공했으나 브레이크 잠김/헛바퀴(${formatOneDecimal(lockupDurationSec)}초)가 길었습니다."
        else ->
            "위기를 넘겼습니다! 최대 슬립각(${peakSlipDeg.toInt()}°)을 더 침착하게 제어해보세요."
    }

    private fun formatOneDecimal(value: Float): String {
        val tenths = (value * 10f + 0.5f).toInt()
        return "${tenths / 10}.${tenths % 10}"
    }
}
