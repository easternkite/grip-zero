# GRIP ZERO (그립 제로)

**Weft (`cmp-client-only`)** 아키텍처로 구현한 **크로스 플랫폼(Android · iOS · Desktop · Web) 3D 극한 주행 탈출 시뮬레이터**입니다.
(Initially generated from the Weft structural scaffold and fully implemented and build-verified beyond it.)

빙판(Black Ice), 급커브 언더스티어/오버스티어, 폭설 내리막 등 극한 노면 상황에서 운전자가 **악셀 · 브레이크 · 변속기(AUTO + MANUAL M1~M5 + 중립 N) · 스티어링 휠**을 적시에 조작해 사고 없이 탈출하는 게임입니다.

---

## 핵심 게임 메커니즘 (Vehicle Physics)

`:core:physics`의 60Hz 비선형 2-축 + 하중이동 물리 엔진(`VehiclePhysicsEngine`)이 실시간으로 다음 물리 현상을 계산합니다:

1. **블랙아이스(μ = 0.14) 브레이크 잠김 vs 중립(N) 조향 확보**
   - 빙판 위에서 풋브레이크를 강하게 밟으면 Kamm 마찰원 한계를 초과해 바퀴가 잠기며(`WHEEL_LOCK`), 횡방향 조향력이 85% 이상 붕괴합니다.
   - 평지 블랙아이스에서는 페달에서 발을 떼거나 기어를 **중립(`N`)** 으로 두어 구동/제동 저항을 0으로 만들면 타이어 그립 100%를 회피 조향에 쓸 수 있습니다.
2. **내리막 빙판 수동(`MANUAL`) 저단 엔진브레이크**
   - 내리막 경사에서는 `N`(중립) 상태가 중력 가속을 일으키므로, 변속기를 **MANUAL**로 전환해 **`M3 → M2 → M1`** 저단 변속으로 바퀴 잠김 없이 안전하게 감속해야 합니다.
3. **급커브 언더스티어 & 오버스티어 탈출**
   - **전륜구동(`FWD`) 언더스티어**: 코너 과속 시 악셀을 떼어 앞바퀴로 하중을 이동시키고 저단 변속으로 선회력을 회복합니다.
   - **후륜구동(`RWD`) 오버스티어**: 뒷바퀴 슬립 시 미끄러지는 방향으로 **카운터스티어**를 유지하고 패닉 브레이크를 피해야 합니다.
4. **스테이지별 다양한 차량 & 구동방식**
   - **전륜 세단 (`FWD`)**, **후륜 스포츠 쿠페 (`RWD`)**, **고중심 사륜 SUV (`AWD`)**, **11.2톤 대형 시내버스 (`RWD`)** — 각각 질량, 휠베이스, 무게중심 높이(롤링), 요 관성 모멘트, 구동 토크 배분이 다르게 적용됩니다.
5. **1~3성 클리어 평가**
   - 무사고 탈출 시 **별 1~3개** 부여 (무접촉 여부, 최대 슬립각, 바퀴 잠김/스핀 시간, 목표 탈출 시간 기준) 및 한국어 물리 피드백 제공.

---

## 스테이지 구성 (총 6개 스테이지)

| Stage | 이름 | 차량 / 구동 | 핵심 공략 |
| :---: | --- | --- | --- |
| 1 | 블랙아이스 교량 회피 | 알파 세단 (`FWD`) | 풋브레이크 금지, `N`(중립) 조향으로 장애물 회피 |
| 2 | 대관령 빙판 내리막 | 노르딕 SUV (`AWD`) | `-6%` 내리막에서 `MANUAL M3→M2` 엔진브레이크 감속 |
| 3 | 폭우 헤어핀 언더스티어 | 알파 세단 (`FWD`) | 악셀 오프 하중이동 + `M2` 저단 변속으로 노즈 인 |
| 4 | 빙판 코너 오버스티어 | 아펙스 쿠페 (`RWD`) | 리어 슬립 방향 카운터스티어 + 부드러운 출력 제어 |
| 5 | 폭설 시내버스 팬듈럼 | 메트로 시내버스 (`RWD`) | 11.2톤 고중심 롤링 & 긴 차체 팬듈럼 제어 |
| 6 | 한계령 복합 빙판 탈출 | 아펙스 쿠페 (`RWD`) | 내리막 빙판 + 젖은 급커브 + 오버스티어 복합 파이널 |

---

## 조작 방법 (모바일 터치 & 데스크탑/웹 키보드)

- **모바일 / 터치**:
  - **좌측 스티어링 휠**: 좌/우 드래그로 정밀 조향 (손을 떼면 자동 복원, 오버스티어 시 카운터 방향 표시)
  - **중앙 변속기어**: `AUTO` (`R / N / D`) ↔ `MANUAL` (`- 저단 / N / + 고단`, `M1~M5`) 전환
  - **우측 페달**: **브레이크 / 악셀** 터치 및 상하 슬라이드로 답력 조절 (`LOCK!` / `SPIN!` 경고 표시)
- **데스크탑 / 웹 키보드**:
  - `W` / `↑`: 악셀 | `S` / `↓` / `Space`: 브레이크
  - `A` / `←` · `D` / `→`: 좌/우 조향
  - `Q` / `Z`: 저단(`-`) | `E` / `X`: 고단(`+`) | `M`: AUTO/MANUAL 전환 | `N`: 중립(`N`)
  - `C`: 3인칭 추격 / 보닛 카메라 전환 | `R`: 재시작 | `Esc`: 일시정지

---

## Weft 아키텍처 & 모듈 맵

- **프로파일**: `cmp-client-only` (`:weft-designsystem:montage` 다크 모드, Koin Annotations, Navigation 3)
- **게임 엔진 계약**: `:core:engine`의 `GripZeroGame`이 `:weft-core`의 `WeftGamePlugin` / `WeftGameEngine`을 구현하고 `WeftGameView` 위에서 Compose HUD를 구동합니다.
- **모듈**: `core/physics`, `core/engine`, `core/ui`, `core/network`, `feature/home`, `feature/drive`, `composeApp`, `androidApp`, `iosApp`, `desktopApp`, `webApp`, `build-logic`.
- **CC0 3D 에셋**: Kenney `car-kit` (`sedan.glb`, `sedan-sports.glb`, `suv.glb`, `delivery.glb`, `cone.glb`) 비율 반영 및 각 플랫폼 리소스 배치 (`CREDITS.md` 포함).

---

## 빌드 & 실행

```bash
# Desktop JVM 실행
./gradlew :desktopApp:run

# Web Wasm 프로덕션 번들 빌드 (webApp/build/dist/wasmJs/productionExecutable)
./gradlew :webApp:wasmJsBrowserDistribution

# Android Debug & Release(R8) APK 빌드
./gradlew :androidApp:assembleDebug :androidApp:assembleRelease

# iOS Kotlin 프레임워크 컴파일 검증
./gradlew :composeApp:compileKotlinIosSimulatorArm64 :composeApp:compileKotlinIosArm64

# 물리 엔진 & Koin 그래프 스모크 테스트 + Weft 검증
./gradlew :core:physics:jvmTest :composeApp:jvmTest verifyWeftPlugins verifyWeftDependencies verifyWeftAgents verifyWeftTargets
```
