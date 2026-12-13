# Test Case Coverage Matrix — 003-dioxus-port

Generated: 2026-12-14

## FR Coverage

| FR ID | Description (short) | Covered by | Status |
|-------|--------------------|-----------:|--------|
| RPI-DIOX-FR-001 | src/app/ MUST be a Dioxus 0.7 fullstack application | TC-004 | ✅ |
| RPI-DIOX-FR-002 | src/host/ MUST stay framework-free and unchanged in | TC-021 | ✅ |
| RPI-DIOX-FR-003 | Every current action MUST become a #[server] function | TC-005, TC-006, TC-007 | ✅ |
| RPI-DIOX-FR-004 | The server MUST be a single static | TC-017 | ✅ |
| RPI-DIOX-FR-005 | deploy/deploy.sh MUST build both artefacts | TC-017, TC-018 | ✅ |
| RPI-DIOX-FR-006 | The build MUST NOT require dx or any tool outside the | TC-019 | ✅ |
| RPI-DIOX-FR-007 | A control's value MUST be client state: a live refresh or | TC-001, TC-002, TC-003 | ✅ |
| RPI-DIOX-FR-008 | Live data (player, queue, system, bluetooth, audio, | TC-009, TC-010, TC-011, TC-024 | ✅ |
| RPI-DIOX-FR-009 | The fragment surface MUST be gone: no /frag/* route, | TC-008 | ✅ |
| RPI-DIOX-FR-010 | Actions MUST still work without wasm: each action MUST | TC-004, TC-005, TC-028 | ✅ |
| RPI-DIOX-FR-011 | The microphone recorder MUST live in the wasm client | TC-012, TC-013, TC-014, TC-015, TC-016, TC-025 | ✅ |
| RPI-DIOX-FR-012 | The player page MUST keep its artwork route, its | TC-023 | ✅ |
| RPI-DIOX-FR-013 | Basic auth MUST apply to the public host the same way it | TC-020 | ✅ |
| RPI-DIOX-FR-014 | The visual language, tokens, responsive breakpoints and | TC-022 | ✅ |
| RPI-DIOX-FR-015 | A panel that fails MUST render an inline error strip | TC-007, TC-011 | ✅ |
| RPI-DIOX-FR-016 | The app MUST carry component tests for the logic it owns | TC-026 | ✅ |
| RPI-DIOX-FR-017 | Parity MUST be checked per panel against a recorded | TC-027 | ✅ |

## User Story Coverage

| US | Test cases | Status |
|----|-----------|--------|
| US1 A control I am touching stays where I put it | TC-001, TC-002, TC-003 | ✅ |
| US2 Every existing page and action still works | TC-004, TC-005, TC-006, TC-007, TC-008, TC-022, TC-023, TC-027, TC-028 | ✅ |
| US3 The measurement page runs in the client bundle | TC-012, TC-013, TC-014, TC-015, TC-016 | ✅ |
| US4 Live panels without fragment polling | TC-009, TC-010, TC-011 | ✅ |
| US5 One static binary, deployed as it is today | TC-017, TC-018, TC-019, TC-020 | ✅ |

## Edge Case Coverage

| Edge case | Test case | Status |
|-----------|-----------|--------|
| EC1 Hydration never runs (wasm blocked, old browser) → the server-rendere… | TC-004, TC-028 | ✅ |
| EC2 A server function returns an error → the component shows the message… | TC-007, TC-011 | ✅ |
| EC3 A slider is dragged but not submitted, then the poll arrives → the sl… | TC-001 | ✅ |
| EC4 Two clients change the same setting → the second poll shows the store… | TC-024 | ✅ |
| EC5 Microphone permission denied, or a take with zero detected chirps → v… | TC-015 | ✅ |
| EC6 `MediaRecorder` missing but `mediaDevices` present (older WebView) →… | TC-014 | ✅ |
| EC7 A run is stopped and AirPlay starts → the hold releases and the recei… | TC-025 | ✅ |
| EC8 Bundle larger than the 3 MB budget → the deploy fails loudly rather t… | TC-018 | ✅ |
| EC9 `basic auth` on the public host and no auth on the LAN → unchanged, i… | TC-020 | ✅ |

## Summary
- FRs covered: 17 / 17
- User stories covered: 5 / 5
- Edge cases covered: 9 / 9
- ❌ Missing coverage: none
