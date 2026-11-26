import XCTest

@testable import HermeticOperatorKit

final class OperatorStateTests: XCTestCase {
  func testHistoricalTranscriptNeutralizesControlsWithoutInterpretingTerminalState() {
    let bytes = Array("before\rprogress".utf8) + [0x1B] + Array("[31mred".utf8) + [0x07, 0x0A]
    XCTAssertEqual(
      HistoricalTranscriptFormat.readable(bytes),
      "before\nprogress␛[31mred␇\n")
    XCTAssertEqual(
      HistoricalTranscriptFormat.readable(Array("line\r\nnext".utf8)), "line\nnext")
  }

  func testTerminalAutoRevealOccursOnlyOnceForEachLiveRun() {
    var state = TerminalAutoRevealState()
    XCTAssertFalse(state.shouldReveal(runID: "run-1", isLive: false))
    XCTAssertTrue(state.shouldReveal(runID: "run-1", isLive: true))
    XCTAssertFalse(state.shouldReveal(runID: "run-1", isLive: true))
    XCTAssertFalse(state.shouldReveal(runID: "run-1", isLive: false))
    XCTAssertTrue(state.shouldReveal(runID: "run-2", isLive: true))
  }

  func testTerminalPaneDefaultsToFourRowsAtEachExtreme() {
    let compact = TerminalPaneSizing.targetHeight(
      mode: .compact, availableHeight: 800, lineHeight: 16, terminalChromeHeight: 40,
      reviewChromeHeight: 34, dividerThickness: 1, savedCompactHeight: nil,
      savedExpandedHeight: nil)
    XCTAssertEqual(compact, 104)
    let expanded = TerminalPaneSizing.targetHeight(
      mode: .expanded, availableHeight: 800, lineHeight: 16, terminalChromeHeight: 40,
      reviewChromeHeight: 34, dividerThickness: 1, savedCompactHeight: nil,
      savedExpandedHeight: nil)
    XCTAssertEqual(expanded, 701)
  }

  func testTerminalPaneUsesSavedSizesAndClampsToAvailableSpace() {
    XCTAssertEqual(TerminalPaneMode.compact.toggled, .expanded)
    XCTAssertEqual(TerminalPaneMode.expanded.toggled, .compact)
    XCTAssertEqual(
      TerminalPaneSizing.targetHeight(
        mode: .compact, availableHeight: 900, lineHeight: 15, terminalChromeHeight: 40,
        reviewChromeHeight: 35, dividerThickness: 1, savedCompactHeight: 180,
        savedExpandedHeight: 650),
      180)
    XCTAssertEqual(
      TerminalPaneSizing.targetHeight(
        mode: .expanded, availableHeight: 500, lineHeight: 15, terminalChromeHeight: 40,
        reviewChromeHeight: 35, dividerThickness: 1, savedCompactHeight: 180,
        savedExpandedHeight: 650),
      404)
  }

  func testReviewModesHaveStableMenuParity() {
    XCTAssertEqual(
      ReviewPresentationMode.allCases.map(\.title), ["Source", "Full Diff", "Command Diff"])
    XCTAssertEqual(ReviewPresentationMode.allCases.map(\.keyEquivalent), ["1", "2", "3"])
    XCTAssertEqual(ReviewPresentationMode.allCases.map(\.rawValue), [0, 1, 2])
  }

