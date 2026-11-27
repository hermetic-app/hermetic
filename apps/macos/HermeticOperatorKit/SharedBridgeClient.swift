import CryptoKit
import Darwin
import Foundation

private struct PendingOperatorEffect: Codable {
  let digest: String
  let key: String
  let scope: String
  let type: String
  let revision: UInt64?
}

private final class SharedRequest: @unchecked Sendable {
  let object: [String: Any]
  let completion: BridgeClient.Completion

  init(_ object: [String: Any], _ completion: @escaping BridgeClient.Completion) {
    self.object = object
    self.completion = completion
  }
}

/// Protocol 2 client for the supervised helper shared by AppKit and Tauri.
public final class SharedBridgeClient: @unchecked Sendable {
  public typealias Completion = BridgeClient.Completion

  private let queue = DispatchQueue(label: "hermetic.appkit.operator-socket", qos: .userInitiated)
  private var socketPath = ""
  private var credential = ""
  private var journalPath = ""
  private var pending: [PendingOperatorEffect] = []
  private var runRevisions: [String: UInt64] = [:]
  public var onTermination: (@MainActor (String) -> Void)?

  public init() {}

  public func start(executable: String, runtimeRoot: String, fakeSecrets: Bool) throws {
    let environment = ProcessInfo.processInfo.environment
    let overrideSocket = environment["HERMETIC_OPERATOR_SOCKET"]
    let overrideCredential = environment["HERMETIC_OPERATOR_CREDENTIAL_FILE"]
    if (overrideSocket == nil) != (overrideCredential == nil) {
      throw BridgeClientError.unavailable("socket and credential overrides must be set together")
    }
    if let overrideSocket, let overrideCredential {
      socketPath = overrideSocket
      credential = try Self.loadCredential(overrideCredential)
      journalPath =
        URL(fileURLWithPath: overrideCredential).deletingLastPathComponent()
        .appendingPathComponent("appkit-effect-journal.json").path
    } else {
      let root = URL(fileURLWithPath: runtimeRoot, isDirectory: true)
      guard root.path.hasPrefix("/") else {
        throw BridgeClientError.unavailable("operator runtime root must be absolute")
      }
      let helper = Process()
      helper.executableURL = URL(fileURLWithPath: executable)
      helper.arguments = ["--ensure-service", root.path]
      var childEnvironment = environment
      if fakeSecrets {
        childEnvironment["HERMETIC_OPERATOR_RUNTIME_ROOT"] = root.path
        childEnvironment["HERMETIC_OPERATOR_FAKE_SECRETS"] = "1"
      }
      helper.environment = childEnvironment
      let output = Pipe()
      helper.standardOutput = output
      helper.standardError = FileHandle.standardError
      try helper.run()
      helper.waitUntilExit()
      guard helper.terminationStatus == 0 else {
        throw BridgeClientError.unavailable("shared operator helper could not be started")
      }
      socketPath = root.appendingPathComponent("ipc/operator.sock").path
      let credentialPath = root.appendingPathComponent("ipc/operator.credential").path
      credential = try Self.loadCredential(credentialPath)
      journalPath = root.appendingPathComponent("ipc/appkit-effect-journal.json").path
    }
    try Self.requirePrivateSocket(socketPath)
    pending = try Self.loadPending(journalPath)
  }

  public func request(_ object: [String: Any], completion: @escaping Completion) {
    let item = SharedRequest(object, completion)
    queue.async { [weak self] in
      let result: Result<Any, Error>
      do {
        result = .success(try self?.perform(item.object) ?? NSNull())
      } catch {
        result = .failure(error)
      }
      Task { @MainActor in item.completion(result) }
    }
  }

  public func stop() {
    // The supervised helper remains alive while either frontend is closed.
  }

  public func pendingEffectSummary() -> String {
    queue.sync {
      pending.isEmpty
        ? "No unresolved AppKit effects."
        : pending.map { "\($0.type) · \($0.scope)" }.joined(separator: "\n")
    }
  }

  public func acknowledgePendingAfterInspection() throws {
    try queue.sync {
      let previous = pending
      pending.removeAll()
      do {
        try savePending()
      } catch {
        pending = previous
        throw error
      }
    }
  }

