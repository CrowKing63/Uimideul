# Windows 텍스트 선택 감지 조사

> **프로젝트**: 의미들 — 로컬 팝업 사전/유의어
> **작성일**: 2026-11-25
> **상태**: 조사 완료 + 트리거·기술 스택 확정 (전용 단축키 / Rust + egui, 2026-11-25), 구현 완료 (2026-11-26 PoC, 2026-11-28 실앱 — UIA 선택 캡처 → 조회 → 팝업 자식 프로세스), 클립보드 폴백 확정·구현 (2026-12-10, §3.4)

## 목차

1. [요약](#1-요약)
2. [근본적 방법: UI Automation (UIA)](#2-근본적-방법-ui-automation-uia)
3. [3단계 폴백 구조](#3-3단계-폴백-구조)
4. [선택 감지 트리거](#4-선택-감지-트리거)
5. [앱별 호환성](#5-앱별-호환성)
6. [스레딩 요구사항](#6-스레딩-요구사항)
7. [알려진 함정](#7-알려진-함정)
8. [참고 프로젝트](#8-참고-프로젝트)
9. [제안 구현 로드맵](#9-제안-구현-로드맵)

---

## 1. 요약

Windows에서 다른 앱의 사용자가 선택한 텍스트를 클립보드 없이 읽는 **공식 API는 UI Automation (UIA)의 TextPattern**이다. MSAA(IAccessible)은 레거시 보조, 클립보드 시뮬레이션(Ctrl+C → 읽기 → 원복)은 마지막 폴백이다.

실제로 이 문제를 해결한 오픈소스(selection-hook, QuickLoopUp, Selecto AI 등)가 모두 **UIA TextPattern을 1순위, IAccessible를 2순위, 클립보드를 3순위**로 쓰는 동일한 3단계 구조를 채택하고 있다.

선택 감지 트리거는 `WH_MOUSE_LL` 글로벌 마우스 훅으로 드래그/롱프레스 제스처를 잡고, 완료 시점에 UIA 쿼리를 날리는 방식이 표준이다. UIA 이벤트(`TextSelectionChangedEvent`) 구독은 보조 신호로만 쓸 수 있다(아래 §4).

> **의미들 결정 (2026-11-25)**: 메인 트리거를 **전용 단축키**로 채택 (§4.1) — 사용자가 텍스트를 먼저 선택한 뒤 단축키(기본 `Ctrl+Alt+S`)로 조회를 명시적으로 요청하는 방식.

---

## 2. 근본적 방법: UI Automation (UIA)

### 2.1 개념

UIA는 Windows의 접근성 API 계층에서 가장 최신인 표준이다. 모든 앱의 UI 트리를 요소(element) → 패턴(pattern) 구조로 노출하며, 텍스트 컨트롤은 **TextPattern**을 통해 선택 범위에 접근할 수 있다.

- **클라이언트**: 의미들 (우리 앱) — 다른 앱의 UIA 트리를 읽는다
- **서버(프로바이더)**: 대상 앱 — 자신의 UI를 UIA로 노출한다

UIA는 COM 기반이며, `UIAutomationClient` DLL에서 제공한다. Win32 C/C++에서는 `IUIAutomation` 인터페이스를, .NET에서는 `System.Windows.Automation` 네임스페이스를 사용한다.

### 2.2 핵심 API 체인 (Win32 C++)

```cpp
#include <uiautomation.h>
#pragma comment(lib, "uiautomationcore.lib")

// 초기화 — 앱 시작 시 한 번
IUIAutomation* pAutomation;
CoCreateInstance(CLSID_CUIAutomation, nullptr, CLSCTX_INPROC_SERVER,
                 IID_IUIAutomation, (void**)&pAutomation);

// ① 포그라운드 윈도우 확보
HWND hwnd = GetForegroundWindow();

// ② 마우스 위치에서 UIA 요소 찾기
POINT pt = { mouseX, mouseY };
IUIAutomationElement* elem;
pAutomation->ElementFromPoint(pt, &elem);

//    (대안) 현재 포커스 요소:
// IUIAutomationElement* focused;
// pAutomation->GetFocusedElement(&focused);

// ③ TextPattern 패턴 추출
IUIAutomationTextPattern* textPattern;
HRESULT hr = elem->GetCurrentPattern(
    UIA_TextPatternId,
    IID_IUIAutomationTextPattern,
    (void**)&textPattern);

if (hr != S_OK) {
    // 이 요소는 TextPattern을 지원하지 않음
    // → 상위 요소로 올라가 재시도 (§2.4 참조)
    // → 또는 IAccessible 폴백으로 전환
}

// ④ 현재 선택 범위 읽기
IUIAutomationTextRangeArray* ranges;
textPattern->GetSelection(&ranges);
int count = 0;
ranges->get_Length(&count);

// ⑤ 텍스트 문자열 추출
for (int i = 0; i < count; i++) {
    IUIAutomationTextRange* range;
    ranges->GetElement(i, &range);
    BSTR text;
    range->GetText(-1, &text);  // -1 = 길이 제한 없음
    wprintf(L"선택: %s\n", (wchar_t*)text);
    SysFreeString(text);
    range->Release();
}

// 정리
ranges->Release();
textPattern->Release();
elem->Release();
```

### 2.3 .NET (C#) 버전

```csharp
using System.Windows.Automation;

AutomationElement elem = AutomationElement.FromPoint(new Point(x, y));
// 또는: AutomationElement.FocusedElement

if (elem.TryGetCurrentPattern(TextPattern.Pattern, out object raw)) {
    TextPattern tp = (TextPattern)raw;
    if (tp.SupportedTextSelection != SupportedTextSelection.None) {
        foreach (var range in tp.GetSelection()) {
            string selected = range.GetText(-1);
            // → 사전 조회로 전달
        }
    }
}
```

### 2.4 포커스 요소에 선택이 없을 때 (tabindex 부모 케이스)

Chromium 기반 브라우저에서 마우스 위치의 요소가 `tabindex="-1"`인 컨테이너일 수 있다. 이 경우 그 요소 자체에는 TextPattern이 없거나 선택이 비어 있다.

**해법**: 포커스 요소부터 상위(ancestor) 방향으로 올라가며 TextPattern을 가진 요소를 찾는다. selection-hook은 이 탐색을 구현하고 있으며, Chromium에서 실제로 동작한다.

```cpp
// 의사코드: 포커스 요소 → 상위 탐색
IUIAutomationElement* current = focusedElem;
for (int depth = 0; depth < MAX_DEPTH && current; depth++) {
    IUIAutomationTextPattern* tp;
    if (SUCCEEDED(current->GetCurrentPattern(
            UIA_TextPatternId, IID_IUIAutomationTextPattern, (void**)&tp))) {
        // TextPattern 발견 — GetSelection() 시도
        IUIAutomationTextRangeArray* ranges;
        tp->GetSelection(&ranges);
        // 비어 있으면 상위 요소로 계속
    }
    IUIAutomationElement* parent;
    pAutomation->TreeWalker_GetParent(g_ViewWalker, current, &parent);
    current = parent;
}
```

### 2.5 TextPattern 주요 멤버

| 멤버 | 설명 |
|---|---|
| `DocumentRange` (property) | 문서 전체를 감싸는 TextRange |
| `SupportedTextSelection` (property) | 선택 유형: None / Single / Multiple |
| `GetSelection()` | 현재 선택된 TextRange 배열 반환. 선택 없으면 caret 위치의 degenerate range |
| `GetVisibleRanges()` | 뷰포트 내 가시 범위 |
| `RangeFromPoint(POINT)` | 좌표에서 해당 위치의 TextRange |
| `FindText(string, ...)` | 텍스트 검색 |

### 2.6 TextRange 주요 멤버

| 멤버 | 설명 |
|---|---|
| `GetText(int maxLength)` | 범위 내 평문 추출 (-1 = 전체) |
| `ExpandToEnclosingUnit(TextUnit)` | 단어/문장/단락/문서 단위로 확장 |
| `Select()` | 이 범위를 시스템 선택으로 설정 |
| `Move(TravelDirection, int)` | 방향별 이동 |
| `GetAttributeValue(UIA_TextAttributeId)` | 서식 속성 (글꼴, 굵기 등) |

> **경고**: `ExpandToEnclosingUnit(TextUnit_Document)`를 폴백으로 쓰지 말 것.
> Chromium에서 이 호출이 렌더러 UI 스레드에서 전체 페이지를遍历하면서 ~30초 동결을 유발한다.
> (selection-hook 이슈 #25, Chrome 155 / Edge 155 재현 확인)

---

## 3. 3단계 폴백 구조

```
사용자가 텍스트 선택
        ↓
┌─────────────────────────┐
│ 1. UI Automation (UIA)  │  TextPattern.GetSelection()
│    (현대 앱 1순위)       │  Chrome, Edge, WPF, WinForms, Electron(부분)
└──────────┬──────────────┘
           ↓ 실패 (패턴 없음 / 빈 결과)
┌─────────────────────────┐
│ 2. IAccessible (MSAA)   │  get_accSelection + accValue
│    (레거시 Win32 보조)   │  오래된 Win32 편집 컨트롤
└──────────┬──────────────┘
           ↓ 실패
┌─────────────────────────┐
│ 3. 클립보드 시뮬레이션    │  Ctrl+Insert → Ctrl+C → 읽기 → 원복
│    (마지막 폴백)          │  커서 모양 확인 후 실행
└─────────────────────────┘
```

### 3.1 1단계: UIA TextPattern

§2에서 상세 설명. 대부분의 현대 앱(Chromium 138+, WPF, WinForms, UWP)에서 동작한다.

### 3.2 2단계: IAccessible (MSAA)

UIA가 없거나 빈 트리를 반환하는 레거시 Win32 앱용. COM 기반 `IAccessible` 인터페이스를 직접 사용.

```cpp
#include <oleacc.h>
#pragma comment(lib, "oleacc.lib")

// 포커스 요소의 IAccessible 획득
HRESULT hr = AccessibleObjectFromWindow(
    hwndFocused, OBJID_CLIENT,
    IID_IAccessible, (void**)&pAcc);

// 선택 정보 (시작/끝 캐릭터 위치)
VARIANT varStart, varEnd;
hr = pAcc->get_accSelection(&varStart, &varEnd);
// varStart: 시작 위치 (0-based), varEnd: 끝 위치

// 선택 텍스트 읽기
VARIANT varValue;
hr = pAcc->get_accValue(varStart, &varValue);
BSTR text = varValue.bstrVal;
```

**한계**:
- `accValue`는 일부 앱에서 전체 컨트롤 텍스트를 반환하기도 함 (선택 부분만 아님)
- UIA보다 제한적 — 포맷 정보 없음, 탐색 모델이 단순
- Chromium/Electron/WebView2의 compose surface는 `put_accValue`를 구현하지 않음 (읽기만 가능하거나 아예 불가)

### 3.3 3단계: 클립보드 시뮬레이션

UIA와 IAccessible 모두 실패한 마지막 수단. **사용자가 명시적으로 예외 처리용으로 지정**.

#### 절차

```
1. 현재 클립보드 내용 저장 (텍스트 + 이미지 + 기타 형식)
2. 커서 모양 확인:
   - I-beam (IDC_IBEAM) → 진행
   - 화살표/핸드 → 스킵 (텍스트 선택 아님)
   - 커스텀 → 앱별 설정에 따라 결정
3. Ctrl+Insert 시뮬레이션 (SendInput)
4. 대기 (10~30ms) → 클립보드 변경 확인
5. 변경 없으면 Ctrl+C 시뮬레이션
6. 대기 → 클립보드 내용 읽기
7. 원본 클립보드 복원
```

#### 커서 모양 확인 코드 (Win32)

```cpp
bool IsTextCursor() {
    POINT pt; GetCursorPos(&pt);
    HCURSOR hCur = (HCURSOR)LoadCursor(nullptr, IDC_IBEAM);
    // 실제 현재 커서와 비교
    HWND hwndAtPoint = WindowFromPoint(pt);
    if (!hwndAtPoint) return false;
    // 또는: GetSystemMetrics / 커서 ID 직접 확인
    HCURSOR hCurrent;
    // Windows는 현재 커서를 직접 조회하는 API가 없음 —
    // SetCursorPos + TrackMouseEvent로 간접 추론하거나,
    // 앱별 fine-tune 리스트로 처리
}
```

> 실제로 selection-hook은 `GetCursorInfo()` 계열이나 포인터 위치 기반 헤uris틱을 쓰고,
> Adobe Acrobat 등 커스텀 커서 앱을 `setFineTunedList`로 예외 처리한다.

#### SendInput 시뮬레이션

```cpp
// Ctrl+Insert (1차 시도)
INPUT inputs[2] = {};
inputs[0].type = INPUT_KEYBOARD;
inputs[0].ki.wVk = VK_CONTROL;
inputs[1].type = INPUT_KEYBOARD;
inputs[1].ki.wVk = VK_INSERT;
SendInput(2, inputs, sizeof(INPUT));

Sleep(30);  // 클립보드 변경 대기

// Ctrl+C (2차 시도)
inputs[1].ki.wVk = 'C';
SendInput(2, inputs, sizeof(INPUT));

Sleep(50);
```

#### 주의사항

- **같은 프로세스의 윈도우에 시뮬레이션 키를 보낼 수 없음**: SendInput은 대상 윈도우가 생성한 스레드의 메시지 큐로 전달되므로, 그 스레드가 블로킹 상태면 키가 처리되지 않는다. → UIA/IAccessible 조회는 별도 MTA 스레드에서 수행 (§6)
- **클립보드 트랜잭션 직렬화**: 폴백 실행 중 다른 클립보드 접근은 거부 또는 대기
- **폴백 비활성화 옵션**: `enableClipboard: false`로 UIA+IAccessible만 사용 (클립보드 간섭 0% 보장)

### 3.4 의미들 클립보드 폴백 확정 설계 (2026-12-10)

§3.3의 클립보드 시뮬레이션을 의미들 실앱에 도입한다. 동기: Chromium(Edge/Chrome) 콜드 UIA 트리 — 브라우저가 처음 뜬 직후 첫 UIA 쿼리는 아직 만들어지지 않은 접근성 트리에 부딪혀 판독에 실패하고, 두 번째 쿼리부터는 트리가 준비된다(§5.3·§7.1의 예측과 일치). 사용자는 매번 두 번째 단축키를 눌러야 하는 마찰을 겪었다.

**결정 (사용자, 2026-12-10)**
1. **복원은 텍스트만** — `CF_UNICODETEXT`만 백업·복원. 비텍스트 형식(이미지·파일)은 Ctrl+C 자체가 지우며 텍스트 복원으로 되돌릴 수 없음(폴백의 고유한 대가).
2. **UIA 판독 실패 시 항상 트리거** — 브라우저 한정 아님. 단, 공백 정책 거부(다중 단어 선택)는 트리거하지 않음 — 클립보드도 같은 다중 단어를 읽으므로 결론이 같음.
3. **설정 토글 없음** — 고정 on.

**절차** (`src/clipboard-fallback.rs`)
1. UIA 조상 탐색이 판독 실패(빈 TextPattern 등)할 때만 폴백 시작.
2. **터미널 가드**: 포커스 창 클래스가 `ConsoleWindowClass`(conhost/cmd) 또는 `CASCADIA_HOSTING_WINDOW_CLASS`(Windows Terminal)면 건너뜀 — cmd/conhost에서 Ctrl+C는 카피가 아니라 **SIGINT(인터럽트)**라 실행 중 명령을 끊을 수 있음.
3. `GetClipboardSequenceNumber` 선기록 → 기존 텍스트 백업(클립보드 열기 실패하면 중단).
4. `SendInput`으로 Ctrl+C 전송(`dwExtraInfo`에 합성 키 태그).
5. 시퀀스 번호 변화 폴링(15ms 간격, 최대 300ms) — 변화 없으면 선택 없음으로 판정.
6. 새 텍스트 읽기 → 트림 → 한 단어 검사(UIA 경로와 동일 정책).
7. **복원**: 백업 텍스트가 있으면 다시 복사, 없으면 `EmptyClipboard`.

**알려진 트레이드오프**
- Ctrl+C가 선택 단어를 최대 300ms 클립보드에 임시 점유.
- 비텍스트 클립보드(이미지·파일)는 Ctrl+C가 지우므로 복원 불가 — §3.3 주의사항과 동일.
- 터미널 제외: Windows Terminal은 UIA가 보통 동작해 폴백이 거의 필요 없으므로 제외에 따른 손실은 미미.
- `wnd_proc`에서 최대 ~300ms 블로킹 — 콜드 트리에서 드물게 타는 경로라 허용(§6의 MTA 워커 분리는 미적용, 기존 UIA 경로와 동일 패턴).

---

## 4. 선택 감지 트리거

"언제 텍스트를 읽을 것인가?"에 대한 접근.

> **결정 (2026-11-25)**: 메인 트리거를 **전용 단축키**로 확정 (§4.1).
> 마우스 드래그/롱프레스 방식은 구현에서 제외하고 참고 자료로만 남김 (§4.2).

### 4.1 전용 단축키 (메인 — 확정, 2026-12-11 확장)

> **2026-12-11 갱신**: 메인 트리거는 여전히 전용 단축키다. 떠 있는 Explain 버튼(§4.5)은 **opt-in 옵션으로 추가**됐을 뿐 §4.1의 확정 결정을 폐기하지 않았다 — 훅(`WH_MOUSE_LL`)은 버튼 토글이 켜진 경우에만 설치된다.

사용자가 **아무 방식으로든 텍스트를 선택한 뒤**(마우스 드래그, Shift+방향키 등),
단축키(기본 `Ctrl+Alt+S`, 설정으로 변경 가능)를 누르면 그 시점에 UIA 조회를 수행.
Orbital(`SystemHookManager.cs`)의 검증된 커스텀 핫키 패턴을 참고한다.

```
텍스트 선택 (드래그/Shift+방향키 등 — 방식 무관)
        ↓
단축키 keydown (기본 Ctrl+Alt+S)
        ↓ WH_KEYBOARD_LL — 조합 일치 시 이벤트 + 커서 위치
[MTA 워커] → GetForegroundWindow() / ElementFromPoint(커서 위치)
           → [상위 탐색] TextPattern 요소 발견 (§2.4)
           → GetSelection() → TextRange.GetText(-1)
        ↓ 성공 (비어 있지 않은 선택)
[메인 UI 스레드] → 사전 조회 → 팝업 표시
```

**구현 포인트** (참고: Orbital `SystemHookManager`):
- `WH_KEYBOARD_LL` 훅 하나만 등록 — 마우스 훅 불필요
- keydown/keyup으로 `_ctrlDown`/`_altDown`/`_shiftDown` 상태 추적, keydown 시 설정된 조합(`HotkeyModifiers` + `HotkeyVirtualKey`)과 비교
- 일치 시 커서 위치와 함께 이벤트 발생 → App이 MTA 워커에서 UIA 조회 (§6)
- 자체 SendInput 키는 `dwExtraInfo` 태그로 제외 (Orbital: `ORBITAL_EXTRA_INFO`)

**장점 (마우스 훅 방식 대비)**:
- 드래그 상태 추적, 롱프레스 타이머, 디바운스 전부 불필요 — 컴포넌트 1개 감소
- 트리거 시점에 선택이 이미 확정 → 타이밍 결정적
- 드래그 중 오작동(Drag-Aware) 문제 자체가 소멸
- 기본값 `Ctrl+Alt+S`는 흔한 앱에서 미점유 (`Ctrl+Shift+S` = Save As 등이라 회피), 설정에서 변경 가능

### 4.2 입력 훅 기반 (대체됨 — 참고)

> **대체됨 (2026-11-25)**: 메인 트리거로 전용 단축키(§4.1)가 확정되어 이 방식은 구현에서 제외. 아래 내용은 참고 자료.

`WH_MOUSE_LL` + `WH_KEYBOARD_LL` 글로벌 훅으로 사용자 제스처를 감지하고, **제스처 완료 시점**에 UIA 쿼리를 날린다.

#### 드래그 선택 감지

```
마우스 down (WM_LBUTTONDOWN)
    → 위치 기록, 타이머 시작
마우스 move (WM_MOUSEMOVE)
    → drag 상태 설정 (down 이후 이동 거리 > threshold)
마우스 up (WM_LBUTTONUP)
    → 드래그였으면: UIA 쿼리 실행
    → 롱프레스였으면(800ms 이상): UIA 쿼리 실행
```

#### 롱클릭 감지 (QuickLoopUp 방식)

```cpp
// WH_MOUSE_LL 콜백
LRESULT CALLBACK LowLevelMouseProc(int nCode, WPARAM wParam, LPARAM lParam) {
    switch (wParam) {
        case WM_LBUTTONDOWN:
            pressTime = GetTickCount();
            isDragging = false;
            break;
        case WM_MOUSEMOVE:
            if (isDown && !isDragging) {
                POINT pt = { GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam) };
                // 이동 거리 > 5px 이면 drag
                if (dist(pt, pressPos) > 5) isDragging = true;
            }
            break;
        case WM_LBUTTONUP:
            if (!isDragging && GetTickCount() - pressTime >= 800) {
                // 롱클릭 감지 → 텍스트 추출 트리거
                TriggerTextExtraction(pressPos);
            }
            isDown = false;
            break;
    }
    return CallNextHookEx(g_hMouseHook, nCode, wParam, lParam);
}
```

#### 드래그-선택 완료 감지 (selection-hook 방식)

드래그를 마치고(마우스 업) 짧은 디바운스(50~100ms) 후 UIA 쿼리. 선택이 아직 확정되지 않은 앱도 커버.

**장점**:
- "선택이 끝났다"는 시점을 정확히 잡음
- 폴링 불필요 — 이벤트 구동
- 드래그 상태 추적 → 텍스트 선택 중誤触发 방지 (QuickLoopUp의 Drag-Aware)

### 4.3 UIA 이벤트 구독 (보조 — 제한적)

```cpp
// 포커스 요소에 TextSelectionChangedEvent 구독
pAutomation->AddAutomationEventHandler(
    UIA_Text_TextSelectionChangedEventId,
    focusedElement,
    TreeScope_Element,
    nullptr,  // Filter
    &eventHandler);
```

이벤트가 오면 `GetSelection()`으로 선택 텍스트 읽기.

**장점**: 폴링 0%, 실시간.

**단점 (실전)**:
- **커서 이동까지 전부 이벤트로 옴** — 클릭, 타이핑, 스크롤도 caret 위치 변경이라 필터링 필요
- **이벤트가 안 오는 앱이 있음** — Chromium 일부 케이스, 커스텀 렌더러 앱
- **UIA 프로바이더가 죽으면 이벤트도 안 옴** — 대상 앱 크래시/응답 정지 시
- **MSDN 블로그(2019)에서 실제 구현자가 "레거시 winevent로 대체했던 것"이라고 회고** — UIA TextSelectionChangedEvent가 모든 앱에서 신뢰할 수 없었음

**결론**: 메인 트리거로는 부적합. 보조 신호(예: "최근에 선택이 바뀌었구나" 확인용)로만 사용하거나, 아예 생략하고 입력 훅만으로 충분.

### 4.4 추천 조합

| 역할 | 방식 |
|---|---|
| **메인 트리거** | 전용 단축키 (`WH_KEYBOARD_LL`, 기본 `Ctrl+Alt+S`) — §4.1 |
| **보조 신호 (선택적)** | UIA `TextSelectionChangedEvent` — 선택 변경 감지로 폴백 결정 |
| **폴링** | 불필요 |

### 4.5 떠 있는 Explain 버튼 — 설계 확정 (2026-12-11)

> **상태**: 구현 완료 — 수동 검증 통과 (2026-12-11). 전역 마우스 훅(WH_MOUSE_LL) 기반 떠 있는 Explain 버튼. 결정 2026-11-25(§4.1, 마우스 훅 배제)를 **opt-in 옵션으로 확장**한다. 수동 검증 게이트 통과 전 커밋하지 않는다. **Instant Explain(자동 팝업)는 폐기 — 2026-12-11 사용자 확정 (초안 반영 중 오기입됐다가 바로잡음).**

참고: [Quick Meaning Finder](https://github.com/SidK2003/Quick-Meaning-Finder) (MIT, 2026-12) — Python+Tkinter로 같은 문제를 구현한 사례 — 떠 있는 Explain 버튼을 기본 동작으로 얹은 설계. (QMF의 Instant Explain 자동 팝업 옵션은 레퍼런스에서만 참고 — 의미들에는 채택하지 않는다.)

**배경**: 단축키 전용 트리거(§4.1)는 사용자가 매번 의도적으로 단축키를 눌러야 한다. 선택 완료 시점에 떠 있는 버튼을 띄워 마우스 한 번으로 조회를 요청하는 경로를 추가한다. 단, 자동 팝업(Instant Explain)은 하지 않는다 — 버튼을 눌러야 조회가 시작된다. 핫키(`Ctrl+Alt+S`)는 항상 유지 — 제거 금지.

**구성**:
- **전역 마우스 훅** (`WH_MOUSE_LL`) — 배경 스레드 + 자체 메시지 루프 (QMF의 `mouse_hook.py` 방식 동일). 훅 콜백은 1ms 미만으로 끝낸다. 드래그(>= 12px)·롱클릭(≥800ms)·Shift+클릭 감지 → mouse up + 50~100ms 디바운스 → 버튼 spawn. 텍스트 영역 밖 오작동 억제는 UIA 선택 확인(스폰 직전 has_selection)이 담당한다 — I-beam 커서 게이트는 2026-12-11 제거 (더블클릭 지점과 텍스트 라인의 높이 차에 따라 커서 모양이 바뀌어 정당한 선택이 스킵됨, 메모장 검증으로 확인).
- **떠 있는 Explain 버튼** — 선택 완료 시 선택 사각형 근처에 정사각형 버튼 (44×44 — 2026-12-15 갱신: pill 44×32 → 정사각형, 사용자 요청. 라벨: 벡터 오픈북 아이콘 — egui painter로 직접 그린 펼친 책 (2026-12-15: 💡 이모티콘 → 벡터, 사전·책 이미지 + 이모지의 밝은 배경 흐림·외곽선/그림자 불가 문제를 해결), 시각: 팝업 카드·설정 창과 동일 — 상세는 [design-popup-card.md §9](design-popup-card.md#9-떠-있는-explain-버튼--확정-2026-12-11)). 클릭 시 캡처 → 사전 조회 → 팝업 spawn (기존 경로 그대로). 버튼은 일정 시간(QMF 3500ms 기본) 후 자동 숨김. 버튼이 없으면(토글 off) 기존 단축키 경로만 동작.
- **제외 앱 목록** — 터미널·비밀번호 매니저 계열은 핫키·버튼 공통 경로에서 스킵 (QMF의 `excluded_processes` 방식; 의미들의 클립보드 폴백 터미널 가드(§3.4)와 동일 정책을 핫키 경에도 적용 제안).

**결정 (사용자 확정 2026-12-11)**:
- 떠 있는 Explain 버튼 — **기본 off** (opt-in). 설정 창 토글로 활성화.
- 훅 설치 시점 — 버튼 토글이 on일 때만 설치. off면 기존 단축키 경로만 동작.
- 핫키(`Ctrl+Alt+S`) — 항상 유지, 제거 금지.
- 제외 앱 목록 — 설정 파일 config.json 고정 목록 (QMF와 동일 계열; 사용자 편집은 config.json 직접 편집).
- **Instant Explain (자동 팝업) — 폐기**. 자동 팝업 경로는 만들지 않는다. 버튼 클릭으로만 조회가 시작된다.

**기각 후보**:
- **UIA `TextSelectionChangedEvent` 구독** — §4.3 한계 그대로. 보조 신호로만. 이번 설계는 사용하지 않는다.
- **버튼 on 기본값** — QMF의 기본값(선택 시에만 버튼 표시)이나 의미들의는 opt-in 기본 off를 선택 (2026-12-11). 훅 설치 비용을 기본 상태로 감수하지 않는다.
- **Instant Explain (자동 팝업)** — 2026-12-11 폐기. 선택 중 의도하지 않은 팝업을 기본으로 두지 않으며, 버튼 클릭만으로 조회를 시작한다.

**AV 마찰 정직한 표기**: 전역 `WH_MOUSE_LL` 훅은 의미들 설계(2026-11-25)가 명시적으로 배제한 이유(antivirus/보안 소프트웨어가 훅 프로세스를 의심할 수 있다는 점)를 번복한다. 사용자 확정(2026-12-11)으로 opt-in으로 확장한다 — 훅 설치가 기본 상태가 아니며, 나중에 기본값 변경은 사용자 재확인이 필요하다.

**측정 필요 (구현 후, 구현 전 미측정)**:
- 드래그 → 버튼 표시 지연, 버튼 클릭 → 팝업 표시 지연 (목표 100ms 이내)
- 롱클릭/더블클릭/Shift+클릭 오작동률
- 훅 콜백 CPU 사용량 및 1ms 미만 준수

**구현 단위**:
1. `src/mouse-hook.rs` — WH_MOUSE_LL 등록 + 배경 스레드 메시지 루프 + 이벤트 큐. **U1**
2. 감지 데이터 구조 + `on_selection_candidate` 큐 — 드래그/롱클릭/Shift+클릭 + 디바운스. **U2**
3. 떠 있는 Explain 버튼 자식 프로세스(--float-button) + egui pill + 자동 숨김. **U3**
4. 제외 앱 목록 — 설정 파일의 excluded_processes. **U4**
5. 설정 창 토글 — 떠 있는 Explain 버튼. **U5**

**검증**:
- cargo test (설정 직렬화, 토글 기본값, 훅 큐 로직 단위)
- 수동 검증 — 드래그·더블클릭·롱클릭·Shift+클릭 각 경우, 터미널/비밀번호 매니저 제외, 훅 off 시 기존 동작 무변화
- 버튼 토글 단위 검증 (꺼짐 → 기존 동작, 켜짐 → 버튼 경로)

---

## 5. 앱별 호환성

### 5.1 프레임워크별 UIA 지원 현황

| 프레임워크 | UIA 트리 | TextPattern | 비고 |
|---|---|---|---|
| **Chromium 138+** (Chrome, Edge, Brave) | ✅ 완전 | ✅ 정상 | `GetSelection()`으로 선택 읽기 OK. 콜드 론치 시 첫 UIA 트리가 10~25초 |
| **WPF** | ✅ 완전 | ✅ 안정 | 표준 컨트롤(AutomationPeer) 잘 노출 |
| **WinForms** | ✅ | ✅ 안정 | Win32 컨트롤 + UIA 브리지 |
| **UWP / WinUI 3** | ✅ | ✅ | RichEditBox는 read-only TextPattern만 (setValue 불가, 읽기는 OK) |
| **Electron** (VS Code, Cursor 등) | ⚠️ 부분 | ⚠️ 부분 | `contenteditable` 영역이 UIA에 안 보일 수 있음. 파일 트리/탭/버튼은 노출 |
| **Win32 표준 컨트롤** (Notepad EDIT 등) | ⚠️ 불안정 | ⚠️ 비표준적 | 표준 편집 컨트롤은 TextPattern이 불완전. EM_GETSEL+EM_STREAMOUT도 고려 |
| **Java Swing / AWT** | ❌ 빈 트리 | ❌ | Java Access Bridge(JAB) 필요 — UIA로는 불가 |
| **LibreOffice / 커스텀 렌더러** | ❌ 빈 트리 | ❌ | UIA 프로바이더 미구현 |
| **캔버스 기반 앱** (게임, 디자인 툴) | ❌ | ❌ | 텍스트가 픽셀로만 존재 |

### 5.2 보안/권한 관련

| 상황 | 영향 | 해결 |
|---|---|---|
| **관리자 권한(High IL) 프로세스** (Task Manager, 관리자 앱) | Medium IL인 의미들 UIA 트리를 못 읽음 (UIPI 차단) | ① UIAccess 매니페스트 ② 관리자 권한으로 실행 ③ 포커스 변경 감지로 High IL 윈도우에 포커스가 갔을 때 팝업 비활성화 — **결정됨 (2026-11-28): ③ (해법 B)** |
| **같은 프로세스 내 선택** (의미들 자체 UI에서 텍스트 선택) | 클립보드 폴백 불가 (SendInput이 자기 스레드로 오는데 그 스레드가 블로킹 중) | UIA/IAccessible은 정상 동작. 클립보드 폴백만 거부 → 별도 프로세스에서 실행하거나 UIA만으로 처리 |

### 5.3 Chromium 특수 케이스

1. **콜드 론치**: Chrome 시작 직후 첫 UIA 트리가 10~25초 걸림 (렌더러 접근성 트리 빌딩). 2차 읽기부터는 즉시.
2. **DocumentRange 폴백 금지**: `ExpandToEnclosingUnit(TextUnit_Document)`가 렌더러 UI 스레드에서 전체 페이지를遍历 → ~30초 동결. **절대 쓰지 말 것.**
3. **tabindex 부모**: 포커스가 `tabindex="-1"`인 컨테이너에 있으면 그 요소에 TextPattern이 없음 → 상위 탐색 필요 (§2.4)
4. **`--disable-renderer-accessibility` 플래그**: Chromium 접근성 트리 자체를 끄는 플래그가 있으면 UIA도 IAccessible도 빈 결과 → 클립보드 폴백만 남음 (Electron 크래시 회피용 플래그와 충돌 가능)

---

## 6. 스레딩 요구사항

### 6.1 왜 별도 스레드인가

- **데드락 방지**: UIA 호출이 대상 앱의 UI 스레드를 블로킹할 수 있음. 특히 자기 앱의 UI를 자동화할 때(같은 프로세스) 데드락 위험
- **Chromium 무거운 작업**: DocumentRange, 복잡한 트리 탐색 등 렌더러 UI 스레드에서 긴 시간 걸리는 작업 → 호출자 블로킹
- **Microsoft 공식 가이드**: "UI Automation calls should be made from a separate MTA thread that owns no windows"

### 6.2 권장 구조

```
┌─────────────────────────────────────────────┐
│ 메인 UI 스레드 (의미들)                       │
│  - 팝업 윈도우 렌더링                         │
│  - 사용자 입력 처리                            │
│  - 훅 등록/해제                                │
│                                               │
│  ║  (MTA 워커에 작업 전달)                    │
└──╫───────────────────────────────────────────┘
   ║
   ▼
┌─────────────────────────────────────────────┐
│ MTA Worker 스레드 (별개)                      │
│  - UIA 쿼리 (ElementFromPoint, GetSelection)  │
│  - IAccessible 쿼리                           │
│  - 클립보드 시뮬레이션 (SendInput + Sleep 폴링) │
│  - 결과 → 메인 스레드로 전달 (event/callback)   │
└─────────────────────────────────────────────┘
```

### 6.3 C++ 구현 예시 (MTA 워커)

```cpp
// MTA 스레드 생성
CoInitializeEx(nullptr, COINIT_MULTITHREADED);

// UIA 클라이언트는 MTA 스레드에서 초기화
IUIAutomation* pAutomation;
CoCreateInstance(CLSID_CUIAutomation, nullptr, CLSCTX_INPROC_SERVER,
                 IID_IUIAutomation, (void**)&pAutomation);

// 작업 큐로 메인 스레드 → 워커 통신
// std::async / std::thread + work queue / Windows Work Item Queue 등
```

### 6.4 .NET 구현 예시

```csharp
// System.Windows.Automation은 MTA에서 사용
var worker = new Thread(() => {
    Thread.CurrentThread.ApartmentState = ApartmentState.MTA;
    while (running) {
        var workItem = queue.Take();
        try {
            var result = QuerySelection(workItem.Point);
            MainThread.Post(r => OnResult(r), null);
        } catch (Exception ex) {
            // COM exception — 대상 앱 응답 없음 등
        }
    }
});
worker.SetApartmentState(ApartmentState.MTA);
worker.Start();
```

---

## 7. 알려진 함정

### 7.1 Chromium DocumentRange 동결

**증상**: 복잡한 웹페이지에서 `DocumentRange` 또는 `ExpandToEnclosingUnit(Document)` 호출 시 Chrome/Edge가 ~30초 동안 응답 정지.

**원인**: 렌더러 UI 스레드에서 전체 페이지 DOM을遍历.

**해법**: `GetSelection()`만 사용. 빈 결과면 "선택 없음"으로 처리하고 DocumentRange 폴백을 절대 하지 않음.

### 7.2 WM_COPY / WM_GETTEXT 의존 (피할 것)

`SendMessage(hwnd, WM_COPY, ...)`나 `WM_GETTEXT`로 텍스트를 읽는 방식:
- 앱이 메시지를 구현해야 함 → Chrome, Electron, VS Code 등 현대 앱은 무시
- `WM_GETTEXT`는 선택 부분이 아닌 **전체 컨트롤 텍스트**를 반환
- `EM_GETSEL` + `EM_STREAMOUT`은 표준 EDIT/RICHEDIT 컨트롤만 지원

→ 이 방식은 UIA/IAccessible/클립보드 3단계 구조에 포함되지 않음. 특정 앱(Notepad)에서 EM_GETSEL을 보조로 쓸 수는 있으나, 메인 경로로는 부적합.

### 7.3 같은 프로세스 데드락

의미들 앱이 **자기 자신의 윈도우**에서 텍스트를 선택한 경우:
- 클립보드 폴백의 SendInput이 자기 스레드로 오는데, 그 스레드가 Sleep 폴링 중 → 키가 처리되지 않음
- UIA/IAccessible은 정상 동작 (MTA 워커에서)
- **해법**: 같은 프로세스 선택은 UIA만으로 처리하거나, 별도 프로세스(utilityProcess, child_process)에서 의미들 실행

### 7.4 커서 모양 감지 한계

클립보드 폴백 전 I-beam 확인이 표준이지만:
- Windows는 "현재 표시 중인 커서의 ID"를 직접 조회하는 API가 없음
- Adobe Acrobat 등 커스텀 커서를 쓰는 앱은 I-beam이 아님 → 폴백 스킵 → 선택 미감지
- **해법**: 앱별 fine-tune 리스트 (selection-hook의 `setFineTunedList`) 또는 포인터 위치 + UIA 요소 유형으로 간접 추론

### 7.5 UIPI (User Interface Privilege Isolation)

Medium IL 프로세스가 High IL 프로세스의 UIA 트리를 읽을 수 없음.
- **해법 A**: UIAccess 매니페스트 — `uiAccess="true"` + 신뢰할 수 있는 디지털 서명 + Program Files 설치 → 모든 IL에서 훅 이벤트 수신 (관리자 불필요) — **기각 (2026-11-28)**: 서명・Program Files 배포 부담 과중.
- **해법 B**: 포커스 변경 감지로 High IL 윈도우에 포커스가 갔을 때 팝업 비활성화 (가장 간단) — **결정됨 (2026-11-28, 사용자 확인)**.
- 해법 A의 원칙(서명·Program Files 배포 부담)과 해법 B(단순 억제, 관리자 앱에서 팝업 미표시) 중, 사용자 결정: **해법 B**.

### 7.6 Electron contenteditable

VS Code, Cursor 등 Electron 앱의 텍스트 편집 영역(`contenteditable` div)이 UIA 트리에 노출되지 않는 경우:
- 파일 트리, 탭, 버튼은 UIA로 보임
- 실제 코드/텍스트 편집 영역은 안 보임
- **해법**: IAccessible 폴백 또는 클립보드 폴백. 또는 해당 앱에 대해 CDP(Chrome DevTools Protocol) 연결로 DOM 직접 조회 (Electron `--remote-debugging-port` 필요)

### 7.7 .NET 관리 래퍼(System.Windows.Automation) 성능 함정

`System.Windows.Automation`(UIAutomationClient.dll 기반 .NET UIA API)의 문제:

- COM 인터페이스 대비 **현저히 느림** — MS 공식 블로그("So how will you help people work with text?")도 ".NET UIA API에서 의외의 지연이 COM API에선 나타나지 않음"을 인정
- **같은 프로세스에 로드되는 순간 네이티브 COM UIA 호출까지 함께 저하** (SO 실측: 102행 열거 0.04s → 7.18s, 이후 COM 호출도 7.87s)

→ **어떤 기술 스택을 고르든 텍스트 감지는 네이티브 UIA COM API를 직접 사용**: `UIAutomationCore.dll`의 `IUIAutomation` 인터페이스, `CLSID_CUIAutomation8` 우선 (MS 블로그 권장). C++은 `uiautomationclient.h` 포함, C#은 필요한 인터페이스 6개 내외를 수동 interop으로 작성 (Windows SDK/tlbimp 불필요), Rust는 `windows` 크레이트의 생성 바인딩으로 직접 호출.

---

## 8. 참고 프로젝트

### 8.1 selection-hook (0xfullex/selection-hook)

- **URL**: https://github.com/0xfullex/selection-hook
- **언어**: C++ (Node.js/Electron 네이티브 애드온, N-API)
- **라이선스**: 오픈소스
- **플랫폼**: Windows 7+, macOS 10.14+, Linux (X11/Wayland)
- **핵심 특징**:
  - 3단계 폴백 (UIA → IAccessible → 클립보드) — 이 문서 §3의 원형
  - MTA 워커에서 자동 `text-selection` 이벤트 처리
  - 커서 모양 감지 + 앱별 fine-tune 리스트
  - 입력 이벤트(마우스/키보드) 포함
  - PopClip 스타일 선택 액션 도구용 설계
- **우리가 참고할 부분**: 3단계 폴백 구조, MTA 워커 스레딩, 커서 모양 헤uris틱, tabindex 상위 탐색, Chromium DocumentRange 회피

### 8.2 QuickLoopUp (Cherry-2006/QuickLoopUp)

- **URL**: https://github.com/Cherry-2006/QuickLoopUp
- **언어**: C++17 (Win32 + WebView2, MinGW-w64)
- **라이선스**: MIT
- **핵심 특징**:
  - 800ms 롱클릭 트리거 → UIA TextPattern → 사전 API(dictionaryapi.dev) → Google 검색 폴백
  - `WH_MOUSE_LL` + `WH_KEYBOARD_LL` 글로벌 훅
  - `ElementFromPoint` → `TextPattern::GetSelection` 또는 `RangeFromPoint` → `ExpandToEnclosingUnit(Word)`
  - 클립보드 폴백: element-type 안전 확인 (버튼 오작동 방지)
  - DWM 둥근 모서리 + 그림자, WebView2 팝업
  - ~75 MB idle RAM, ~1 MB 바이너리
- **우리가 참고할 부분**: 전체 아키텍처가 의미들과 가장 유사. 롱클릭 트리거, UIA 추출 체인, DWM 효과, WebView2 렌더링

### 8.3 Selecto AI (warezfr/selecto-ai)

- **URL**: https://github.com/warezfr/selecto-ai
- **언어**: Python (Tkinter)
- **라이선스**: MIT
- **핵심 특징**: 텍스트 선택 시 플로팅 액션 바 표시, 번역/검색/사전 등 액션. 확장자(.js) 시스템
- **참고 가치**: UI/UX 참고 — "선택 위로 플로팅 바" 패턴

### 8.4 LLM-for-X (arXiv 2407.21593)

- **URL**: https://arxiv.org/pdf/2407.21593
- **참고 가치**: "UIA API를 통해 현재 포커스 요소에서 TextPattern을 찾아 GetSelection으로 선택 텍스트 추출" — 우리 접근법의 학술적 검증. PID로 앱 이름도 파악

---

## 9. 제안 구현 로드맵

### Phase 1: 핵심 텍스트 추출 (MVP)

```
[WH_KEYBOARD_LL 훅] → 전용 단축키 감지 (기본 Ctrl+Alt+S, 선택 완료 후)
        ↓
[MTA 워커] → GetForegroundWindow()
           → ElementFromPoint(커서 위치)
           → [상위 탐색] TextPattern 발견?
           → GetSelection() → TextRange.GetText(-1)
        ↓ 성공
[메인 UI 스레드] → 사전 조회 → 팝업 표시
```

- 기술 스택 확정: Rust + egui (2026-11-25) — `windows` 크레이트로 `WH_KEYBOARD_LL` 핫키(Orbital 패턴 참고, 재작성) + UIA 직접 COM (§7.7)
- Chromium, WPF, Notepad에서 선택 텍스트 추출 확인
- 선택 없으면 무시 (silent)
- 클립보드 폴백 미포함

### Phase 2: 폴백 완성

- IAccessible(IAccessible) 폴백 추가
- 클립보드 시뮬레이션 폴백 추가 (커서 모양 확인 + 원복)
- 앱별 fine-tune 리스트 (Adobe Acrobat 등)
- 같은 프로세스 선택 처리

### Phase 3: 트리거 정교화

- 핫키 설정 UI (modifier + key 조합 변경, 앱 충돌 경고)
- 긴 선택 정책 — **결정됨 (2026-11-28)**: 무시 — 선택 텍스트가 긴(복수 단어·공백 포함)인 경우 조회·팝업 모두 생략. 처리 대상은 **공백없는 한 단어**뿐이다. 단, 단어 더블클릭 선택은 종종 단어 뒤의 공백/엔터까지 함께 선택하므로 — 선택 텍스트는 앞뒤 공백(공백·탭·개행)을 제거한 뒤 **공백 없이 한 단어**인지 판정한다 (트림 후 빈 문자열/복수 단어면 무시).
- High IL 윈도우 포커스 시 팝업 억제 (§7.5) — **결정됨 (2026-11-28)**: 해법 B (포커스 감지 기반 비활성화). UIAccess 매니페스트 기각.

### Phase 4: 팝업 UI

- DWM 둥근 모서리 + 그림자 (Win11+)
- egui 렌더링 (확정 2026-11-25; 직전 네이티브 WPF 결정을 대체)
- 멀티 모니터 DPI 대응
- 포커스 비탈취 (WS_EX_NOACTIVATE)
- 닫기는 × 버튼만 — NOACTIVATE 창은 Esc/바깥 클릭 이벤트를 받지 못해 불가 (2026-11-25 결정)

### Phase 5: 사전 연동

- 로컬 사전 데이터베이스 (SQLite/JSON)
- 온라인 API 폴백 (dictionaryapi.dev 등)
- 결과 캐시

### Phase 6: 안정성 & 권한

- High IL 대응 — **결정됨 (2026-11-28)**: 해법 B (포커스 감지 기반 비활성화). UIAccess 매니페스트 기각 (§7.5)
- Chromium DocumentRange 회피 검증
- Electron contenteditable 폴백
- 크래시/응답 정지 복구 (COM exception 처리)

### 기술 스택 제안

| 항목 | 선택 | 이유 |
|---|---|---|
| 언어 | **Rust + egui — 확정** (2026-11-25, 사용자 확인; 직전 C# .NET 8 + WPF 결정을 대체) | 상주 유틸이라 유휴 RAM 우선 (~15-25MB 추정), 단일 static exe · 런타임 0. 텍스트 감지 품질은 스택 무관(동일 COM API) |
| UIA 접근 | **네이티브 UIA COM API 직접** — `windows` 크레이트의 `IUIAutomation` 바인딩 (`CLSID_CUIAutomation8` 우선). 고위 래퍼 금지 (§7.7) | 성능·호환성 (2026-11-25 검증) |
| 훅 | `WH_KEYBOARD_LL` (단독) | 전용 단축키 트리거(§4.1) — 마우스 훅 불필요; Orbital `SystemHookManager` 패턴 참고, `windows` 크레이트로 재작성 |
| 팝업 렌더링 | **egui — 확정** (2026-11-25, 사용자 확인); WebView2·raw Win32 제외(대체됨) | 팝업 디자인이 핵심 경험 — 레이아웃·폰트·라운드/그림자 직접 컨트롤. 기존 egui pill UI의 DPI 처리 경험 재사용 |
| 사전 DB | SQLite (`rusqlite`) | 로컬 저장, 빠른 조회 |
| 빌드 | cargo (머신에 rustc 1.100 · cargo 설치 확인) — release 단일 static exe | 유휴 RAM ~15-25MB (추정 — Phase 1에서 실측) |
