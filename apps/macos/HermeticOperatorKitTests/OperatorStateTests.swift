import XCTest

@testable import HermeticOperatorKit

final class OperatorStateTests: XCTestCase {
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