  private func perform(_ object: [String: Any]) throws -> Any {
    guard let type = object["type"] as? String else { throw BridgeClientError.invalidResponse }
    if type == "poll" { return NSNull() }
    if type == "run_detail" { return try runDetail(object) }
    if type == "masked_transcript" { return try maskedTranscript(object) }
    return try socketRequest(object, effect: !Self.readTypes.contains(type))
  }

  private static let readTypes: Set<String> = [
    "projects", "sessions", "runbooks", "versions", "version", "compare", "runs",
    "run_snapshot", "events_page", "live_runs", "live_output", "live_output_page",
    "masked_transcript_tail", "clients", "disclosures", "preview_disclosure",
    "preview_export", "preview_runbook_export", "retention_settings", "retention_pressure",
    "deletion_job", "environment_choices",
  ]

  private func runDetail(_ original: [String: Any]) throws -> Any {
    guard let runID = original["run_id"] as? String else { throw BridgeClientError.invalidResponse }
    var detail = try dictionary(
      socketRequest(
        ["type": "run_snapshot", "run_id": runID], effect: false))
    var events: [[String: Any]] = []
    var cursor: UInt64 = 0
    var hasMore = true
    for _ in 0..<50 where hasMore {
      let page = try dictionary(
        socketRequest(
          ["type": "events_page", "run_id": runID, "after_sequence": cursor, "limit": 100],
          effect: false))
      events.append(contentsOf: page["events"] as? [[String: Any]] ?? [])
      cursor = (page["next_sequence"] as? NSNumber)?.uint64Value ?? cursor
      hasMore = page["has_more"] as? Bool ?? false
    }
    detail["events"] = events
    detail["events_truncated"] = hasMore
    return detail
  }

  private func maskedTranscript(_ original: [String: Any]) throws -> Any {
    guard let runID = original["run_id"] as? String else { throw BridgeClientError.invalidResponse }
    let tail = try dictionary(
      socketRequest(
        ["type": "masked_transcript_tail", "run_id": runID], effect: false))
    let text = tail["text"] as? String ?? ""
    return [
      "bytes_base64": Data(text.utf8).base64EncodedString(),
      "truncated": tail["truncated"] as? Bool ?? false,
      "masking": "best_effort_exact_known_values",
    ] as [String: Any]
  }

  private func socketRequest(_ object: [String: Any], effect: Bool) throws -> Any {
    var request = object
    let requestID = UUID().uuidString
    request["request_id"] = requestID
    request["protocol_version"] = 2
    request["credential"] = credential
    let type = object["type"] as? String ?? ""
    if effect {
      let scope = Self.scope(object)
      if ["approve", "retry", "intent"].contains(type),
        request["expected_run_revision"] == nil
      {
        guard let runID = object["run_id"] as? String else {
          throw BridgeClientError.invalidResponse
        }
        let revision =
          try pending.first(where: { $0.scope == scope })?.revision
          ?? currentRevision(runID)
        request["expected_run_revision"] = revision
      }
      let digest = try Self.digest(object, revision: request["expected_run_revision"])
      if let conflict = pending.first(where: { $0.scope == scope && $0.digest != digest }) {
        throw BridgeClientError.rejected(
          "A prior \(conflict.type) request may have acted. Inspect durable state and reconcile it before changing this action."
        )
      }
      let key: String
      if let existing = pending.first(where: { $0.digest == digest }) {
        key = existing.key
      } else {
        key = UUID().uuidString
        let revision =
          (request["expected_run_revision"] as? NSNumber)?.uint64Value
          ?? request["expected_run_revision"] as? UInt64
        pending.append(
          PendingOperatorEffect(
            digest: digest, key: key, scope: scope, type: type, revision: revision))
        do {
          try savePending()
        } catch {
          pending.removeAll { $0.digest == digest }
          throw error
        }
      }
      request["idempotency_key"] = key
    }
    let result = try send(request, requestID: requestID)
    if effect {
      let digest = try Self.digest(object, revision: request["expected_run_revision"])
      let resolved = pending.filter { $0.digest == digest }
      pending.removeAll { $0.digest == digest }
      do {
        try savePending()
      } catch {
        pending.append(contentsOf: resolved)
        throw error
      }
      if let runID = object["run_id"] as? String { runRevisions.removeValue(forKey: runID) }
    }
    cacheRevision(result)
    return result
  }

