import Foundation

public enum HistoricalTranscriptFormat {
  public static func readable(_ bytes: [UInt8]) -> String {
    var output: [UInt8] = []
    var index = 0
    while index < bytes.count {
      let byte = bytes[index]
      if byte == 13 {
        output.append(10)
        if index + 1 < bytes.count, bytes[index + 1] == 10 { index += 1 }
      } else if byte == 10 || byte == 9 {
        output.append(byte)
      } else if byte < 32 {
        output.append(contentsOf: String(UnicodeScalar(0x2400 + UInt32(byte))!).utf8)
      } else if byte == 127 {
        output.append(contentsOf: "␡".utf8)
      } else {
        output.append(byte)
      }
      index += 1
    }
    return String(decoding: output, as: UTF8.self)
  }
}

public enum ReviewPresentationMode: Int, CaseIterable, Equatable, Sendable {
  case source
  case fullDiff
  case commandDiff

  public var title: String {
    switch self {
    case .source: "Source"
    case .fullDiff: "Full Diff"
    case .commandDiff: "Command Diff"
    }
  }

  public var keyEquivalent: String { String(rawValue + 1) }
}

public enum OperatorPane: String, CaseIterable, Equatable, Sendable {
  case sidebar
  case terminal
  case inspector

  public var keyEquivalent: String {
    switch self {
    case .sidebar: "s"
    case .terminal: "`"
    case .inspector: "i"
    }
  }
}

public enum OperatorLayoutContract {
  public static let minimumWindowWidth = 980
  public static let minimumWindowHeight = 680
  public static let workspaceAutosaveName = "HermeticWorkspaceSplitView"
  public static let reviewTerminalAutosaveName = "HermeticReviewTerminalSplitView"
  public static let inspectorAutosaveName = "HermeticInspectorSectionSplitView"
  public static let navigationAutosaveName = "HermeticNavigationSectionSplitView"
  public static let findingsOverlayWidthFraction = 0.8
  public static let findingsOverlayTrailingInset = 24
  public static let statusFontSize = 15
  public static let statusHorizontalPadding = 12
  public static let statusVerticalPadding = 9
}

public enum OperatorDisplayFormat {
  private static let systemIdentifierKeys: Set<String> = [
    "id", "approval_id", "attempt_id", "affected_attempt_id", "client_id", "disclosure_id",
    "environment_revision_id", "parent_version_id", "project_id", "run_id", "runbook_id",
    "session_id", "version_id",
  ]

  public static func identifier(_ id: String) -> String { id.uppercased() }
  public static func versionID(_ id: String) -> String { identifier(id) }

  public static func uppercasingSystemIdentifiers(in value: Any) -> Any {
    if let dictionary = value as? [String: Any] {
      return dictionary.reduce(into: [String: Any]()) { result, entry in
        let nested = uppercasingSystemIdentifiers(in: entry.value)
        if systemIdentifierKeys.contains(entry.key), let id = nested as? String {
          result[entry.key] = identifier(id)
        } else {
          result[entry.key] = nested
        }
      }
    }
    if let array = value as? [Any] {
      return array.map { uppercasingSystemIdentifiers(in: $0) }
    }
    return value
  }
}

public enum VersionReviewAction {
  public static func isEnabled(
    serviceAvailable: Bool, hasSelection: Bool, reviewed: Bool
  ) -> Bool {
    serviceAvailable && hasSelection && !reviewed
  }
}

public enum TerminalPaneMode: String, Equatable, Sendable {
  case compact
  case expanded

  public var toggled: Self { self == .compact ? .expanded : .compact }
}

public enum TerminalPaneSizing {
  public static func targetHeight(
    mode: TerminalPaneMode, availableHeight: Double, lineHeight: Double,
    terminalChromeHeight: Double, reviewChromeHeight: Double, dividerThickness: Double,
    savedCompactHeight: Double?, savedExpandedHeight: Double?
  ) -> Double {
    let compactDefault = terminalChromeHeight + (4 * lineHeight)
    let reviewMinimum = reviewChromeHeight + (4 * lineHeight)
    let maximumTerminalHeight =
      max(compactDefault, availableHeight - dividerThickness - reviewMinimum)
    let requested =
      mode == .compact
      ? savedCompactHeight ?? compactDefault
      : savedExpandedHeight ?? maximumTerminalHeight
    return min(max(requested, compactDefault), maximumTerminalHeight)
  }
}

