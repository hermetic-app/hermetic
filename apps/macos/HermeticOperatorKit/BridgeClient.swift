import Foundation

public enum BridgeClientError: Error, CustomStringConvertible, LocalizedError {
  case unavailable(String)
  case invalidResponse
  case rejected(String)

  public var description: String {
    switch self {
    case .unavailable(let message): "Operator service unavailable: \(message)"
    case .invalidResponse: "Operator service returned an invalid response"
    case .rejected(let message): message
    }
  }

  public var errorDescription: String? { description }
}

public final class BridgeClient: @unchecked Sendable {
  public typealias Completion = @MainActor (Result<Any, Error>) -> Void

  private let process = Process()
  private let input = Pipe()
  private let output = Pipe()
  private let writeLock = NSLock()
  private let responseLock = NSLock()
  private var responseBuffer = Data()
  private var completions: [String: Completion] = [:]
  public var onTermination: (@MainActor (String) -> Void)?

  public init() {}

  public func start(
    executable: String,
    database: String,
    captureRoot: String,
    mcpSocket: String,
    credentialRoot: String,
    fakeSecrets: Bool
  ) throws {
    process.executableURL = URL(fileURLWithPath: executable)
    process.arguments =
      [
        database, captureRoot, "--mcp-socket", mcpSocket, "--credential-root", credentialRoot,
      ] + (fakeSecrets ? ["--fake-secrets"] : [])
    process.standardInput = input
    process.standardOutput = output
    process.standardError = FileHandle.standardError
    process.terminationHandler = { [weak self] process in
      Task { @MainActor in
        self?.onTermination?("Operator service exited with status \(process.terminationStatus)")
      }
    }
    output.fileHandleForReading.readabilityHandler = { [weak self] handle in
      self?.receive(handle.availableData)
    }
    try process.run()
  }

  public func request(_ object: [String: Any], completion: @escaping Completion) {
    var request = object
    let requestID = UUID().uuidString
    request["request_id"] = requestID
    guard let data = try? JSONSerialization.data(withJSONObject: request) else {
      Task { @MainActor in completion(.failure(BridgeClientError.invalidResponse)) }
      return
    }
    responseLock.lock()
    completions[requestID] = completion
    responseLock.unlock()
    writeLock.lock()
    defer { writeLock.unlock() }
    do {
      try input.fileHandleForWriting.write(contentsOf: data + Data([10]))
    } catch {
      responseLock.lock()
      completions.removeValue(forKey: requestID)
      responseLock.unlock()
      Task { @MainActor in
        completion(.failure(BridgeClientError.unavailable(error.localizedDescription)))
      }
    }
  }

  public func stop() {
    output.fileHandleForReading.readabilityHandler = nil
    try? input.fileHandleForWriting.close()
    if process.isRunning { process.terminate() }
  }

  private func receive(_ data: Data) {
    guard !data.isEmpty else { return }
    responseLock.lock()
    responseBuffer.append(data)
    var lines: [Data] = []
    while let newline = responseBuffer.firstIndex(of: 10) {
      lines.append(responseBuffer.prefix(upTo: newline))
      responseBuffer.removeSubrange(...newline)
    }
    responseLock.unlock()
    for line in lines { deliver(line) }
  }

  private func deliver(_ line: Data) {
    guard
      let response = try? JSONSerialization.jsonObject(with: line) as? [String: Any],
      let requestID = response["request_id"] as? String
    else { return }
    responseLock.lock()
    let completion = completions.removeValue(forKey: requestID)
    responseLock.unlock()
    guard let completion else { return }
    Task { @MainActor in
      if response["ok"] as? Bool == true {
        completion(.success(response["data"] ?? NSNull()))
      } else {
        completion(.failure(BridgeClientError.rejected(response["error"] as? String ?? "Rejected")))
      }
    }
  }
}