  private func currentRevision(_ runID: String) throws -> UInt64 {
    if let cached = runRevisions[runID] { return cached }
    let snapshot = try dictionary(
      socketRequest(
        ["type": "run_snapshot", "run_id": runID], effect: false))
    guard let run = snapshot["run"] as? [String: Any],
      let revision = (run["revision"] as? NSNumber)?.uint64Value
    else { throw BridgeClientError.invalidResponse }
    runRevisions[runID] = revision
    return revision
  }

  private func cacheRevision(_ value: Any) {
    let outer = value as? [String: Any] ?? [:]
    let run = outer["run"] as? [String: Any] ?? outer
    if let runID = run["id"] as? String,
      let revision = (run["revision"] as? NSNumber)?.uint64Value
    {
      runRevisions[runID] = revision
    }
  }

  private func send(_ request: [String: Any], requestID: String) throws -> Any {
    try Self.requirePrivateSocket(socketPath)
    guard JSONSerialization.isValidJSONObject(request) else {
      throw BridgeClientError.invalidResponse
    }
    let encoded = try JSONSerialization.data(withJSONObject: request, options: [.sortedKeys])
    guard encoded.count < 4 * 1024 * 1024 else {
      throw BridgeClientError.rejected("Operator request exceeds the socket limit")
    }
    let descriptor = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)
    guard descriptor >= 0 else { throw BridgeClientError.unavailable("socket could not open") }
    defer { Darwin.close(descriptor) }
    var timeout = timeval(tv_sec: 35, tv_usec: 0)
    _ = withUnsafePointer(to: &timeout) {
      Darwin.setsockopt(
        descriptor, SOL_SOCKET, SO_RCVTIMEO, $0, socklen_t(MemoryLayout<timeval>.size))
    }
    timeout.tv_sec = 5
    _ = withUnsafePointer(to: &timeout) {
      Darwin.setsockopt(
        descriptor, SOL_SOCKET, SO_SNDTIMEO, $0, socklen_t(MemoryLayout<timeval>.size))
    }
    var address = sockaddr_un()
    address.sun_family = sa_family_t(AF_UNIX)
    let path = Array(socketPath.utf8CString).map { UInt8(bitPattern: $0) }
    guard path.count < MemoryLayout.size(ofValue: address.sun_path) else {
      throw BridgeClientError.unavailable("operator socket path is too long")
    }
    withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path) }
    let connected = withUnsafePointer(to: &address) {
      $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
        Darwin.connect(descriptor, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
      }
    }
    guard connected == 0 else {
      throw BridgeClientError.unavailable("operator socket could not connect")
    }
    let message = encoded + Data([10])
    try message.withUnsafeBytes { bytes in
      guard let base = bytes.baseAddress else { throw BridgeClientError.invalidResponse }
      var offset = 0
      while offset < bytes.count {
        let count = Darwin.write(descriptor, base.advanced(by: offset), bytes.count - offset)
        guard count > 0 else {
          throw BridgeClientError.unavailable("operator request could not be sent")
        }
        offset += count
      }
    }
    var response = Data()
    var chunk = [UInt8](repeating: 0, count: 65_536)
    while response.count <= 8 * 1024 * 1024 && response.last != 10 {
      let count = Darwin.read(descriptor, &chunk, chunk.count)
      guard count > 0 else {
        throw BridgeClientError.unavailable("operator response was unavailable")
      }
      response.append(contentsOf: chunk.prefix(count))
    }
    guard response.count <= 8 * 1024 * 1024, response.last == 10,
      let envelope = try JSONSerialization.jsonObject(with: response) as? [String: Any],
      envelope["request_id"] as? String == requestID,
      (envelope["protocol_version"] as? NSNumber)?.intValue == 2
    else { throw BridgeClientError.invalidResponse }
    if envelope["ok"] as? Bool == true { return envelope["data"] ?? NSNull() }
    throw BridgeClientError.rejected(envelope["error"] as? String ?? "Operator request rejected")
  }

  private static func digest(_ object: [String: Any], revision: Any?) throws -> String {
    var canonical = object
    if let revision { canonical["expected_run_revision"] = revision }
    let data = try JSONSerialization.data(withJSONObject: canonical, options: [.sortedKeys])
    return SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
  }

  private static func scope(_ object: [String: Any]) -> String {
    let type = object["type"] as? String ?? "effect"
    let target =
      ["run_id", "version_id", "environment_id", "project_id", "client_id"]
      .compactMap { object[$0] as? String }.first ?? "global"
    return "\(type):\(target)"
  }

  private func savePending() throws {
    let data = try JSONEncoder().encode(pending)
    let temporary = "\(journalPath).\(UUID().uuidString).tmp"
    let descriptor = Darwin.open(temporary, O_WRONLY | O_CREAT | O_EXCL, 0o600)
    guard descriptor >= 0 else {
      throw BridgeClientError.unavailable("effect journal could not be created")
    }
    defer { Darwin.unlink(temporary) }
    defer { Darwin.close(descriptor) }
    try data.withUnsafeBytes { bytes in
      guard let base = bytes.baseAddress else { return }
      var offset = 0
      while offset < bytes.count {
        let count = Darwin.write(descriptor, base.advanced(by: offset), bytes.count - offset)
        guard count > 0 else {
          throw BridgeClientError.unavailable("effect journal could not be written")
        }
        offset += count
      }
    }
    guard Darwin.fsync(descriptor) == 0, Darwin.rename(temporary, journalPath) == 0 else {
      throw BridgeClientError.unavailable("effect journal could not be saved")
    }
  }

  private static func loadPending(_ path: String) throws -> [PendingOperatorEffect] {
    guard FileManager.default.fileExists(atPath: path) else { return [] }
    try requirePrivateFile(path)
    return try JSONDecoder().decode(
      [PendingOperatorEffect].self, from: Data(contentsOf: URL(fileURLWithPath: path)))
  }

  private static func dictionary(_ value: Any) throws -> [String: Any] {
    guard let dictionary = value as? [String: Any] else { throw BridgeClientError.invalidResponse }
    return dictionary
  }

  private func dictionary(_ value: Any) throws -> [String: Any] { try Self.dictionary(value) }

  private static func requirePrivateFile(_ path: String) throws {
    try requirePrivateDirectory(URL(fileURLWithPath: path).deletingLastPathComponent().path)
    var details = stat()
    guard Darwin.lstat(path, &details) == 0,
      details.st_mode & S_IFMT == S_IFREG,
      details.st_uid == Darwin.geteuid(),
      details.st_mode & 0o077 == 0
    else { throw BridgeClientError.unavailable("operator file is not private") }
  }

  private static func requirePrivateSocket(_ path: String) throws {
    try requirePrivateDirectory(URL(fileURLWithPath: path).deletingLastPathComponent().path)
    var details = stat()
    guard Darwin.lstat(path, &details) == 0,
      details.st_mode & S_IFMT == S_IFSOCK,
      details.st_uid == Darwin.geteuid(),
      details.st_mode & 0o077 == 0
    else { throw BridgeClientError.unavailable("operator socket is not private") }
  }

  private static func loadCredential(_ path: String) throws -> String {
    try requirePrivateFile(path)
    let credential = try String(contentsOfFile: path, encoding: .utf8)
    guard credential.count == 68, credential.hasPrefix("hop_") else {
      throw BridgeClientError.unavailable("operator credential is invalid")
    }
    return credential
  }

  private static func requirePrivateDirectory(_ path: String) throws {
    var details = stat()
    guard Darwin.lstat(path, &details) == 0,
      details.st_mode & S_IFMT == S_IFDIR,
      details.st_uid == Darwin.geteuid(),
      details.st_mode & 0o077 == 0
    else { throw BridgeClientError.unavailable("operator directory is not private") }
  }
}
