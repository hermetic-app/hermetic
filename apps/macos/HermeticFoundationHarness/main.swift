import CHermetic
import Foundation

private struct EventEnvelope: Decodable, Equatable {
  let protocolVersion: UInt32
  let requestID: String
  let event: Event

  enum CodingKeys: String, CodingKey {
    case protocolVersion = "protocol_version"
    case requestID = "request_id"
    case event
  }
}

private struct Event: Decodable, Equatable {
  let type: String
  let nonce: String
  let engineVersion: String

  enum CodingKeys: String, CodingKey {
    case type
    case nonce
    case engineVersion = "engine_version"
  }
}

private enum HarnessError: Error, CustomStringConvertible {
  case usage
  case protocolMismatch(UInt32)
  case commandFailed(HermeticStatus)
  case missingResponse
  case missingResponseBytes
  case unexpectedEvent(EventEnvelope, EventEnvelope)

  var description: String {
    switch self {
    case .usage:
      return "usage: hermetic-foundation-harness <command-fixture> <event-fixture>"
    case .protocolMismatch(let version):
      return "unexpected native protocol version: \(version)"
    case .commandFailed(let status):
      return "native command failed with status \(status)"
    case .missingResponse:
      return "native command succeeded without a response"
    case .missingResponseBytes:
      return "native response did not expose bytes"
    case .unexpectedEvent(let actual, let expected):
      return "unexpected event: \(actual); expected \(expected)"
    }
  }
}

private func run() throws {
  let arguments = CommandLine.arguments
  guard arguments.count == 3 else {
    throw HarnessError.usage
  }

  let nativeVersion = hermetic_protocol_version()
  guard nativeVersion == 1 else {
    throw HarnessError.protocolMismatch(nativeVersion)
  }

  let command = try Data(contentsOf: URL(fileURLWithPath: arguments[1]))
  let expectedData = try Data(contentsOf: URL(fileURLWithPath: arguments[2]))
  let expected = try JSONDecoder().decode(EventEnvelope.self, from: expectedData)

  var response: OpaquePointer?
  let status = command.withUnsafeBytes { bytes in
    hermetic_handle_command(
      bytes.bindMemory(to: UInt8.self).baseAddress,
      bytes.count,
      &response
    )
  }

  guard status == HERMETIC_STATUS_OK else {
    throw HarnessError.commandFailed(status)
  }
  guard let response else {
    throw HarnessError.missingResponse
  }
  defer { hermetic_response_free(response) }

  let responseLength = hermetic_response_len(response)
  guard let responseBytes = hermetic_response_bytes(response) else {
    throw HarnessError.missingResponseBytes
  }

  let responseData = Data(bytes: responseBytes, count: responseLength)
  let actual = try JSONDecoder().decode(EventEnvelope.self, from: responseData)
  guard actual == expected else {
    throw HarnessError.unexpectedEvent(actual, expected)
  }

  print(
    "foundation smoke passed: protocol=\(actual.protocolVersion) request=\(actual.requestID)"
  )
}

do {
  try run()
} catch {
  FileHandle.standardError.write(Data("hermetic harness: \(error)\n".utf8))
  exit(EXIT_FAILURE)
}