  func testPaneCommandsAndLayoutRestorationKeysAreStable() {
    XCTAssertEqual(Set(OperatorPane.allCases), Set([.sidebar, .terminal, .inspector]))
    XCTAssertEqual(OperatorPane.sidebar.keyEquivalent, "s")
    XCTAssertEqual(OperatorPane.terminal.keyEquivalent, "`")
    XCTAssertEqual(OperatorPane.inspector.keyEquivalent, "i")
    XCTAssertFalse(OperatorLayoutContract.workspaceAutosaveName.isEmpty)
    XCTAssertFalse(OperatorLayoutContract.reviewTerminalAutosaveName.isEmpty)
    XCTAssertFalse(OperatorLayoutContract.inspectorAutosaveName.isEmpty)
    XCTAssertFalse(OperatorLayoutContract.navigationAutosaveName.isEmpty)
    XCTAssertEqual(OperatorLayoutContract.findingsOverlayWidthFraction, 0.8)
    XCTAssertEqual(OperatorLayoutContract.findingsOverlayTrailingInset, 24)
    XCTAssertGreaterThanOrEqual(OperatorLayoutContract.statusFontSize, 15)
    XCTAssertGreaterThanOrEqual(OperatorLayoutContract.statusHorizontalPadding, 12)
    XCTAssertGreaterThanOrEqual(OperatorLayoutContract.statusVerticalPadding, 9)
    XCTAssertGreaterThanOrEqual(OperatorLayoutContract.minimumWindowWidth, 980)
    XCTAssertGreaterThanOrEqual(OperatorLayoutContract.minimumWindowHeight, 680)
  }

  func testVersionIDsAreUppercasedOnlyForDisplay() {
    let canonical = "a1b2c3d4-e5f6"
    XCTAssertEqual(OperatorDisplayFormat.versionID(canonical), "A1B2C3D4-E5F6")
    XCTAssertEqual(canonical, "a1b2c3d4-e5f6")
  }

  func testReviewedVersionCannotBeMarkedReviewedAgain() {
    XCTAssertTrue(
      VersionReviewAction.isEnabled(
        serviceAvailable: true, hasSelection: true, reviewed: false))
    XCTAssertFalse(
      VersionReviewAction.isEnabled(
        serviceAvailable: true, hasSelection: true, reviewed: true))
    XCTAssertFalse(
      VersionReviewAction.isEnabled(
        serviceAvailable: true, hasSelection: false, reviewed: false))
    XCTAssertFalse(
      VersionReviewAction.isEnabled(
        serviceAvailable: false, hasSelection: true, reviewed: false))
  }

  func testSystemIDsAreUppercasedInDisplayedHistoryWithoutChangingStepIDs() {
    let canonical: [String: Any] = [
      "run": ["id": "ab12-cd34", "version_id": "ef56-ab78"],
      "attempts": [["id": "cd34-ef56", "step_id": "preserveCase"]],
    ]
    let displayed =
      OperatorDisplayFormat.uppercasingSystemIdentifiers(in: canonical)
      as! [String: Any]
    let run = displayed["run"] as! [String: Any]
    let attempt = (displayed["attempts"] as! [[String: Any]])[0]
    XCTAssertEqual(run["id"] as? String, "AB12-CD34")
    XCTAssertEqual(run["version_id"] as? String, "EF56-AB78")
    XCTAssertEqual(attempt["id"] as? String, "CD34-EF56")
    XCTAssertEqual(attempt["step_id"] as? String, "preserveCase")
  }

  func testRunActionsAreContextualAndKeepEscalationInOverflow() {
    let running = RunActionAvailability(
      lifecycle: "active", advancement: "automatic", readiness: "executing",
      attemptRunning: true, manualEnabled: false)
    XCTAssertEqual(running.primary, .cancelStep)
    XCTAssertEqual(running.overflow, [.terminateShell, .forceKill])

    let failed = RunActionAvailability(
      lifecycle: "active", advancement: "paused_failure", readiness: "ready",
      attemptRunning: false, manualEnabled: false)
    XCTAssertEqual(failed.primary, .retryStep)
    XCTAssertEqual(failed.secondary, [.continueRun, .skipStep])
    XCTAssertTrue(failed.overflow.contains(.restartRun))
  }

