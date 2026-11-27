import Darwin
import Foundation
import XCTest

@testable import HermeticOperatorKit

private final class LostReplySocketFixture: @unchecked Sendable {
  let root: String
  let socketPath: String
  let credentialFile: String
  let journalPath: String
  private let listener: Int32
  private let lock = NSLock()
  private var captured: [[String: Any]] = []
  private var serverError: String?

  init() throws {
    root = "/private/tmp/hermetic-client-\(UUID().uuidString.prefix(10))"
    socketPath = root + "/operator.sock"
    credentialFile = root + "/operator.credential"
    journalPath = root + "/appkit-effect-journal.json"
    try FileManager.default.createDirectory(
      atPath: root, withIntermediateDirectories: false,
      attributes: [.posixPermissions: 0o700])
    try Data(("hop_" + String(repeating: "a", count: 64)).utf8)
      .write(to: URL(fileURLWithPath: credentialFile))
    try FileManager.default.setAttributes(
      [.posixPermissions: 0o600], ofItemAtPath: credentialFile)
    listener = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)
    guard listener >= 0 else { throw Self.socketError() }
    var address = sockaddr_un()
    address.sun_family = sa_family_t(AF_UNIX)
    let path = Array(socketPath.utf8CString).map { UInt8(bitPattern: $0) }
    guard path.count < MemoryLayout.size(ofValue: address.sun_path) else {
      throw Self.socketError()
    }
    withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path) }
    let bound = withUnsafePointer(to: &address) {
      $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
        Darwin.bind(listener, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
      }
    }
    guard bound == 0, Darwin.chmod(socketPath, 0o600) == 0,
      Darwin.listen(listener, 2) == 0
    else { throw Self.socketError() }
  }

  func serveTwoRequests(done: XCTestExpectation) {
    DispatchQueue.global(qos: .userInitiated).async {
      defer { done.fulfill() }
      for index in 0..<2 {
        let client = Darwin.accept(self.listener, nil, nil)
        guard client >= 0 else {
          self.record(error: "accept failed")
          return
        }
        defer { Darwin.close(client) }
        guard let request = self.readRequest(client) else {
          self.record(error: "request was invalid")
          return
        }
        self.record(request: request)
        if index == 0 { continue }  // The first effect acts, but its reply is lost.
        let reply: [String: Any] = [
          "protocol_version": 2, "request_id": request["request_id"] ?? "",
          "ok": true, "data": ["accepted": true],
        ]
        guard let encoded = try? JSONSerialization.data(withJSONObject: reply),
          self.writeAll(encoded + Data([10]), to: client)
        else {
          self.record(error: "reply could not be sent")
          return
        }
      }
    }
  }

  var requests: [[String: Any]] {
    lock.lock()
    defer { lock.unlock() }
    return captured
  }

  var failure: String? {
    lock.lock()
    defer { lock.unlock() }
    return serverError
  }

  func close() {
    Darwin.close(listener)
    try? FileManager.default.removeItem(atPath: root)
  }

  private func record(request: [String: Any]) {
    lock.lock()
    captured.append(request)
    lock.unlock()
  }

  private func record(error: String) {
    lock.lock()
    serverError = error
    lock.unlock()
  }

  private func readRequest(_ client: Int32) -> [String: Any]? {
    var data = Data()
    var byte: UInt8 = 0
    while data.count < 65_536 {
      guard Darwin.read(client, &byte, 1) == 1 else { return nil }
      if byte == 10 { return try? JSONSerialization.jsonObject(with: data) as? [String: Any] }
      data.append(byte)
    }
    return nil
  }

  private func writeAll(_ data: Data, to client: Int32) -> Bool {
    data.withUnsafeBytes { bytes in
      guard let base = bytes.baseAddress else { return false }
      var sent = 0
      while sent < bytes.count {
        let count = Darwin.write(client, base.advanced(by: sent), bytes.count - sent)
        guard count > 0 else { return false }
        sent += count
      }
      return true
    }
  }

  private static func socketError() -> NSError {
    NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
  }
}

final class SharedBridgeClientTests: XCTestCase {
  func testLostReplyKeepsEffectKeyAcrossClientRestart() async throws {
    let fixture = try LostReplySocketFixture()
    defer { fixture.close() }
    let served = expectation(description: "two socket attempts")
    fixture.serveTwoRequests(done: served)
    let command: [String: Any] = [
      "type": "mark_reviewed", "version_id": "version-1", "operator_id": "test-operator",
    ]
    let first = SharedBridgeClient()
    try first.attach(socketPath: fixture.socketPath, credentialFile: fixture.credentialFile)
    let lostReply = expectation(description: "first reply lost")
    first.request(command) { result in
      if case .success = result { XCTFail("lost reply must remain uncertain") }
      lostReply.fulfill()
    }
    await fulfillment(of: [lostReply], timeout: 5)
    let journal = try String(contentsOfFile: fixture.journalPath, encoding: .utf8)
    XCTAssertTrue(journal.contains("mark_reviewed"))
    XCTAssertFalse(journal.contains("hop_"))

    let restarted = SharedBridgeClient()
    try restarted.attach(socketPath: fixture.socketPath, credentialFile: fixture.credentialFile)
    XCTAssertTrue(restarted.pendingEffectSummary().contains("mark_reviewed"))
    let changed = expectation(description: "changed effect rejected locally")
    var different = command
    different["operator_id"] = "different-operator"
    restarted.request(different) { result in
      if case .success = result { XCTFail("changed effect must not get a new key") }
      changed.fulfill()
    }
    await fulfillment(of: [changed], timeout: 5)

    let replay = expectation(description: "same effect retried")
    restarted.request(command) { result in
      if case .failure(let error) = result { XCTFail(error.localizedDescription) }
      replay.fulfill()
    }
    await fulfillment(of: [replay, served], timeout: 5)
    XCTAssertNil(fixture.failure)
    XCTAssertEqual(fixture.requests.count, 2)
    XCTAssertEqual(
      fixture.requests[0]["idempotency_key"] as? String,
      fixture.requests[1]["idempotency_key"] as? String)
    XCTAssertNotEqual(
      fixture.requests[0]["request_id"] as? String,
      fixture.requests[1]["request_id"] as? String)
    XCTAssertEqual(try String(contentsOfFile: fixture.journalPath, encoding: .utf8), "[]")
  }
}