public enum NavigationDestination: Equatable, Sendable {
  case runbook(projectID: String, sessionID: String, runbookID: String)
  case recentRuns
  case run(String)
}

public enum RunAction: String, CaseIterable, Equatable, Sendable {
  case cancelStep
  case retryStep
  case continueRun
  case skipStep
  case resumeAutomation
  case finishRun
  case restartRun
  case terminateShell
  case forceKill
}

public struct RunActionAvailability: Equatable, Sendable {
  public let primary: RunAction?
  public let secondary: [RunAction]
  public let overflow: [RunAction]
  public let status: String
  public let disclosureAvailable: Bool

  public init(
    lifecycle: String, advancement: String, readiness: String, attemptRunning: Bool,
    manualEnabled: Bool
  ) {
    disclosureAvailable = lifecycle == "finished"
    if lifecycle == "finished" || lifecycle == "interrupted" {
      primary = nil
      secondary = []
      overflow = []
      status = lifecycle == "finished" ? "Run finished" : "Run interrupted"
    } else if lifecycle == "starting" || readiness == "starting" {
      primary = nil
      secondary = []
      overflow = [.terminateShell, .forceKill]
      status = "Starting shell…"
    } else if advancement == "paused_manual" {
      primary = nil
      secondary = attemptRunning ? [.cancelStep] : []
      overflow = [.restartRun, .terminateShell, .forceKill]
      status = manualEnabled ? "Manual input enabled — off script" : "Resume required"
    } else if advancement == "paused_failure" {
      primary = .retryStep
      secondary = [.continueRun, .skipStep]
      overflow = [.restartRun, .terminateShell, .forceKill]
      status = "Step failed — operator decision required"
    } else if advancement == "paused_storage" {
      primary = nil
      secondary = []
      overflow = [.terminateShell, .forceKill]
      status = "Capture storage requires attention"
    } else if advancement == "paused_unknown" || readiness == "lost" || readiness == "exited" {
      primary = readiness == "ready" && !manualEnabled ? .resumeAutomation : nil
      secondary = []
      overflow = [.restartRun, .terminateShell, .forceKill]
      status = "Shell outcome or readiness is unknown"
    } else if advancement == "automatic" && attemptRunning {
      primary = .cancelStep
      secondary = []
      overflow = [.terminateShell, .forceKill]
      status = "Executing approved step"
    } else if advancement == "awaiting_approval" {
      primary = .finishRun
      secondary = []
      overflow = [.restartRun, .terminateShell, .forceKill]
      status = "Approved scope complete"
    } else {
      primary = nil
      secondary = []
      overflow = [.terminateShell, .forceKill]
      status = "Run active"
    }
  }
}

public struct PrimaryRunActionPresentation: Equatable, Sendable {
  public let action: RunAction?
  public let isVisible: Bool
  public let isEnabled: Bool

  public init(available: RunAction?, previous: RunAction?, manualInput: ManualInputState) {
    if let available {
      action = available
      isVisible = true
      isEnabled = true
    } else if manualInput != .disabled, let previous {
      action = previous
      isVisible = true
      isEnabled = false
    } else {
      action = nil
      isVisible = false
      isEnabled = false
    }
  }
}

public enum ApprovalScope: Equatable, Sendable {
  case one(String)
  case selected([String])
  case all([String])

  public var orderedStepIDs: [String] {
    switch self {
    case .one(let id): [id]
    case .selected(let ids), .all(let ids): ids
    }
  }

  public var label: String {
    switch self {
    case .one: "One step"
    case .selected(let ids): "Selected sequence (\(ids.count))"
    case .all(let ids): "Whole runbook (\(ids.count))"
    }
  }
}

public enum ApprovalScopeChoice: Int, CaseIterable, Equatable, Sendable {
  case one
  case selected
  case all

  public static func titles(stepCount: Int, selectedCount: Int) -> [String] {
    [
      selectedCount == 1 ? "Selected Step" : "Select a Step",
      "Selected Steps (\(selectedCount))",
      "Whole Runbook (\(stepCount))",
    ]
  }

  public func scope(stepIDs: [String], selectedIndexes: IndexSet) -> ApprovalScope? {
    switch self {
    case .one:
      guard let index = selectedIndexes.first, stepIDs.indices.contains(index) else { return nil }
      return .one(stepIDs[index])
    case .selected:
      let selectedIDs = selectedIndexes.compactMap {
        stepIDs.indices.contains($0) ? stepIDs[$0] : nil
      }
      return selectedIDs.isEmpty ? nil : .selected(selectedIDs)
    case .all:
      return stepIDs.isEmpty ? nil : .all(stepIDs)
    }
  }
}