  func testManualRunActionsRequireExplicitResume() {
    let enabled = RunActionAvailability(
      lifecycle: "active", advancement: "paused_manual", readiness: "ready",
      attemptRunning: false, manualEnabled: true)
    XCTAssertNil(enabled.primary)
    XCTAssertEqual(enabled.status, "Manual input enabled — off script")
    let disabled = RunActionAvailability(
      lifecycle: "active", advancement: "paused_manual", readiness: "ready",
      attemptRunning: false, manualEnabled: false)
    XCTAssertNil(disabled.primary)
    XCTAssertEqual(disabled.status, "Resume required")
  }

  func testPrimaryActionRemainsVisibleButDisabledDuringManualHandoff() {
    let active = PrimaryRunActionPresentation(
      available: .cancelStep, previous: nil, manualInput: .disabled)
    XCTAssertEqual(active.action, .cancelStep)
    XCTAssertTrue(active.isVisible)
    XCTAssertTrue(active.isEnabled)

    let manual = PrimaryRunActionPresentation(
      available: nil, previous: active.action, manualInput: .enabledOffScript)
    XCTAssertEqual(manual.action, .cancelStep)
    XCTAssertTrue(manual.isVisible)
    XCTAssertFalse(manual.isEnabled)

    let awaitingResume = PrimaryRunActionPresentation(
      available: nil, previous: manual.action, manualInput: .disabledResumeRequired)
    XCTAssertEqual(awaitingResume.action, .cancelStep)
    XCTAssertTrue(awaitingResume.isVisible)
    XCTAssertFalse(awaitingResume.isEnabled)

    let inactive = PrimaryRunActionPresentation(
      available: nil, previous: awaitingResume.action, manualInput: .disabled)
    XCTAssertNil(inactive.action)
    XCTAssertFalse(inactive.isVisible)
  }

  func testFinishedRunHasNoLiveActions() {
    let finished = RunActionAvailability(
      lifecycle: "finished", advancement: "awaiting_approval", readiness: "exited",
      attemptRunning: false, manualEnabled: false)
    XCTAssertNil(finished.primary)
    XCTAssertTrue(finished.secondary.isEmpty)
    XCTAssertTrue(finished.overflow.isEmpty)
    XCTAssertTrue(finished.disclosureAvailable)
    let interrupted = RunActionAvailability(
      lifecycle: "interrupted", advancement: "paused_unknown", readiness: "exited",
      attemptRunning: false, manualEnabled: false)
    XCTAssertFalse(interrupted.disclosureAvailable)
  }

  func testClientCWDIsSuggestedButRemainsOverridable() {
    XCTAssertEqual(
      InitialCWDSource.label(value: "/srv/project", clientSuggestion: "/srv/project"),
      "Client suggestion")
    XCTAssertEqual(
      InitialCWDSource.label(value: "/tmp/operator-choice", clientSuggestion: "/srv/project"),
      "Operator override")
    XCTAssertEqual(
      InitialCWDSource.label(value: "/tmp/operator-choice", clientSuggestion: nil),
      "Operator value")
  }

  func testApprovalScopeIsExactAndVersionChangeInvalidatesIt() {
    var state = OperatorViewState()
    state.selectVersion("v1")
    state.recordApproval(
      ApprovalSnapshot(
        versionID: "v1", environmentRevisionID: "e1", initialCWD: "/tmp",
        shell: "/bin/bash", scope: .selected(["a", "c"])
      ))
    XCTAssertEqual(state.approval?.scope.orderedStepIDs, ["a", "c"])
    state.selectVersion("v2")
    XCTAssertNil(state.approval)
  }

  func testApprovalDropdownChoicesMapToExactDisplayedScope() {
    let stepIDs = ["a", "b", "c"]
    let selected = IndexSet([0, 2])
    XCTAssertEqual(
      ApprovalScopeChoice.titles(stepCount: 3, selectedCount: 2),
      ["Select a Step", "Selected Steps (2)", "Whole Runbook (3)"])
    XCTAssertEqual(
      ApprovalScopeChoice.one.scope(stepIDs: stepIDs, selectedIndexes: selected), .one("a"))
    XCTAssertEqual(
      ApprovalScopeChoice.selected.scope(stepIDs: stepIDs, selectedIndexes: selected),
      .selected(["a", "c"]))
    XCTAssertEqual(
      ApprovalScopeChoice.all.scope(stepIDs: stepIDs, selectedIndexes: selected),
      .all(["a", "b", "c"]))
  }

