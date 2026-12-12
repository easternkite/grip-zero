# GRIP ZERO — iOS (Bevy)

Bevy 게임(`bevy-game/`)을 iPhone/iPad 앱으로 빌드하는 Xcode 프로젝트입니다.
현재 Bevy iOS 방식(examples/mobile)을 따릅니다: staticlib/C 트램펄린이 아니라
Cargo가 만든 Rust 바이너리를 `build_rust.sh`가 앱 번들 실행 파일 위치
(`$TARGET_BUILD_DIR/$EXECUTABLE_PATH`)에 넣어 줍니다.

- Bundle ID: `run.thespot.gripzero` (Android `run.thespot.gripzero.android`와 같은 계열)
- Development Team: `CD65C662HB` (자동 서명, 프로젝트에 이미 설정됨)
- 최소 iOS: 16.0, 가로 전용, 전체화면, 상태바/홈 인디케이터 숨김
- 에셋: `bevy-game/assets/` 폴더째 앱 번들에 `assets/`로 복사됩니다.
  Bevy는 실행 파일 옆 `assets/`에서 읽으므로 기기에서도 그대로 로드됩니다.

## 사전 준비 (한 번만)

```sh
rustup target add aarch64-apple-ios        # 기기
rustup target add aarch64-apple-ios-sim    # Apple Silicon 시뮬레이터
rustup target add x86_64-apple-ios         # Intel 시뮬레이터 (필요할 때만)
```

Xcode에 Apple ID로 로그인돼 있어야 합니다
(Xcode → Settings → Accounts). 자동 서명이 프로비저닝 프로파일을 만들어 줍니다.

## Xcode에서 열기 / 기기에서 실행

```sh
open bevy-game/ios/GripZero.xcodeproj
```

1. 스킴 `GripZero`, 실행 대상은 연결한 iPhone(또는 시뮬레이터)을 선택합니다.
2. Signing & Capabilities에서 Team이 본인 팀인지, Bundle ID가
   `run.thespot.gripzero`인지 확인합니다. (이미 설정돼 있어 보통 그대로 됩니다.
   App ID가 아직 없으면 자동 서명이 등록해 줍니다.)
3. ▶︎ Run. 첫 빌드는 Cargo가 Bevy 전체를 컴파일하므로 수 분 걸립니다.
   이후에는 증분 빌드라 빠릅니다.

## TestFlight 업로드 (Archive)

1. 실행 대상을 **Any iOS Device (arm64)** 로 바꿉니다.
2. Product → **Archive** (Release 구성으로 Cargo `--release` 빌드 포함).
3. Organizer가 열리면 방금 만든 아카이브 선택 → **Distribute App** →
   **App Store Connect** → **Upload** → 기본값으로 진행합니다.
4. App Store Connect에 앱 레코드가 없으면 먼저 만들어야 합니다:
   appstoreconnect.apple.com → 내 앱 → ＋ → 새 앱,
   플랫폼 iOS, Bundle ID `run.thespot.gripzero`, SKU는 임의의 고유 문자열.
5. 업로드 후 처리(processing)가 끝나면 TestFlight 탭에서 테스터를 추가하고
   빌드를 배포합니다. 수출 규정(암호화) 질문은 `Info.plist`의
   `ITSAppUsesNonExemptEncryption = false`로 이미 답이 들어가 있습니다.

새 빌드를 올릴 때마다 `CURRENT_PROJECT_VERSION`(빌드 번호)을 올려야 합니다.
Xcode 타깃 → General → Build, 또는 `project.pbxproj`에서 수정하세요.
버전 표시는 `MARKETING_VERSION`입니다.

## 명령줄 빌드 (서명 없이 컴파일 증명)

```sh
cd bevy-game
cargo build --release --target aarch64-apple-ios --bin grip_zero_bevy

xcodebuild -project ios/GripZero.xcodeproj -scheme GripZero \
  -configuration Release -destination 'generic/platform=iOS' \
  CODE_SIGNING_ALLOWED=NO build
```

## 참고 / 주의

- 앱 아이콘은 임시 아이콘(핸들 이미지 기반 1024px)입니다. 정식 아이콘이
  생기면 `GripZero/Assets.xcassets/AppIcon.appiconset/icon-1024.png`를
  교체하세요 (1024×1024, 알파 없음).
- Intel Mac 시뮬레이터는 `x86_64-apple-ios` 타깃이 필요합니다. Bevy/wgpu
  조합에서 시뮬레이터가 불안정할 수 있어, 실기기 확인이 기준입니다.
- `build_rust.sh`는 Xcode 툴체인 경로를 PATH에서 빼고 Cargo를 돌립니다
  (그대로 두면 `ld: library 'System' not found`가 나는 Bevy 알려진 문제).
- Cargo 산출물은 `bevy-game/target/`를 Xcode와 공유합니다.