public struct ApprovalSnapshot: Equatable, Sendable {
  public let versionID: String
  public let environmentRevisionID: String
  public let initialCWD: String
  public let shell: String
  public let scope: ApprovalScope

  public init(
    versionID: String,
    environmentRevisionID: String,
    initialCWD: String,
    shell: String,
    scope: ApprovalScope
  ) {
    self.versionID = versionID
    self.environmentRevisionID = environmentRevisionID
    self.initialCWD = initialCWD
    self.shell = shell
    self.scope = scope
  }
}

public enum InitialCWDSource: Equatable, Sendable {
  public static func label(value: String, clientSuggestion: String?) -> String {
    guard let clientSuggestion else { return "Operator value" }
    return value == clientSuggestion ? "Client suggestion" : "Operator override"
  }
}

public enum ManualInputState: Equatable, Sendable {
  case disabled
  case enabledOffScript
  case disabledResumeRequired
}

public struct TerminalAutoRevealState: Equatable, Sendable {
  public private(set) var revealedRunID: String?

  public init() {}

  public mutating func shouldReveal(runID: String, isLive: Bool) -> Bool {
    guard isLive, revealedRunID != runID else { return false }
    revealedRunID = runID
    return true
  }
}

public enum CloseDisposition: Equatable, Sendable {
  case closeImmediately
  case requireLiveRunChoice([String])
}

public struct DisclosureConfirmation: Equatable, Sendable {
  public let destinationClientID: String
  public let previewDigest: String
  public let payloadSHA256: String

  public init(destinationClientID: String, previewDigest: String, payloadSHA256: String) {
    self.destinationClientID = destinationClientID
    self.previewDigest = previewDigest
    self.payloadSHA256 = payloadSHA256
  }

  public func permitsRelease(destinationClientID: String, previewDigest: String) -> Bool {
    self.destinationClientID == destinationClientID && self.previewDigest == previewDigest
  }
}

public struct CleanupConfirmation: Equatable, Sendable {
  public let planDigest: String

  public init(planDigest: String) { self.planDigest = planDigest }

  public func permitsDeletion(currentPlanDigest: String) -> Bool {
    planDigest == currentPlanDigest
  }
}

public struct OperatorViewState: Equatable, Sendable {
  public private(set) var selectedVersionID: String?
  public private(set) var approval: ApprovalSnapshot?
  public private(set) var manualInput: ManualInputState = .disabled
  public private(set) var liveRunIDs: [String] = []
  public private(set) var serviceAvailable = true
  public private(set) var captureLabel = "Capture unavailable"

  public init() {}

  public mutating func selectVersion(_ id: String) {
    if selectedVersionID != id {
      selectedVersionID = id
      approval = nil
    }
  }

  public mutating func recordApproval(_ snapshot: ApprovalSnapshot) {
    precondition(snapshot.versionID == selectedVersionID)
    approval = snapshot
  }

  public mutating func startRun() {
    manualInput = .disabled
  }

  public mutating func setManualInput(_ enabled: Bool) {
    manualInput = enabled ? .enabledOffScript : .disabledResumeRequired
  }

  public mutating func confirmResume() {
    guard manualInput == .disabledResumeRequired else { return }
    manualInput = .disabled
  }

  public mutating func synchronizeManualInput(enabled: Bool, resumeRequired: Bool) {
    manualInput =
      enabled ? .enabledOffScript : (resumeRequired ? .disabledResumeRequired : .disabled)
  }

  public var acceptsKeyboardOrPaste: Bool {
    manualInput == .enabledOffScript
  }

  public mutating func setLiveRuns(_ ids: [String]) {
    liveRunIDs = ids
  }

  public mutating func setServiceAvailable(_ available: Bool) {
    serviceAvailable = available
  }

  public mutating func setCaptureState(_ state: String, incomplete: Bool) {
    captureLabel = incomplete ? "Capture \(state), transcript incomplete" : "Capture \(state)"
  }

  public var closeDisposition: CloseDisposition {
    liveRunIDs.isEmpty ? .closeImmediately : .requireLiveRunChoice(liveRunIDs)
  }

  public var manualAccessibilityLabel: String {
    switch manualInput {
    case .disabled: "Manual terminal input disabled"
    case .enabledOffScript: "Manual terminal input enabled, off script, automation paused"
    case .disabledResumeRequired: "Manual terminal input disabled, explicit resume required"
    }
  }
}
