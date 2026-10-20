import AppKit
import Foundation
import SwiftTerm

@MainActor
final class PrototypeApp: NSObject, NSApplicationDelegate, TerminalViewDelegate {
  private let bridge = BridgeTransport()
  private let terminal = TerminalView(frame: .zero)
  private let status = NSTextField(labelWithString: "Starting controller…")
  private var manualEnabled = false
  private var appClipboard: Data?

  func applicationDidFinishLaunching(_ notification: Notification) {
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 900, height: 620),
      styleMask: [.titled, .closable, .resizable, .miniaturizable],
      backing: .buffered,
      defer: false
    )
    window.title = "Hermetic Stage 01 terminal prototype"
    let stack = NSStackView()
    stack.orientation = .vertical
    stack.translatesAutoresizingMaskIntoConstraints = false
    stack.spacing = 8
    terminal.terminalDelegate = self
    terminal.inputSender.replaceDelivery { [weak self] bytes in
      self?.bridge.send(type: "human_input", bytes: bytes)
    }
    let controls = NSStackView(views: [
      button("Demo", #selector(runDemo)), button("Restore", #selector(restoreScreen)),
      button("Pager", #selector(runPager)), button("Manual input", #selector(toggleManual)),
      button("Resume", #selector(resume)), button("Interrupt", #selector(interrupt)), status,
    ])
    controls.spacing = 8
    stack.addArrangedSubview(controls)
    stack.addArrangedSubview(terminal)
    window.contentView = NSView()
    window.contentView?.addSubview(stack)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: window.contentView!.leadingAnchor, constant: 10),
      stack.trailingAnchor.constraint(equalTo: window.contentView!.trailingAnchor, constant: -10),
      stack.topAnchor.constraint(equalTo: window.contentView!.topAnchor, constant: 10),
      stack.bottomAnchor.constraint(equalTo: window.contentView!.bottomAnchor, constant: -10),
      terminal.heightAnchor.constraint(greaterThanOrEqualToConstant: 500),
    ])
    bridge.onEvent = { [weak self] event in self?.receive(event) }
    do {
      try bridge.start()
      window.center()
      window.makeKeyAndOrderFront(nil)
    } catch { status.stringValue = "Bridge failed: \(error)" }
    NSApp.activate(ignoringOtherApps: true)
  }

  private func button(_ title: String, _ action: Selector) -> NSButton {
    let button = NSButton(title: title, target: self, action: action)
    button.bezelStyle = .rounded
    return button
  }

  private func receive(_ event: [String: Any]) {
    switch event["type"] as? String {
    case "pty_output":
      if let encoded = event["bytes_base64"] as? String, let data = Data(base64Encoded: encoded) {
        terminal.feed(byteArray: Array(data)[...])
      }
    case "ready": status.stringValue = "Ready — human input disabled"
    case "attempt_completed": status.stringValue = "Completed: status \(event["status"] ?? "?")"
    case "attempt_unknown": status.stringValue = "Outcome unknown; no automatic retry"
    case "human_input_rejected": status.stringValue = "Human input blocked at controller"
    case "command_rejected", "bridge_error":
      status.stringValue = event["message"] as? String ?? "Rejected"
    default: break
    }
  }

  @objc private func runDemo() {
    let script = """
      printf '\\033[?1049h\\033[2Jalternate screen — Καλημέρα 世界 🚀\\n'
      printf '\\033[6n'
      IFS= read -r -d R hermetic_dsr
      printf 'device reply received (%s bytes); select and copy this text\\n' "${#hermetic_dsr}"
      """
    bridge.dispatch(script)
  }

  @objc private func restoreScreen() {
    bridge.dispatch("printf '\\033[?1049lprimary screen restored — Καλημέρα 世界 🚀\\n'\n")
  }

  @objc private func runPager() {
    bridge.dispatch(
      "i=1; while [ $i -le 80 ]; do printf 'pager line %03d\\n' \"$i\"; i=$((i+1)); done | /usr/bin/less\n"
    )
  }

  @objc private func toggleManual() {
    manualEnabled.toggle()
    bridge.send(["type": "manual_input", "enabled": manualEnabled])
    status.stringValue =
      manualEnabled
      ? "Manual input enabled; automation paused" : "Manual input closed; Resume required"
  }

  @objc private func resume() { bridge.send(["type": "resume"]) }
  @objc private func interrupt() { bridge.send(["type": "interrupt"]) }

  func send(source: TerminalView, data: ArraySlice<UInt8>) {
    bridge.send(type: "protocol_reply", bytes: Array(data))
  }

  func sizeChanged(source: TerminalView, newCols: Int, newRows: Int) {
    guard newCols > 0, newRows > 0 else { return }
    bridge.send(["type": "resize", "rows": newRows, "columns": newCols])
  }

  func clipboardCopy(source: TerminalView, content: Data) {
    appClipboard = content
    status.stringValue = "Copied \(content.count) bytes to app-local clipboard"
  }

  func clipboardRead(source: TerminalView) -> Data? { appClipboard }
  func setTerminalTitle(source: TerminalView, title: String) { source.window?.title = title }
  func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}
  func scrolled(source: TerminalView, position: Double) {}
  func rangeChanged(source: TerminalView, startY: Int, endY: Int) {}
}

final class BridgeTransport: @unchecked Sendable {
  var onEvent: (@MainActor ([String: Any]) -> Void)?
  private let process = Process()
  private let input = Pipe()
  private let output = Pipe()
  private let lock = NSLock()
  private let outputLock = NSLock()
  private var outputBuffer = Data()

  func start() throws {
    let bridgePath =
      ProcessInfo.processInfo.environment["HERMETIC_SHELL_BRIDGE"]
      ?? "../../../target/debug/shell-bridge"
    process.executableURL = URL(fileURLWithPath: bridgePath)
    process.standardInput = input
    process.standardOutput = output
    process.standardError = FileHandle.standardError
    output.fileHandleForReading.readabilityHandler = { [weak self] handle in
      let data = handle.availableData
      guard let self, !data.isEmpty else { return }
      outputLock.lock()
      outputBuffer.append(data)
      var lines: [Data] = []
      while let newline = outputBuffer.firstIndex(of: 10) {
        lines.append(outputBuffer.prefix(upTo: newline))
        outputBuffer.removeSubrange(...newline)
      }
      outputLock.unlock()
      for line in lines {
        Task { @MainActor [weak self] in
          guard let object = try? JSONSerialization.jsonObject(with: line) as? [String: Any] else {
            return
          }
          self?.onEvent?(object)
        }
      }
    }
    try process.run()
  }

  func dispatch(_ source: String) {
    send(["type": "dispatch", "source_base64": Data(source.utf8).base64EncodedString()])
  }

  func send(type: String, bytes: [UInt8]) {
    send(["type": type, "bytes_base64": Data(bytes).base64EncodedString()])
  }

  func send(_ object: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: object) else { return }
    lock.lock()
    defer { lock.unlock() }
    try? input.fileHandleForWriting.write(contentsOf: data + Data([10]))
  }
}

let app = NSApplication.shared
let delegate = PrototypeApp()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
