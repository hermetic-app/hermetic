import Foundation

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