  func testManualInputDisableRequiresExplicitResumeAndBlocksPasteRace() {
    var state = OperatorViewState()
    XCTAssertFalse(state.acceptsKeyboardOrPaste)
    state.setManualInput(true)
    XCTAssertTrue(state.acceptsKeyboardOrPaste)
    state.setManualInput(false)
    XCTAssertFalse(state.acceptsKeyboardOrPaste)
    XCTAssertEqual(state.manualInput, .disabledResumeRequired)
    state.confirmResume()
    XCTAssertEqual(state.manualInput, .disabled)
  }

  func testNewRunResetsManualInputGate() {
    var state = OperatorViewState()
    state.setManualInput(true)
    state.startRun()
    XCTAssertEqual(state.manualInput, .disabled)
    XCTAssertFalse(state.acceptsKeyboardOrPaste)
  }

  func testBackendManualStateRestoresCheckboxGateAndResumeRequirement() {
    var state = OperatorViewState()
    state.synchronizeManualInput(enabled: true, resumeRequired: false)
    XCTAssertEqual(state.manualInput, .enabledOffScript)
    XCTAssertTrue(state.acceptsKeyboardOrPaste)
    state.synchronizeManualInput(enabled: false, resumeRequired: true)
    XCTAssertEqual(state.manualInput, .disabledResumeRequired)
    XCTAssertFalse(state.acceptsKeyboardOrPaste)
    state.synchronizeManualInput(enabled: false, resumeRequired: false)
    XCTAssertEqual(state.manualInput, .disabled)
  }

  func testLiveRunsRequireExplicitCloseChoice() {
    var state = OperatorViewState()
    XCTAssertEqual(state.closeDisposition, .closeImmediately)
    state.setLiveRuns(["run-1", "run-2"])
    XCTAssertEqual(state.closeDisposition, .requireLiveRunChoice(["run-1", "run-2"]))
  }

  func testAccessibleStateLabelsDistinguishOffScriptAndIncompleteCapture() {
    var state = OperatorViewState()
    state.setManualInput(true)
    XCTAssertTrue(state.manualAccessibilityLabel.contains("off script"))
    state.setCaptureState("failed", incomplete: true)
    XCTAssertEqual(state.captureLabel, "Capture failed, transcript incomplete")
  }

  func testRetryAndRestartRemainDistinctCommands() {
    let retry = ["type": "retry", "run_id": "r1", "step_id": "s1"]
    let restart = ["type": "prepare_run", "version_id": "v1", "environment_revision_id": "e1"]
    XCTAssertNotEqual(retry["type"], restart["type"])
  }

  func testDisclosureConfirmationBindsExactDestinationAndPreview() {
    let confirmation = DisclosureConfirmation(
      destinationClientID: "client-a", previewDigest: "preview-1", payloadSHA256: "payload-1")
    XCTAssertTrue(
      confirmation.permitsRelease(destinationClientID: "client-a", previewDigest: "preview-1"))
    XCTAssertFalse(
      confirmation.permitsRelease(destinationClientID: "client-b", previewDigest: "preview-1"))
    XCTAssertFalse(
      confirmation.permitsRelease(destinationClientID: "client-a", previewDigest: "preview-2"))
  }

  func testCleanupConfirmationRejectsARegeneratedPlan() {
    let confirmation = CleanupConfirmation(planDigest: "dependency-plan-1")
    XCTAssertTrue(confirmation.permitsDeletion(currentPlanDigest: "dependency-plan-1"))
    XCTAssertFalse(confirmation.permitsDeletion(currentPlanDigest: "dependency-plan-2"))
  }
}
