import AppKit
import Foundation
import HermeticOperatorKit
import SwiftTerm
import UniformTypeIdentifiers

private func dictionary(_ value: Any) -> [String: Any] { value as? [String: Any] ?? [:] }
private func dictionaries(_ value: Any) -> [[String: Any]] { value as? [[String: Any]] ?? [] }
private func string(_ object: [String: Any], _ key: String) -> String {
  object[key] as? String ?? ""
}

private struct EnvironmentVariableDraft {
  var name: String
  var value: String
  var valuePlaceholder: String
  var preserveExisting: Bool
  var secret: Bool
}

private final class CompactSelectionRowView: NSTableRowView {
  override func drawSelection(in dirtyRect: NSRect) {
    guard selectionHighlightStyle != .none else { return }
    let color: NSColor =
      isEmphasized ? .selectedContentBackgroundColor : .unemphasizedSelectedContentBackgroundColor
    color.setFill()
    NSBezierPath(
      roundedRect: bounds.insetBy(dx: 2, dy: 1), xRadius: 3, yRadius: 3
    ).fill()
  }
}

@MainActor
private final class EnvironmentVariablesEditor: NSObject, NSTableViewDataSource,
  NSTableViewDelegate, NSTextFieldDelegate
{
  let view = NSView(frame: NSRect(x: 0, y: 0, width: 620, height: 280))
  let environmentName: NSTextField
  private let table = NSTableView()
  private var entries: [EnvironmentVariableDraft]

  init(name: String, descriptors: [[String: Any]], nameEditable: Bool) {
    environmentName = NSTextField(string: name)
    environmentName.placeholderString = "Environment name, for example development"
    environmentName.isEditable = nameEditable
    environmentName.isSelectable = true
    entries = descriptors.map {
      EnvironmentVariableDraft(
        name: string($0, "name"), value: "", valuePlaceholder: string($0, "value_placeholder"),
        preserveExisting: true, secret: $0["secret_backed"] as? Bool == true)
    }
    if entries.isEmpty {
      entries = [
        EnvironmentVariableDraft(
          name: "", value: "", valuePlaceholder: "", preserveExisting: false, secret: false)
      ]
    }
    super.init()
    buildView(nameEditable: nameEditable)
  }

  var payload: [[String: Any]] {
    entries.map {
      [
        "name": $0.name.trimmingCharacters(in: .whitespacesAndNewlines), "value": $0.value,
        "preserve_existing": $0.preserveExisting, "secret": $0.secret,
      ]
    }
  }

  var validationMessage: String? {
    let environment = environmentName.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
    if environment.isEmpty { return "Environment name must not be empty." }
    var names = Set<String>()
    let reserved = Set([
      "BASH_ENV", "BASHOPTS", "CDPATH", "ENV", "FPATH", "GLOBIGNORE", "HOME", "IFS", "LANG",
      "LC_ALL", "LOGNAME", "PATH", "PROMPT_COMMAND", "SHELLOPTS", "TERM", "TMPDIR", "USER",
    ])
    for entry in entries {
      let name = entry.name.trimmingCharacters(in: .whitespacesAndNewlines)
      guard let first = name.utf8.first,
        first == 95 || (65...90).contains(first) || (97...122).contains(first),
        name.utf8.allSatisfy({
          $0 == 95 || (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0)
        })
      else { return "“\(entry.name)” is not a valid shell environment-variable name." }
      if reserved.contains(name) { return "“\(name)” is reserved by Hermetic's shell baseline." }
      if !names.insert(name).inserted {
        return "Environment variable “\(name)” appears more than once."
      }
    }
    return nil
  }

  private func buildView(nameEditable: Bool) {
    let nameLabel = NSTextField(
      labelWithString: nameEditable ? "Environment name" : "Environment name (unchanged)")
    let nameStack = NSStackView(views: [nameLabel, environmentName])
    nameStack.orientation = .vertical
    nameStack.alignment = .leading
    nameStack.spacing = 4
    environmentName.widthAnchor.constraint(equalToConstant: 590).isActive = true

    let nameColumn = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("name"))
    nameColumn.title = "Variable"
    nameColumn.width = 220
    let valueColumn = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("value"))
    valueColumn.title = "Replacement value"
    valueColumn.width = 260
    let secretColumn = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("secret"))
    secretColumn.title = "Keychain"
    secretColumn.width = 85
    table.addTableColumn(nameColumn)
    table.addTableColumn(valueColumn)
    table.addTableColumn(secretColumn)
    table.delegate = self
    table.dataSource = self
    table.usesAlternatingRowBackgroundColors = true
    table.allowsEmptySelection = true
    table.setAccessibilityLabel("Environment variable collection")
    let scroll = NSScrollView()
    scroll.hasVerticalScroller = true
    scroll.documentView = table
    scroll.heightAnchor.constraint(equalToConstant: 150).isActive = true

    let add = NSButton(title: "Add Variable", target: self, action: #selector(addVariable))
    let remove = NSButton(
      title: "Remove Selected", target: self, action: #selector(removeSelectedVariable))
    let actions = NSStackView(views: [add, remove])
    actions.spacing = 8
    let note = NSTextField(
      wrappingLabelWithString:
        "Each variable is included when Hermetic constructs the selected environment's shell. On save, Keychain-backed values are stored securely and are never shown again."
    )
    note.textColor = .secondaryLabelColor
    let stack = NSStackView(views: [nameStack, scroll, actions, note])
    stack.orientation = .vertical
    stack.alignment = .leading
    stack.spacing = 8
    stack.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(stack)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      stack.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      stack.topAnchor.constraint(equalTo: view.topAnchor),
      stack.bottomAnchor.constraint(lessThanOrEqualTo: view.bottomAnchor),
      scroll.widthAnchor.constraint(equalTo: stack.widthAnchor),
      note.widthAnchor.constraint(equalTo: stack.widthAnchor),
    ])
  }

  func numberOfRows(in tableView: NSTableView) -> Int { entries.count }

  func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView?
  {
    guard let identifier = tableColumn?.identifier else { return nil }
    if identifier.rawValue == "secret" {
      let checkbox = NSButton(
        checkboxWithTitle: "", target: self, action: #selector(secretChanged(_:)))
      checkbox.tag = row
      checkbox.state = entries[row].secret ? .on : .off
      checkbox.setAccessibilityLabel("Store \(entries[row].name) in Keychain")
      return checkbox
    }
    let field: NSTextField =
      identifier.rawValue == "value" && entries[row].secret
      ? NSSecureTextField(string: entries[row].value) : NSTextField(string: "")
    field.stringValue = identifier.rawValue == "name" ? entries[row].name : entries[row].value
    field.placeholderString =
      identifier.rawValue == "name"
      ? "VARIABLE_NAME"
      : (entries[row].valuePlaceholder.isEmpty ? "Value" : entries[row].valuePlaceholder)
    field.identifier = identifier
    field.tag = row
    field.delegate = self
    return field
  }

  func controlTextDidChange(_ notification: Notification) {
    guard let field = notification.object as? NSTextField, field.tag < entries.count else { return }
    if field.identifier?.rawValue == "name" {
      entries[field.tag].name = field.stringValue
    } else {
      entries[field.tag].value = field.stringValue
      entries[field.tag].preserveExisting = false
    }
  }

  @objc private func addVariable() {
    entries.append(
      EnvironmentVariableDraft(
        name: "", value: "", valuePlaceholder: "", preserveExisting: false, secret: false))
    table.reloadData()
    table.selectRowIndexes([entries.count - 1], byExtendingSelection: false)
    table.scrollRowToVisible(entries.count - 1)
  }

  @objc private func removeSelectedVariable() {
    guard table.selectedRow >= 0, table.selectedRow < entries.count else { return }
    entries.remove(at: table.selectedRow)
    table.reloadData()
  }

  @objc private func secretChanged(_ sender: NSButton) {
    guard sender.tag < entries.count else { return }
    entries[sender.tag].secret = sender.state == .on
    entries[sender.tag].preserveExisting = false
    entries[sender.tag].valuePlaceholder = sender.state == .on ? "********" : "Value"
    table.reloadData(forRowIndexes: [sender.tag], columnIndexes: [1, 2])
  }
}

@MainActor
final class OperatorApp: NSObject, NSApplicationDelegate {
  private var controller: OperatorController?

  func applicationDidFinishLaunching(_ notification: Notification) {
    buildMainMenu()
    let controller = OperatorController()
    self.controller = controller
    controller.start()
    NSApp.activate(ignoringOtherApps: true)
  }

  func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

  private func buildMainMenu() {
    let main = NSMenu()
    let applicationMenu = NSMenu()
    let applicationItem = main.addItem(
      withTitle: "Hermetic Operator", action: nil, keyEquivalent: "")
    main.setSubmenu(applicationMenu, for: applicationItem)
    applicationMenu.addItem(
      withTitle: "About Hermetic Operator",
      action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)),
      keyEquivalent: "")
    applicationMenu.addItem(.separator())
    applicationMenu.addItem(
      withTitle: "Settings…", action: #selector(showSettings), keyEquivalent: ",")
    applicationMenu.addItem(.separator())
    let services = NSMenu()
    let servicesItem = applicationMenu.addItem(
      withTitle: "Services", action: nil, keyEquivalent: "")
    applicationMenu.setSubmenu(services, for: servicesItem)
    NSApp.servicesMenu = services
    applicationMenu.addItem(.separator())
    applicationMenu.addItem(
      withTitle: "Hide Hermetic Operator", action: #selector(NSApplication.hide(_:)),
      keyEquivalent: "h")
    let hideOthers = applicationMenu.addItem(
      withTitle: "Hide Others", action: #selector(NSApplication.hideOtherApplications(_:)),
      keyEquivalent: "h")
    hideOthers.keyEquivalentModifierMask = [.command, .option]
    applicationMenu.addItem(
      withTitle: "Show All", action: #selector(NSApplication.unhideAllApplications(_:)),
      keyEquivalent: "")
    applicationMenu.addItem(.separator())
    applicationMenu.addItem(
      withTitle: "Quit Hermetic Operator", action: #selector(NSApplication.terminate(_:)),
      keyEquivalent: "q")

    let fileMenu = NSMenu(title: "File")
    let fileItem = main.addItem(withTitle: "File", action: nil, keyEquivalent: "")
    main.setSubmenu(fileMenu, for: fileItem)
    fileMenu.addItem(withTitle: "New Project…", action: #selector(newProject), keyEquivalent: "n")
    fileMenu.addItem(
      withTitle: "Import Runbook…", action: #selector(importRunbook), keyEquivalent: "i")
    fileMenu.addItem(.separator())
    let export = fileMenu.addItem(
      withTitle: "Export Run…", action: #selector(exportRun), keyEquivalent: "e")
    export.keyEquivalentModifierMask = [.command, .shift]
    fileMenu.addItem(
      withTitle: "Export Runbook…", action: #selector(exportRunbook), keyEquivalent: "")
    fileMenu.addItem(.separator())
    fileMenu.addItem(
      withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")

    let editMenu = NSMenu(title: "Edit")
    let editItem = main.addItem(withTitle: "Edit", action: nil, keyEquivalent: "")
    main.setSubmenu(editMenu, for: editItem)
    editMenu.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
    let redo = editMenu.addItem(withTitle: "Redo", action: Selector(("redo:")), keyEquivalent: "Z")
    redo.keyEquivalentModifierMask = [.command, .shift]
    editMenu.addItem(.separator())
    editMenu.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
    editMenu.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
    editMenu.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
    editMenu.addItem(
      withTitle: "Paste and Match Style", action: #selector(NSTextView.pasteAsPlainText(_:)),
      keyEquivalent: "V")
    editMenu.items.last?.keyEquivalentModifierMask = [.command, .option, .shift]
    editMenu.addItem(withTitle: "Delete", action: #selector(NSText.delete(_:)), keyEquivalent: "")
    editMenu.addItem(
      withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")

    let viewMenu = NSMenu(title: "View")
    let viewItem = main.addItem(withTitle: "View", action: nil, keyEquivalent: "")
    main.setSubmenu(viewMenu, for: viewItem)
    viewMenu.addItem(withTitle: "Refresh", action: #selector(refreshCatalog), keyEquivalent: "r")
    viewMenu.addItem(.separator())
    let fullScreen = viewMenu.addItem(
      withTitle: "Enter Full Screen", action: #selector(NSWindow.toggleFullScreen(_:)),
      keyEquivalent: "f")
    fullScreen.keyEquivalentModifierMask = [.command, .control]

    let windowMenu = NSMenu(title: "Window")
    let windowItem = main.addItem(withTitle: "Window", action: nil, keyEquivalent: "")
    main.setSubmenu(windowMenu, for: windowItem)
    windowMenu.addItem(
      withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
    windowMenu.addItem(
      withTitle: "Zoom", action: #selector(NSWindow.performZoom(_:)), keyEquivalent: "")
    windowMenu.addItem(.separator())
    windowMenu.addItem(
      withTitle: "Bring All to Front", action: #selector(NSApplication.arrangeInFront(_:)),
      keyEquivalent: "")
    NSApp.windowsMenu = windowMenu

    let helpMenu = NSMenu(title: "Help")
    let helpItem = main.addItem(withTitle: "Help", action: nil, keyEquivalent: "")
    main.setSubmenu(helpMenu, for: helpItem)
    helpMenu.addItem(
      withTitle: "Hermetic Operator Help", action: #selector(showHelp), keyEquivalent: "?")
    NSApp.helpMenu = helpMenu
    NSApp.mainMenu = main
  }

  @objc private func newProject() { controller?.createNewProject(nil) }
  @objc private func importRunbook() { controller?.importRunbook() }
  @objc private func exportRun() { controller?.exportResults() }
  @objc private func exportRunbook() { controller?.exportRunbook() }
  @objc private func refreshCatalog() { controller?.refreshCatalogNow() }
  @objc private func showSettings() { controller?.showSettings() }
  @objc private func showHelp() {
    let alert = NSAlert()
    alert.messageText = "Hermetic Operator Help"
    alert.informativeText =
      "Create a project with File › New Project, then use a paired MCP client to create sessions and submit runbooks. Review and approve immutable versions here before execution."
    alert.runModal()
  }
}

@MainActor
final class OperatorController: NSObject, NSWindowDelegate, NSTableViewDataSource,
  NSTableViewDelegate, NSTextFieldDelegate, TerminalViewDelegate
{
  private let bridge = BridgeClient()
  private let window = NSWindow(
    contentRect: NSRect(x: 0, y: 0, width: 1_280, height: 850),
    styleMask: [.titled, .closable, .miniaturizable, .resizable],
    backing: .buffered,
    defer: false)
  private let projectPopup = NSPopUpButton()
  private let sessionPopup = NSPopUpButton()
  private let runbookPopup = NSPopUpButton()
  private let environmentPopup = NSPopUpButton()
  private let runHistoryPopup = NSPopUpButton()
  private let versionsTable = NSTableView()
  private let stepsTable = NSTableView()
  private let reader = NSTextView()
  private let mode = NSSegmentedControl(
    labels: ["Source", "Full diff", "Command diff", "History"], trackingMode: .selectOne,
    target: nil, action: nil)
  private let settings = NSTextField(wrappingLabelWithString: "No execution settings prepared")
  private let findings = NSTextField(wrappingLabelWithString: "No version selected")
  private let status = NSTextField(wrappingLabelWithString: "Starting local operator service…")
  private let terminal = TerminalView(frame: .zero)
  private let manual = NSButton(
    checkboxWithTitle: "Allow manual terminal input — off script", target: nil, action: nil)
  private let resume = NSButton(title: "Resume automation", target: nil, action: nil)
  private let cwdField = NSTextField(string: FileManager.default.currentDirectoryPath)
  private let cwdSourceLabel = NSTextField(labelWithString: "Operator value")
  private let annotationField = NSTextField(string: "")
  private let historyLabel = NSTextField(wrappingLabelWithString: "No run selected")
  private let settingsProjectLabel = NSTextField(wrappingLabelWithString: "No project selected")
  private var settingsWindow: NSWindow?
  private var state = OperatorViewState()
  private var projects: [[String: Any]] = []
  private var sessions: [[String: Any]] = []
  private var runbooks: [[String: Any]] = []
  private var versions: [[String: Any]] = []
  private var environments: [[String: Any]] = []
  private var runs: [[String: Any]] = []
  private var steps: [[String: Any]] = []
  private var selectedVersion: [String: Any] = [:]
  private var comparison: [String: Any] = [:]
  private var activeRunID: String?
  private var selectedHistoryRunID: String?
  private var activeRunIsLive = false
  private var currentCWD = "unknown"
  private var shellVersion = "detect at prepare"
  private var clientSuggestedCWD: String?
  private var timer: Timer?
  private var appClipboard: Data?
  private var closingAfterEndingRuns = false
  private var mcpSocketPath = ""
  private var mcpExecutablePath = ""
  private var lastCatalogRefresh = Date.distantPast

  func start() {
    buildWindow()
    let manager = FileManager.default
    let support =
      (try? manager.url(
        for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
      )) ?? URL(fileURLWithPath: NSTemporaryDirectory())
    let root = support.appendingPathComponent("Hermetic", isDirectory: true)
    try? manager.createDirectory(at: root, withIntermediateDirectories: true)
    let environment = ProcessInfo.processInfo.environment
    let bundledHelpers = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers")
    let bundledBridge = bundledHelpers.appendingPathComponent("operator-bridge").path
    let developmentBridge = URL(fileURLWithPath: manager.currentDirectoryPath)
      .appendingPathComponent("target/debug/operator-bridge").path
    let executable =
      environment["HERMETIC_OPERATOR_BRIDGE"]
      ?? (manager.isExecutableFile(atPath: bundledBridge) ? bundledBridge : developmentBridge)
    let database =
      environment["HERMETIC_DATABASE"] ?? root.appendingPathComponent("hermetic.sqlite3").path
    let capture =
      environment["HERMETIC_CAPTURE_ROOT"] ?? root.appendingPathComponent("captures").path
    mcpSocketPath =
      environment["HERMETIC_MCP_SOCKET"]
      ?? root.appendingPathComponent("agent-service.sock").path
    let credentialRoot =
      environment["HERMETIC_MCP_CREDENTIAL_ROOT"]
      ?? root.appendingPathComponent("mcp-clients", isDirectory: true).path
    let bundledMcp = bundledHelpers.appendingPathComponent("hermetic-mcp").path
    mcpExecutablePath =
      environment["HERMETIC_MCP_EXECUTABLE"]
      ?? (manager.isExecutableFile(atPath: bundledMcp)
        ? bundledMcp
        : URL(fileURLWithPath: manager.currentDirectoryPath)
          .appendingPathComponent("target/debug/hermetic-mcp").path)
    try? manager.createDirectory(atPath: capture, withIntermediateDirectories: true)
    bridge.onTermination = { [weak self] message in
      self?.state.setServiceAvailable(false)
      self?.status.stringValue = message
      self?.setActionControlsEnabled(false)
    }
    do {
      try bridge.start(
        executable: executable, database: database, captureRoot: capture,
        mcpSocket: mcpSocketPath, credentialRoot: credentialRoot,
        fakeSecrets: environment["HERMETIC_FAKE_SECRETS"] == "1")
      request(["type": "bootstrap_demo"]) { [weak self] _ in
        self?.loadProjects()
        self?.loadRuns()
      }
      timer = Timer.scheduledTimer(withTimeInterval: 0.15, repeats: true) { [weak self] _ in
        Task { @MainActor in self?.poll() }
      }
    } catch {
      state.setServiceAvailable(false)
      status.stringValue = "Operator service unavailable: \(error.localizedDescription)"
      setActionControlsEnabled(false)
    }
  }

  private func buildWindow() {
    window.title = "Hermetic Operator"
    window.delegate = self
    window.setFrameAutosaveName("HermeticOperatorWindow")
    window.minSize = NSSize(width: 980, height: 680)

    let root = NSStackView()
    root.orientation = .vertical
    root.spacing = 8
    root.edgeInsets = NSEdgeInsets(top: 10, left: 10, bottom: 10, right: 10)
    root.translatesAutoresizingMaskIntoConstraints = false

    let navigation = NSStackView(views: [
      label("Project"), projectPopup, label("Session"), sessionPopup, label("Runbook"),
      runbookPopup, button("Disclose…", #selector(discloseResults)),
      button("Retention…", #selector(manageRetention)), status,
    ])
    navigation.spacing = 7
    projectPopup.target = self
    projectPopup.action = #selector(projectChanged)
    sessionPopup.target = self
    sessionPopup.action = #selector(sessionChanged)
    runbookPopup.target = self
    runbookPopup.action = #selector(runbookChanged)
    status.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    root.addArrangedSubview(navigation)

    let review = NSSplitView()
    review.isVertical = true
    review.dividerStyle = .paneSplitter
    review.autosaveName = "HermeticReviewSplitView"
    let versionsPane = tablePane(versionsTable, title: "Review queue / immutable versions")
    let markdownPane = readerPane()
    let stepsPane = tablePane(stepsTable, title: "Exact executable steps")
    let sidebarHuggingPriority = NSLayoutConstraint.Priority(rawValue: 450)
    let sidebarHoldingPriority = NSLayoutConstraint.Priority(rawValue: 450)
    versionsPane.setContentHuggingPriority(sidebarHuggingPriority, for: .horizontal)
    markdownPane.setContentHuggingPriority(.defaultLow, for: .horizontal)
    stepsPane.setContentHuggingPriority(sidebarHuggingPriority, for: .horizontal)
    review.addArrangedSubview(versionsPane)
    review.addArrangedSubview(markdownPane)
    review.addArrangedSubview(stepsPane)
    review.setHoldingPriority(sidebarHoldingPriority, forSubviewAt: 0)
    review.setHoldingPriority(.defaultLow, forSubviewAt: 1)
    review.setHoldingPriority(sidebarHoldingPriority, forSubviewAt: 2)
    review.translatesAutoresizingMaskIntoConstraints = false
    review.heightAnchor.constraint(greaterThanOrEqualToConstant: 290).isActive = true
    root.addArrangedSubview(review)
    review.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -20).isActive = true

    let execution = buildExecutionControls()
    root.addArrangedSubview(execution)

    terminal.terminalDelegate = self
    terminal.inputSender.replaceDelivery { [weak self] bytes in
      Task { @MainActor in self?.sendHumanInput(Array(bytes)) }
    }
    terminal.setAccessibilityLabel("Masked live terminal output")
    terminal.translatesAutoresizingMaskIntoConstraints = false
    terminal.heightAnchor.constraint(greaterThanOrEqualToConstant: 220).isActive = true
    root.addArrangedSubview(terminal)

    window.contentView = NSView()
    window.contentView?.addSubview(root)
    NSLayoutConstraint.activate([
      root.leadingAnchor.constraint(equalTo: window.contentView!.leadingAnchor),
      root.trailingAnchor.constraint(equalTo: window.contentView!.trailingAnchor),
      root.topAnchor.constraint(equalTo: window.contentView!.topAnchor),
      root.bottomAnchor.constraint(equalTo: window.contentView!.bottomAnchor),
    ])
    window.center()
    window.makeKeyAndOrderFront(nil)
  }

  private func readerPane() -> NSView {
    mode.selectedSegment = 0
    mode.target = self
    mode.action = #selector(readerModeChanged)
    reader.isEditable = false
    reader.isRichText = true
    reader.importsGraphics = false
    reader.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
    reader.textColor = .textColor
    reader.backgroundColor = .textBackgroundColor
    reader.drawsBackground = true
    reader.setAccessibilityLabel("Complete immutable Markdown runbook source or diff")
    let scroll = NSScrollView()
    scroll.hasVerticalScroller = true
    scroll.hasHorizontalScroller = false
    reader.frame = scroll.contentView.bounds
    reader.minSize = NSSize(width: 0, height: 0)
    reader.maxSize = NSSize(
      width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
    reader.isVerticallyResizable = true
    reader.isHorizontallyResizable = false
    reader.autoresizingMask = [.width]
    reader.textContainer?.containerSize = NSSize(
      width: scroll.contentSize.width, height: CGFloat.greatestFiniteMagnitude)
    reader.textContainer?.widthTracksTextView = true
    scroll.documentView = reader
    let mark = button("Mark reviewed", #selector(markReviewed))
    mark.keyEquivalent = "r"
    mark.keyEquivalentModifierMask = [.command, .shift]
    let header = NSStackView(views: [mode, mark])
    let stack = NSStackView(views: [header, findings, scroll])
    stack.orientation = .vertical
    stack.spacing = 5
    stack.translatesAutoresizingMaskIntoConstraints = false
    let view = NSView()
    view.addSubview(stack)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 6),
      stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -6),
      stack.topAnchor.constraint(equalTo: view.topAnchor),
      stack.bottomAnchor.constraint(equalTo: view.bottomAnchor),
      view.widthAnchor.constraint(greaterThanOrEqualToConstant: 430),
    ])
    return view
  }

  private func tablePane(_ table: NSTableView, title: String) -> NSView {
    let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("main"))
    column.title = title
    table.addTableColumn(column)
    table.headerView = nil
    table.delegate = self
    table.dataSource = self
    table.allowsMultipleSelection = table === stepsTable
    table.usesAlternatingRowBackgroundColors = true
    table.style = .plain
    table.rowHeight = 28
    table.intercellSpacing = NSSize(width: 0, height: 2)
    table.setAccessibilityLabel(title)
    let scroll = NSScrollView()
    scroll.hasVerticalScroller = true
    scroll.documentView = table
    scroll.widthAnchor.constraint(greaterThanOrEqualToConstant: table === versionsTable ? 190 : 225)
      .isActive = true
    return scroll
  }

  private func buildExecutionControls() -> NSView {
    let environmentRow = NSStackView(views: [
      label("Environment"), environmentPopup,
      button("New…", #selector(createEnvironment)), button("Edit…", #selector(editEnvironment)),
      button("Duplicate…", #selector(duplicateEnvironment)),
      button("Delete…", #selector(deleteEnvironment)),
      label("Initial cwd"), cwdField, cwdSourceLabel,
    ])
    environmentRow.spacing = 6
    environmentPopup.target = self
    environmentPopup.action = #selector(environmentChanged)
    cwdField.setAccessibilityLabel("Initial working directory")
    cwdField.delegate = self
    cwdField.target = self
    cwdField.action = #selector(initialCWDChanged)
    cwdSourceLabel.textColor = .secondaryLabelColor
    cwdSourceLabel.setAccessibilityLabel("Initial working directory source")

    let approveRow = NSStackView(views: [
      button("Approve one", #selector(approveOne)),
      button("Approve selection", #selector(approveSelected)),
      button("Approve whole runbook", #selector(approveAll)),
      button("Skip", #selector(skip)), button("Continue", #selector(continueRun)),
      button("Retry step", #selector(retry)), button("Restart run", #selector(restart)),
      button("Cancel", #selector(cancel)), button("Terminate", #selector(terminate)),
      button("Force kill", #selector(forceKill)), button("Finish", #selector(finish)),
    ])
    approveRow.spacing = 5
    let manualRow = NSStackView(views: [
      manual, resume, label("History run"), runHistoryPopup, label("Annotation"), annotationField,
      button("Add", #selector(addAnnotation)), historyLabel,
    ])
    manualRow.spacing = 6
    manual.target = self
    manual.action = #selector(manualChanged)
    manual.setAccessibilityLabel("Allow manual terminal input, off script")
    resume.target = self
    resume.action = #selector(resumeAutomation)
    resume.isEnabled = false
    runHistoryPopup.target = self
    runHistoryPopup.action = #selector(historyRunChanged)
    runHistoryPopup.setAccessibilityLabel("Retained run history")
    annotationField.setAccessibilityLabel("Run history annotation")
    historyLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    settings.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
    settings.setAccessibilityLabel("Exact execution settings and approval scope")
    let stack = NSStackView(views: [environmentRow, approveRow, manualRow, settings])
    stack.orientation = .vertical
    stack.spacing = 5
    return stack
  }

  private func button(_ title: String, _ action: Selector) -> NSButton {
    let value = NSButton(title: title, target: self, action: action)
    value.bezelStyle = .rounded
    return value
  }
  private func label(_ text: String) -> NSTextField { NSTextField(labelWithString: text) }

  func showSettings() {
    if settingsWindow == nil { settingsWindow = buildSettingsWindow() }
    updateSettingsProjectLabel()
    settingsWindow?.center()
    settingsWindow?.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
  }

  private func buildSettingsWindow() -> NSWindow {
    let settingsWindow = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 520, height: 230),
      styleMask: [.titled, .closable], backing: .buffered, defer: false)
    settingsWindow.title = "Settings"
    settingsWindow.isReleasedWhenClosed = false
    settingsWindow.setFrameAutosaveName("HermeticOperatorSettingsWindow")

    let heading = NSTextField(labelWithString: "MCP Clients")
    heading.font = .systemFont(ofSize: 15, weight: .semibold)
    let explanation = NSTextField(
      wrappingLabelWithString:
        "Pair an MCP client installation with the currently selected project. Credentials remain concealed in an owner-only file. Client access can be reviewed, narrowed, or revoked at any time."
    )
    explanation.textColor = .secondaryLabelColor
    settingsProjectLabel.setAccessibilityLabel("Project used for new MCP client pairing")
    let pair = button("Pair New Client…", #selector(pairMcpClient))
    pair.keyEquivalent = "\r"
    let manage = button("Manage Paired Clients…", #selector(manageMcpClients))
    let actions = NSStackView(views: [pair, manage])
    actions.spacing = 8
    actions.alignment = .centerY

    let stack = NSStackView(views: [heading, explanation, settingsProjectLabel, actions])
    stack.orientation = .vertical
    stack.alignment = .leading
    stack.spacing = 12
    stack.edgeInsets = NSEdgeInsets(top: 22, left: 24, bottom: 22, right: 24)
    stack.translatesAutoresizingMaskIntoConstraints = false
    settingsWindow.contentView = NSView()
    settingsWindow.contentView?.addSubview(stack)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: settingsWindow.contentView!.leadingAnchor),
      stack.trailingAnchor.constraint(equalTo: settingsWindow.contentView!.trailingAnchor),
      stack.topAnchor.constraint(equalTo: settingsWindow.contentView!.topAnchor),
      stack.bottomAnchor.constraint(lessThanOrEqualTo: settingsWindow.contentView!.bottomAnchor),
    ])
    return settingsWindow
  }

  private func updateSettingsProjectLabel() {
    guard projectPopup.indexOfSelectedItem >= 0, projectPopup.indexOfSelectedItem < projects.count
    else {
      settingsProjectLabel.stringValue = "New clients cannot be paired until a project is selected."
      settingsProjectLabel.textColor = .systemOrange
      return
    }
    settingsProjectLabel.stringValue =
      "New client access: \(string(projects[projectPopup.indexOfSelectedItem], "name"))"
    settingsProjectLabel.textColor = .labelColor
  }

  private func request(
    _ payload: [String: Any], reportErrors: Bool = true,
    success: @escaping (Any) -> Void = { _ in }
  ) {
    bridge.request(payload) { [weak self] result in
      switch result {
      case .success(let value): success(value)
      case .failure(let error):
        if reportErrors { self?.status.stringValue = error.localizedDescription }
      }
    }
  }

  private func loadProjects(selecting projectID: String? = nil) {
    request(["type": "projects"]) { [weak self] value in
      guard let self else { return }
      projects = dictionaries(value)
      fill(projectPopup, objects: projects, nameKey: "name")
      if let projectID,
        let index = projects.firstIndex(where: { string($0, "id") == projectID })
      {
        projectPopup.selectItem(at: index)
      }
      if projects.isEmpty {
        clearProjectDependents()
        status.stringValue = "No projects — choose File › New Project"
      } else {
        projectChanged()
        status.stringValue = "Ready — select an immutable version to review"
      }
    }
  }

  @objc func createNewProject(_ sender: Any?) {
    let nameField = NSTextField(string: "")
    nameField.placeholderString = "Project name"
    nameField.frame = NSRect(x: 0, y: 0, width: 320, height: 24)
    let alert = NSAlert()
    alert.messageText = "New Project"
    alert.informativeText = "Projects contain sessions, runbooks, environments, and run history."
    alert.accessoryView = nameField
    alert.addButton(withTitle: "Create")
    alert.addButton(withTitle: "Cancel")
    alert.window.initialFirstResponder = nameField
    guard alert.runModal() == .alertFirstButtonReturn else { return }
    let name = nameField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !name.isEmpty else {
      status.stringValue = "Project name cannot be empty"
      return
    }
    request(["type": "create_project", "name": name]) { [weak self] value in
      guard let self else { return }
      let project = dictionary(value)
      loadProjects(selecting: string(project, "id"))
      status.stringValue = "Created project “\(string(project, "name"))”"
    }
  }

  private func fill(_ popup: NSPopUpButton, objects: [[String: Any]], nameKey: String) {
    popup.removeAllItems()
    for object in objects {
      popup.addItem(withTitle: string(object, nameKey))
    }
  }

  func refreshCatalogNow() {
    lastCatalogRefresh = Date()
    refreshProjectsPreservingSelection()
  }

  private func refreshProjectsPreservingSelection() {
    let selectedProjectID = selectedID(projectPopup, in: projects)
    request(["type": "projects"], reportErrors: false) { [weak self] value in
      guard let self else { return }
      let refreshed = dictionaries(value)
      if catalogSignature(refreshed, labelKey: "name")
        != catalogSignature(projects, labelKey: "name")
      {
        projects = refreshed
        fill(projectPopup, objects: projects, nameKey: "name")
        select(selectedProjectID, in: projectPopup, objects: projects)
      }
      guard let projectID = selectedID(projectPopup, in: projects) else {
        clearProjectDependents()
        return
      }
      refreshSessionsPreservingSelection(projectID: projectID)
    }
  }

  private func refreshSessionsPreservingSelection(projectID: String) {
    let selectedSessionID = selectedID(sessionPopup, in: sessions)
    request(["type": "sessions", "project_id": projectID], reportErrors: false) {
      [weak self] value in
      guard let self else { return }
      let refreshed = dictionaries(value)
      if catalogSignature(refreshed, labelKey: "title")
        != catalogSignature(sessions, labelKey: "title")
      {
        sessions = refreshed
        fill(sessionPopup, objects: sessions, nameKey: "title")
        select(selectedSessionID, in: sessionPopup, objects: sessions)
      }
      guard let sessionID = selectedID(sessionPopup, in: sessions) else {
        clearSessionDependents()
        return
      }
      refreshRunbooksPreservingSelection(sessionID: sessionID)
    }
  }

  private func refreshRunbooksPreservingSelection(sessionID: String) {
    let selectedRunbookID = selectedID(runbookPopup, in: runbooks)
    request(["type": "runbooks", "session_id": sessionID], reportErrors: false) {
      [weak self] value in
      guard let self else { return }
      let refreshed = dictionaries(value)
      if catalogSignature(refreshed, labelKey: "title")
        != catalogSignature(runbooks, labelKey: "title")
      {
        runbooks = refreshed
        fill(runbookPopup, objects: runbooks, nameKey: "title")
        select(selectedRunbookID, in: runbookPopup, objects: runbooks)
      }
      guard let runbookID = selectedID(runbookPopup, in: runbooks) else {
        clearRunbookDependents()
        return
      }
      refreshVersionsPreservingSelection(runbookID: runbookID)
    }
  }

  private func refreshVersionsPreservingSelection(runbookID: String) {
    let selectedVersionID = state.selectedVersionID
    request(["type": "versions", "runbook_id": runbookID], reportErrors: false) {
      [weak self] value in
      guard let self else { return }
      let refreshed = dictionaries(value)
      guard
        catalogSignature(refreshed, labelKey: "created_at")
          != catalogSignature(versions, labelKey: "created_at")
      else { return }
      versions = refreshed
      versionsTable.reloadData()
      let row =
        selectedVersionID.flatMap { id in
          versions.firstIndex(where: { string($0, "id") == id })
        } ?? (versions.isEmpty ? nil : 0)
      if let row {
        versionsTable.selectRowIndexes([row], byExtendingSelection: false)
        loadVersion(row)
      } else {
        clearVersionSelection()
      }
    }
  }

  private func selectedID(_ popup: NSPopUpButton, in objects: [[String: Any]]) -> String? {
    let index = popup.indexOfSelectedItem
    guard index >= 0, index < objects.count else { return nil }
    return string(objects[index], "id")
  }

  private func select(
    _ preferredID: String?, in popup: NSPopUpButton, objects: [[String: Any]]
  ) {
    let index =
      preferredID.flatMap { id in
        objects.firstIndex(where: { string($0, "id") == id })
      } ?? (objects.isEmpty ? nil : 0)
    if let index { popup.selectItem(at: index) }
  }

  private func catalogSignature(_ objects: [[String: Any]], labelKey: String) -> [String] {
    objects.map { string($0, "id") + "\u{1f}" + string($0, labelKey) }
  }

  @objc private func projectChanged() {
    guard projectPopup.indexOfSelectedItem >= 0, projectPopup.indexOfSelectedItem < projects.count
    else {
      clearProjectDependents()
      return
    }
    let projectID = string(projects[projectPopup.indexOfSelectedItem], "id")
    updateSettingsProjectLabel()
    request(["type": "sessions", "project_id": projectID]) { [weak self] value in
      guard let self else { return }
      sessions = dictionaries(value)
      fill(sessionPopup, objects: sessions, nameKey: "title")
      if sessions.isEmpty { clearSessionDependents() } else { sessionChanged() }
    }
    loadEnvironments(projectID)
  }

  @objc private func sessionChanged() {
    guard sessionPopup.indexOfSelectedItem >= 0, sessionPopup.indexOfSelectedItem < sessions.count
    else {
      clearSessionDependents()
      return
    }
    request([
      "type": "runbooks", "session_id": string(sessions[sessionPopup.indexOfSelectedItem], "id"),
    ]) { [weak self] value in
      guard let self else { return }
      runbooks = dictionaries(value)
      fill(runbookPopup, objects: runbooks, nameKey: "title")
      if runbooks.isEmpty { clearRunbookDependents() } else { runbookChanged() }
    }
  }

  @objc private func runbookChanged() {
    guard runbookPopup.indexOfSelectedItem >= 0, runbookPopup.indexOfSelectedItem < runbooks.count
    else {
      clearRunbookDependents()
      return
    }
    request([
      "type": "versions", "runbook_id": string(runbooks[runbookPopup.indexOfSelectedItem], "id"),
    ]) { [weak self] value in
      guard let self else { return }
      versions = dictionaries(value)
      versionsTable.reloadData()
      if !versions.isEmpty {
        versionsTable.selectRowIndexes([0], byExtendingSelection: false)
        loadVersion(0)
      } else {
        clearVersionSelection()
      }
    }
  }

  private func clearProjectDependents() {
    sessions = []
    sessionPopup.removeAllItems()
    environments = []
    environmentPopup.removeAllItems()
    clearSessionDependents()
  }

  private func clearSessionDependents() {
    runbooks = []
    runbookPopup.removeAllItems()
    clearRunbookDependents()
  }

  private func clearRunbookDependents() {
    versions = []
    versionsTable.reloadData()
    clearVersionSelection()
  }

  private func clearVersionSelection() {
    selectedVersion = [:]
    clientSuggestedCWD = nil
    cwdField.stringValue = FileManager.default.currentDirectoryPath
    updateCWDSourceLabel()
    comparison = [:]
    steps = []
    stepsTable.reloadData()
    reader.string = ""
    findings.stringValue = "No version selected"
    settings.stringValue = "No execution settings prepared"
  }

  private func loadVersion(_ row: Int) {
    guard row >= 0, row < versions.count else { return }
    let id = string(versions[row], "id")
    state.selectVersion(id)
    request(["type": "version", "version_id": id]) { [weak self] value in
      guard let self else { return }
      selectedVersion = dictionary(value)
      clientSuggestedCWD = selectedVersion["suggested_initial_cwd"] as? String
      cwdField.stringValue =
        clientSuggestedCWD ?? FileManager.default.currentDirectoryPath
      updateCWDSourceLabel()
      steps = dictionaries(selectedVersion["steps"] as Any)
      stepsTable.reloadData()
      readerModeChanged()
      renderFindings()
      loadComparison()
      updateSettings(scope: "Not yet approved")
    }
  }

  private func loadComparison() {
    guard let parent = selectedVersion["parent_version_id"] as? String else {
      comparison = [:]
      return
    }
    request(["type": "compare", "before_id": parent, "after_id": string(selectedVersion, "id")]) {
      [weak self] value in
      self?.comparison = dictionary(value)
      self?.readerModeChanged()
    }
  }

  private func renderFindings() {
    let items = dictionaries(selectedVersion["findings"] as Any)
    if items.isEmpty {
      findings.stringValue = "Valid · no parser findings"
      return
    }
    findings.stringValue = items.map {
      "\(string($0, "severity").uppercased()): \(string($0, "message"))"
    }.joined(separator: "\n")
  }

  @objc private func readerModeChanged() {
    switch mode.selectedSegment {
    case 1: renderColoredDiff(renderDiff(dictionaries(comparison["source_diff"] as Any)))
    case 2:
      let values = dictionaries(comparison["steps"] as Any)
      renderColoredDiff(
        values.map { step in
          let flags = [
            "presence=\(string(step, "presence"))", "changed=\(step["execution_changed"] ?? false)",
            "reordered=\(step["reordered"] ?? false)",
          ]
          let section =
            "## \(string(step, "step_id")) [\(flags.joined(separator: ", "))]\n"
            + renderDiff(dictionaries(step["execution_diff"] as Any))
          return section.hasSuffix("\n") ? section : section + "\n"
        }.joined())
    case 3: loadHistory()
    default: renderMarkdownSource(string(selectedVersion, "source"))
    }
  }

  private func renderPlainReader(_ text: String) {
    reader.textStorage?.setAttributedString(
      NSAttributedString(
        string: text,
        attributes: [
          .font: NSFont.monospacedSystemFont(ofSize: 12, weight: .regular),
          .foregroundColor: NSColor.textColor,
        ]))
  }

  private func renderColoredDiff(_ text: String) {
    let highlighted = NSMutableAttributedString(
      string: text,
      attributes: [
        .font: NSFont.monospacedSystemFont(ofSize: 12, weight: .regular),
        .foregroundColor: NSColor.textColor,
      ])
    let value = text as NSString
    var location = 0
    while location < value.length {
      let range = value.lineRange(for: NSRange(location: location, length: 0))
      let line = value.substring(with: range)
      if line.hasPrefix("+ ") {
        highlighted.addAttributes(
          [
            .foregroundColor: NSColor.systemGreen,
            .backgroundColor: NSColor.systemGreen.withAlphaComponent(0.14),
          ], range: range)
      } else if line.hasPrefix("- ") {
        highlighted.addAttributes(
          [
            .foregroundColor: NSColor.systemRed,
            .backgroundColor: NSColor.systemRed.withAlphaComponent(0.12),
          ], range: range)
      }
      location = NSMaxRange(range)
    }
    reader.textStorage?.setAttributedString(highlighted)
  }

  private func renderMarkdownSource(_ source: String) {
    let paragraph = NSMutableParagraphStyle()
    paragraph.lineSpacing = 2
    let highlighted = NSMutableAttributedString(
      string: source,
      attributes: [
        .font: NSFont.monospacedSystemFont(ofSize: 12, weight: .regular),
        .foregroundColor: NSColor.textColor,
        .paragraphStyle: paragraph,
      ])
    applyMarkdownPattern(
      "(?m)^#{1,6}[ \\t].*$", to: highlighted,
      attributes: [
        .font: NSFont.monospacedSystemFont(ofSize: 14, weight: .bold),
        .foregroundColor: NSColor.systemBlue,
      ])
    applyMarkdownPattern(
      "(?m)^[ \\t]*>[ \\t]?.*$", to: highlighted,
      attributes: [.foregroundColor: NSColor.systemGray])
    applyMarkdownPattern(
      "(?m)^[ \\t]*(?:[-+*]|[0-9]+\\.)[ \\t]+", to: highlighted,
      attributes: [.foregroundColor: NSColor.systemBlue])
    applyMarkdownPattern(
      "\\[[^\\]\\n]+\\]\\([^\\)\\n]+\\)", to: highlighted,
      attributes: [
        .foregroundColor: NSColor.linkColor, .underlineStyle: NSUnderlineStyle.single.rawValue,
      ])
    applyMarkdownPattern(
      "(?:\\*\\*[^*\\n]+\\*\\*|__[^_\\n]+__)", to: highlighted,
      attributes: [.font: NSFont.monospacedSystemFont(ofSize: 12, weight: .bold)])
    applyMarkdownPattern(
      "(?<!`)`[^`\\n]+`(?!`)", to: highlighted,
      attributes: [
        .foregroundColor: NSColor.systemOrange,
        .backgroundColor: NSColor.quaternaryLabelColor,
      ])
    highlightFencedCode(in: highlighted, source: source)
    reader.textStorage?.setAttributedString(highlighted)
  }

  private func applyMarkdownPattern(
    _ pattern: String, to text: NSMutableAttributedString,
    attributes: [NSAttributedString.Key: Any]
  ) {
    guard let expression = try? NSRegularExpression(pattern: pattern) else { return }
    let range = NSRange(location: 0, length: text.length)
    for match in expression.matches(in: text.string, range: range) {
      text.addAttributes(attributes, range: match.range)
    }
  }

  private func highlightFencedCode(in text: NSMutableAttributedString, source: String) {
    let value = source as NSString
    var location = 0
    var insideFence = false
    while location < value.length {
      let lineRange = value.lineRange(for: NSRange(location: location, length: 0))
      let line = value.substring(with: lineRange).trimmingCharacters(in: .whitespacesAndNewlines)
      let isFence = line.hasPrefix("```") || line.hasPrefix("~~~")
      if isFence {
        text.addAttributes(
          [
            .font: NSFont.monospacedSystemFont(ofSize: 12, weight: .bold),
            .foregroundColor: NSColor.systemPurple,
          ], range: lineRange)
        insideFence.toggle()
      } else if insideFence {
        text.addAttributes(
          [
            .foregroundColor: NSColor.systemTeal,
            .backgroundColor: NSColor.quaternaryLabelColor,
          ], range: lineRange)
      }
      location = NSMaxRange(lineRange)
    }
  }

  private func renderDiff(_ lines: [[String: Any]]) -> String {
    var output = ""
    for (index, line) in lines.enumerated() {
      let prefix = ["added": "+ ", "removed": "- ", "equal": "  "][string(line, "kind")] ?? "? "
      let text = string(line, "text")
      output += prefix + text
      if !text.hasSuffix("\n"), index < lines.count - 1 { output += "\n" }
    }
    return output
  }

  private func loadHistory() {
    guard let runID = selectedHistoryRunID ?? activeRunID else {
      renderPlainReader("No retained run is available.")
      return
    }
    request(["type": "run_detail", "run_id": runID]) { [weak self] value in
      guard let self else { return }
      let detail = dictionary(value)
      let data = try? JSONSerialization.data(
        withJSONObject: detail, options: [.prettyPrinted, .sortedKeys])
      let history = data.flatMap { String(data: $0, encoding: .utf8) } ?? "History unavailable"
      self.renderPlainReader(self.boundedHistory(history))
      self.request(["type": "masked_transcript", "run_id": runID], reportErrors: false) { value in
        let encoded = dictionary(value)["bytes_base64"] as? String
        let bytes = encoded.flatMap { Data(base64Encoded: $0) } ?? Data()
        let transcript = String(decoding: bytes, as: UTF8.self)
        self.renderPlainReader(
          self.boundedHistory(
            history + "\n\n--- MASKED TRANSCRIPT (best effort exact known values) ---\n"
              + transcript))
      }
    }
  }

  private func loadRuns() {
    request(["type": "runs"], reportErrors: false) { [weak self] value in
      guard let self else { return }
      runs = dictionaries(value)
      runHistoryPopup.removeAllItems()
      for run in runs {
        runHistoryPopup.addItem(
          withTitle:
            "\(string(run, "id").prefix(8)) · \(string(run, "lifecycle")) · version \(string(run, "version_id").prefix(8))"
        )
      }
      let preferred = selectedHistoryRunID ?? activeRunID
      if let index = runs.firstIndex(where: { string($0, "id") == preferred }) {
        runHistoryPopup.selectItem(at: index)
      }
      historyRunChanged()
    }
  }

  @objc private func historyRunChanged() {
    guard runHistoryPopup.indexOfSelectedItem >= 0,
      runHistoryPopup.indexOfSelectedItem < runs.count
    else { return }
    selectedHistoryRunID = string(runs[runHistoryPopup.indexOfSelectedItem], "id")
    if mode.selectedSegment == 3 { loadHistory() }
  }

  @objc private func markReviewed() {
    guard let id = state.selectedVersionID else { return }
    request(["type": "mark_reviewed", "version_id": id, "operator_id": NSUserName()]) {
      [weak self] _ in
      self?.status.stringValue = "Immutable version marked reviewed"
      self?.runbookChanged()
    }
  }

  @objc private func pairMcpClient() {
    guard projectPopup.indexOfSelectedItem >= 0, projectPopup.indexOfSelectedItem < projects.count
    else {
      status.stringValue = "Select a project before pairing an MCP client"
      return
    }
    let project = projects[projectPopup.indexOfSelectedItem]
    let alert = NSAlert()
    alert.messageText = "Pair MCP client"
    alert.informativeText =
      "This installation will receive access only to \(string(project, "name")). A new project created by it is granted automatically. The credential is stored in an owner-only file and is not displayed."
    alert.addButton(withTitle: "Pair")
    alert.addButton(withTitle: "Cancel")
    let name = NSTextField(string: "")
    name.placeholderString = "Client installation name"
    name.frame = NSRect(x: 0, y: 0, width: 420, height: 24)
    name.setAccessibilityLabel("MCP client installation name")
    alert.accessoryView = name
    guard alert.runModal() == .alertFirstButtonReturn else { return }
    request([
      "type": "pair_client", "display_name": name.stringValue,
      "project_ids": [string(project, "id")],
    ]) { [weak self] value in
      guard let self else { return }
      let paired = dictionary(value)
      let credentialFile = paired["credential_file"] as? String ?? ""
      let configuration: [String: Any] = [
        "mcpServers": [
          "hermetic": [
            "command": mcpExecutablePath,
            "args": [
              "--socket", paired["mcp_socket"] as? String ?? mcpSocketPath,
              "--credential-file", credentialFile,
            ],
          ]
        ]
      ]
      let data = try? JSONSerialization.data(
        withJSONObject: configuration, options: [.prettyPrinted, .sortedKeys])
      let text = data.flatMap { String(data: $0, encoding: .utf8) } ?? "Configuration unavailable"
      let result = NSAlert()
      result.messageText = "MCP client paired"
      result.informativeText =
        "Add this configuration to the intended client. It contains file paths, not credential material."
      result.addButton(withTitle: "Done")
      let editor = NSTextView(frame: NSRect(x: 0, y: 0, width: 560, height: 150))
      editor.isEditable = true
      editor.isRichText = false
      editor.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
      editor.string = text
      editor.setAccessibilityLabel("Paired MCP client configuration")
      result.accessoryView = editor
      result.runModal()
      status.stringValue = "Paired MCP client; credential remains concealed in its owner-only file"
    }
  }

  @objc private func manageMcpClients() {
    request(["type": "clients"]) { [weak self] value in
      guard let self else { return }
      let clients = dictionaries(value)
      let active = clients.filter { $0["revoked"] as? Bool != true }
      let alert = NSAlert()
      alert.messageText = "Paired MCP clients"
      guard !active.isEmpty else {
        alert.informativeText = "No active client installations are paired."
        alert.addButton(withTitle: "Done")
        alert.runModal()
        return
      }
      alert.informativeText =
        "Choose a client to manage its exact project access or revoke it. Grant changes do not cancel operator-approved runs or retract information already received."
      alert.addButton(withTitle: "Done")
      alert.addButton(withTitle: "Manage Project Access…")
      alert.addButton(withTitle: "Revoke Selected")
      let popup = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 480, height: 26))
      for client in active {
        let grants = (client["project_ids"] as? [String] ?? []).count
        popup.addItem(
          withTitle:
            "\(string(client, "display_name")) · \(string(client, "id").prefix(8)) · \(grants) project grant(s)"
        )
      }
      popup.setAccessibilityLabel("Active paired MCP clients")
      alert.accessoryView = popup
      let response = alert.runModal()
      guard response != .alertFirstButtonReturn else { return }
      let selected = active[popup.indexOfSelectedItem]
      if response == .alertSecondButtonReturn {
        self.editProjectGrants(selected)
      } else {
        self.request(["type": "revoke_client", "client_id": string(selected, "id")]) { _ in
          self.status.stringValue = "MCP client revoked; live runs were not affected"
        }
      }
    }
  }

  private func editProjectGrants(_ client: [String: Any]) {
    let existing = Set(client["project_ids"] as? [String] ?? [])
    let checkboxes = projects.enumerated().map { index, project in
      let checkbox = NSButton(
        checkboxWithTitle: string(project, "name"), target: nil, action: nil)
      checkbox.tag = index
      checkbox.state = existing.contains(string(project, "id")) ? .on : .off
      checkbox.setAccessibilityLabel("Grant access to project \(string(project, "name"))")
      return checkbox
    }
    let projectStack = NSStackView(views: checkboxes)
    projectStack.orientation = .vertical
    projectStack.alignment = .leading
    projectStack.spacing = 6
    projectStack.edgeInsets = NSEdgeInsets(top: 8, left: 8, bottom: 8, right: 8)
    projectStack.frame = NSRect(
      x: 0, y: 0, width: 500,
      height: max(60, min(260, CGFloat(checkboxes.count * 28 + 16))))
    let scroll = NSScrollView(
      frame: NSRect(x: 0, y: 0, width: 500, height: min(260, projectStack.frame.height)))
    scroll.hasVerticalScroller = true
    scroll.documentView = projectStack
    let alert = NSAlert()
    alert.messageText = "Project access for \(string(client, "display_name"))"
    alert.informativeText =
      "Checked projects become visible to this client after Save. Unchecked projects are immediately unavailable to future MCP requests."
    alert.addButton(withTitle: "Save Access")
    alert.addButton(withTitle: "Cancel")
    alert.accessoryView = scroll
    guard alert.runModal() == .alertFirstButtonReturn else { return }
    let projectIDs = checkboxes.compactMap { checkbox in
      checkbox.state == .on ? string(projects[checkbox.tag], "id") : nil
    }
    request([
      "type": "update_client_grants", "client_id": string(client, "id"),
      "project_ids": projectIDs,
    ]) { [weak self] _ in
      self?.status.stringValue =
        "Updated MCP project access to \(projectIDs.count) project(s); live runs were not affected"
    }
  }

  @objc private func discloseResults() {
    guard let runID = selectedHistoryRunID ?? activeRunID else {
      status.stringValue = "Select a retained run before releasing results"
      return
    }
    request(["type": "clients"]) { [weak self] clientValue in
      guard let self else { return }
      let clients = dictionaries(clientValue).filter { $0["revoked"] as? Bool != true }
      guard !clients.isEmpty else {
        status.stringValue = "Pair an MCP client before releasing results"
        return
      }
      request(["type": "run_detail", "run_id": runID]) { detailValue in
        let attempts = dictionaries(dictionary(detailValue)["attempts"] as Any).filter {
          $0["ended_at"] is String
        }
        guard !attempts.isEmpty else {
          self.status.stringValue = "No completed attempts are available for disclosure"
          return
        }
        let alert = NSAlert()
        alert.messageText = "Release a fixed result snapshot"
        alert.informativeText =
          "Choose the exact destination and scope. The preview is immutable; later output, retries, and notes will not be added. Masking is best effort and transformed secrets may remain."
        alert.addButton(withTitle: "Preview")
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: "Manage Existing")
        let clientPopup = NSPopUpButton()
        for client in clients {
          clientPopup.addItem(withTitle: string(client, "display_name"))
        }
        clientPopup.setAccessibilityLabel("Disclosure destination client")
        let scopePopup = NSPopUpButton()
        for attempt in attempts {
          scopePopup.addItem(
            withTitle:
              "Step " + string(attempt, "step_id") + " attempt "
              + String(describing: attempt["attempt_number"] ?? 0))
        }
        scopePopup.addItem(withTitle: "Bundle all completed attempts")
        scopePopup.setAccessibilityLabel("Disclosure attempt or bundle scope")
        let stack = NSStackView(views: [clientPopup, scopePopup])
        stack.orientation = .vertical
        stack.spacing = 7
        stack.frame = NSRect(x: 0, y: 0, width: 500, height: 58)
        alert.accessoryView = stack
        let response = alert.runModal()
        if response == .alertThirdButtonReturn {
          self.manageDisclosures(runID)
          return
        }
        guard response == .alertFirstButtonReturn else { return }
        let chosen =
          scopePopup.indexOfSelectedItem == attempts.count
          ? attempts : [attempts[scopePopup.indexOfSelectedItem]]
        let selections: [[String: Any]] = chosen.map {
          [
            "attempt_id": string($0, "id"), "relative_byte_start": NSNull(),
            "relative_byte_end": NSNull(), "include_status_summary": true,
            "include_manual_intervals": true,
          ]
        }
        let disclosureRequest: [String: Any] = [
          "client_id": string(clients[clientPopup.indexOfSelectedItem], "id"),
          "run_id": runID, "selections": selections,
        ]
        self.request(["type": "preview_disclosure", "request": disclosureRequest]) {
          previewValue in
          let preview = dictionary(previewValue)
          let payload = preview["payload"] ?? [:]
          let data = try? JSONSerialization.data(
            withJSONObject: payload, options: [.prettyPrinted, .sortedKeys])
          let exact = data.flatMap { String(data: $0, encoding: .utf8) } ?? "Preview unavailable"
          let confirmation = NSAlert()
          confirmation.alertStyle = .warning
          confirmation.messageText =
            "Release exactly this content to " + string(preview, "destination_display_name") + "?"
          confirmation.informativeText =
            "Snapshot SHA-256: " + string(preview, "payload_sha256")
            + "\nRevocation stops future retrieval but cannot retract copies already received."
          confirmation.addButton(withTitle: "Release Snapshot")
          confirmation.addButton(withTitle: "Keep Withheld")
          let editor = NSTextView(frame: NSRect(x: 0, y: 0, width: 620, height: 260))
          editor.isEditable = false
          editor.isRichText = false
          editor.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
          editor.string = exact
          editor.setAccessibilityLabel("Exact sanitized disclosure preview")
          confirmation.accessoryView = editor
          guard confirmation.runModal() == .alertFirstButtonReturn else { return }
          self.request([
            "type": "release_disclosure", "request": disclosureRequest,
            "preview_digest": string(preview, "preview_digest"),
          ]) { releasedValue in
            let released = dictionary(releasedValue)
            self.status.stringValue =
              "Released fixed " + string(released, "kind") + " snapshot "
              + String(string(released, "id").prefix(8))
          }
        }
      }
    }
  }

  private func manageDisclosures(_ runID: String) {
    request(["type": "disclosures", "run_id": runID]) { [weak self] value in
      guard let self else { return }
      let disclosures = dictionaries(value)
      let available = disclosures.filter { $0["revoked"] as? Bool != true }
      let alert = NSAlert()
      alert.messageText = "Released result snapshots"
      guard !available.isEmpty else {
        alert.informativeText = "No active snapshots exist for this run."
        alert.addButton(withTitle: "Done")
        alert.runModal()
        return
      }
      alert.informativeText =
        "Revocation denies later fetches but cannot retract content already received."
      alert.addButton(withTitle: "Done")
      alert.addButton(withTitle: "Revoke Selected")
      let popup = NSPopUpButton()
      for disclosure in available {
        popup.addItem(
          withTitle:
            string(disclosure, "kind") + " · " + String(string(disclosure, "id").prefix(8)) + " · "
            + String(describing: disclosure["payload_bytes"] ?? 0) + " bytes")
      }
      popup.setAccessibilityLabel("Released result snapshots")
      alert.accessoryView = popup
      guard alert.runModal() == .alertSecondButtonReturn else { return }
      self.request([
        "type": "revoke_disclosure",
        "disclosure_id": string(available[popup.indexOfSelectedItem], "id"),
      ]) { _ in self.status.stringValue = "Disclosure revoked for future retrieval" }
    }
  }

  @objc func exportResults() {
    guard let runID = selectedHistoryRunID ?? activeRunID else {
      status.stringValue = "Select a retained run before exporting"
      return
    }
    request(["type": "preview_export", "run_id": runID]) { [weak self] value in
      guard let self else { return }
      let preview = dictionary(value)
      let alert = NSAlert()
      alert.messageText = "Preview portable Hermetic run export"
      alert.informativeText =
        "YAML front matter records the runnable source manifest and non-secret runtime metadata. Configured values and secure references are excluded by exact best-effort masking. Transformed or encoded secrets may remain; inspect the complete preview before choosing a destination."
      alert.addButton(withTitle: "Choose Destination…")
      alert.addButton(withTitle: "Cancel")
      let editor = NSTextView(frame: NSRect(x: 0, y: 0, width: 650, height: 300))
      editor.isEditable = false
      editor.isRichText = false
      editor.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
      editor.string = string(preview, "content")
      editor.setAccessibilityLabel("Exact portable Hermetic run export preview")
      alert.accessoryView = editor
      guard alert.runModal() == .alertFirstButtonReturn else { return }
      let panel = NSSavePanel()
      panel.nameFieldStringValue = "hermetic-run-" + String(runID.prefix(8)) + ".md"
      panel.canCreateDirectories = true
      guard panel.runModal() == .OK, let url = panel.url else { return }
      self.request([
        "type": "write_export", "run_id": runID, "path": url.path,
        "preview_sha256": string(preview, "sha256"),
      ]) { written in
        self.status.stringValue =
          "Wrote sanitized export (" + String(describing: written) + " bytes) to "
          + url.lastPathComponent
      }
    }
  }

  func exportRunbook() {
    guard let versionID = state.selectedVersionID else {
      status.stringValue = "Select an immutable runbook version before exporting"
      return
    }
    request(["type": "preview_runbook_export", "version_id": versionID]) { [weak self] value in
      guard let self else { return }
      let preview = dictionary(value)
      let alert = NSAlert()
      alert.messageText = "Preview portable runbook export"
      alert.informativeText =
        "This artifact contains the exact runbook Markdown and integrity metadata, but no run results or transcript. Source may contain sensitive literals; inspect it before committing to revision control."
      alert.addButton(withTitle: "Choose Destination…")
      alert.addButton(withTitle: "Cancel")
      let editor = NSTextView(frame: NSRect(x: 0, y: 0, width: 650, height: 300))
      editor.isEditable = false
      editor.isRichText = false
      editor.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
      editor.string = string(preview, "content")
      editor.setAccessibilityLabel("Exact portable runbook export preview")
      alert.accessoryView = editor
      guard alert.runModal() == .alertFirstButtonReturn else { return }
      let panel = NSSavePanel()
      let runbookTitle = runbookPopup.titleOfSelectedItem ?? "runbook"
      let safeTitle = runbookTitle.replacingOccurrences(of: "/", with: "-")
      panel.nameFieldStringValue = safeTitle + ".md"
      panel.canCreateDirectories = true
      guard panel.runModal() == .OK, let url = panel.url else { return }
      request([
        "type": "write_runbook_export", "version_id": versionID, "path": url.path,
        "preview_sha256": string(preview, "sha256"),
      ]) { written in
        self.status.stringValue =
          "Wrote runbook export (" + String(describing: written) + " bytes) to "
          + url.lastPathComponent
      }
    }
  }

  func importRunbook() {
    guard let projectID = selectedID(projectPopup, in: projects),
      let sessionID = selectedID(sessionPopup, in: sessions)
    else {
      status.stringValue = "Select a project and session before importing a runbook"
      return
    }
    let panel = NSOpenPanel()
    panel.title = "Import Hermetic Runbook"
    panel.message =
      "Choose a Hermetic Markdown export. It will be imported as a new pending runbook for normal review and approval."
    if let markdownType = UTType(filenameExtension: "md") {
      panel.allowedContentTypes = [markdownType]
    }
    panel.allowsMultipleSelection = false
    guard panel.runModal() == .OK, let url = panel.url else { return }
    let content: String
    do {
      content = try String(contentsOf: url, encoding: .utf8)
    } catch {
      status.stringValue = "Could not read import: \(error.localizedDescription)"
      return
    }
    request([
      "type": "import_runbook", "project_id": projectID, "session_id": sessionID,
      "content": content, "operator_id": NSUserName(),
    ]) { [weak self] value in
      guard let self else { return }
      let imported = dictionary(value)
      let importedRunbookID = string(imported, "runbook_id")
      request(["type": "runbooks", "session_id": sessionID]) { [weak self] value in
        guard let self else { return }
        runbooks = dictionaries(value)
        fill(runbookPopup, objects: runbooks, nameKey: "title")
        select(importedRunbookID, in: runbookPopup, objects: runbooks)
        runbookChanged()
        status.stringValue =
          "Imported runbook; review its source and choose an environment before approval"
      }
    }
  }

  @objc func manageRetention() {
    guard let runID = selectedHistoryRunID ?? activeRunID else {
      status.stringValue = "Select a retained run before planning cleanup"
      return
    }
    request(["type": "retention_settings"]) { [weak self] settingsValue in
      guard let self else { return }
      let current = dictionary(settingsValue)
      self.request(["type": "retention_pressure"]) { pressureValue in
        let pressure = dictionary(pressureValue)
        let alert = NSAlert()
        alert.messageText = "Retention settings and cleanup"
        alert.informativeText =
          "Limits only prompt cleanup; Hermetic never deletes automatically. Stored transcript bytes: "
          + String(describing: pressure["transcript_bytes"] ?? 0) + ". Cleanup required: "
          + String(describing: pressure["cleanup_required"] ?? false) + "."
        alert.addButton(withTitle: "Save & Preview Cleanup")
        alert.addButton(withTitle: "Cancel")
        let age = NSTextField(string: (current["maximum_age_days"] as? NSNumber)?.stringValue ?? "")
        age.placeholderString = "Maximum age days (blank disables)"
        age.setAccessibilityLabel("Maximum retention age in days")
        let quota = NSTextField(
          string: String((current["transcript_soft_limit_bytes"] as? NSNumber)?.uint64Value ?? 0))
        quota.setAccessibilityLabel("Transcript soft quota bytes")
        let perRun = NSTextField(
          string: String((current["per_run_warning_bytes"] as? NSNumber)?.uint64Value ?? 0))
        perRun.setAccessibilityLabel("Per-run warning bytes")
        let freeSpace = NSTextField(
          string: String((current["free_space_warning_bytes"] as? NSNumber)?.uint64Value ?? 0))
        freeSpace.setAccessibilityLabel("Free-space warning bytes")
        let mode = NSPopUpButton()
        mode.addItems(withTitles: ["Output only", "Full run record"])
        mode.setAccessibilityLabel("Cleanup deletion mode")
        let snapshots = NSButton(
          checkboxWithTitle: "Delete frozen snapshot content too", target: nil, action: nil)
        let stack = NSStackView(views: [age, quota, perRun, freeSpace, mode, snapshots])
        stack.orientation = .vertical
        stack.spacing = 6
        stack.frame = NSRect(x: 0, y: 0, width: 500, height: 160)
        alert.accessoryView = stack
        guard alert.runModal() == .alertFirstButtonReturn else { return }
        let updated: [String: Any] = [
          "maximum_age_days": age.stringValue.isEmpty ? NSNull() : Int(age.stringValue) ?? 0,
          "transcript_soft_limit_bytes": UInt64(quota.stringValue) ?? 0,
          "per_run_warning_bytes": UInt64(perRun.stringValue) ?? 0,
          "free_space_warning_bytes": UInt64(freeSpace.stringValue) ?? 0,
        ]
        self.request(["type": "update_retention_settings", "settings": updated]) { _ in
          let item: [String: Any] = [
            "run_id": runID, "mode": mode.indexOfSelectedItem == 0 ? "output_only" : "full_record",
            "delete_disclosures": snapshots.state == .on,
          ]
          let cleanupRequest: [String: Any] = ["items": [item]]
          self.request(["type": "plan_cleanup", "request": cleanupRequest]) { planValue in
            let plan = dictionary(planValue)
            let items = dictionaries(plan["items"] as Any)
            let itemPreview = items.first ?? [:]
            let confirmation = NSAlert()
            confirmation.alertStyle = .warning
            confirmation.messageText = "Confirm this exact cleanup plan?"
            confirmation.informativeText =
              "Mode: " + string(itemPreview, "mode") + "; active protected: "
              + String(describing: itemPreview["active_protected"] ?? false)
              + "; transcript chunks: "
              + String(describing: itemPreview["transcript_chunks"] ?? 0)
              + "; frozen snapshots: "
              + String(describing: itemPreview["disclosure_count"] ?? 0)
              + "; secure references preserved: "
              + String(describing: itemPreview["secure_reference_count"] ?? 0)
              + "; estimated bytes: "
              + String(describing: plan["estimated_reclaimable_bytes"] ?? 0)
              + "; version preserved: "
              + String(describing: itemPreview["version_preserved"] ?? true) + ".\n\nPlan digest: "
              + string(plan, "plan_digest")
              + "\n\nDeletion is not secure physical erasure and cannot erase backups. External Keychain entries are never deleted."
            let confirmButton = confirmation.addButton(withTitle: "Confirm Deletion")
            confirmation.addButton(withTitle: "Keep Everything")
            if (itemPreview["active_protected"] as? Bool) == true {
              confirmButton.title = "Active Run Protected"
              confirmButton.isEnabled = false
            }
            guard confirmation.runModal() == .alertFirstButtonReturn else { return }
            self.request([
              "type": "confirm_cleanup", "request": cleanupRequest,
              "plan_digest": string(plan, "plan_digest"),
            ]) { jobValue in
              let job = dictionary(jobValue)
              self.status.stringValue =
                "Cleanup job " + String(string(job, "id").prefix(8)) + ": "
                + string(job, "state")
              self.loadRuns()
            }
          }
        }
      }
    }
  }

  private func loadEnvironments(_ projectID: String, selecting environmentID: String? = nil) {
    request(["type": "environments", "project_id": projectID]) { [weak self] value in
      guard let self else { return }
      environments = dictionaries(value)
      environmentPopup.removeAllItems()
      for item in environments {
        environmentPopup.addItem(withTitle: string(dictionary(item["environment"] as Any), "name"))
      }
      if let environmentID,
        let selectedIndex = environments.firstIndex(where: {
          string(dictionary($0["environment"] as Any), "id") == environmentID
        })
      {
        environmentPopup.selectItem(at: selectedIndex)
      }
      environmentChanged()
    }
  }

  @objc private func environmentChanged() {
    updateSettings(scope: state.approval?.scope.label ?? "Not yet approved")
  }

  @objc private func initialCWDChanged() {
    updateCWDSourceLabel()
    updateSettings(scope: state.approval?.scope.label ?? "Not yet approved")
  }

  func controlTextDidChange(_ notification: Notification) {
    guard notification.object as AnyObject? === cwdField else { return }
    initialCWDChanged()
  }

  private func updateCWDSourceLabel() {
    cwdSourceLabel.stringValue = InitialCWDSource.label(
      value: cwdField.stringValue, clientSuggestion: clientSuggestedCWD)
  }

  private func environmentRevisionID() -> String? {
    guard environmentPopup.indexOfSelectedItem >= 0,
      environmentPopup.indexOfSelectedItem < environments.count
    else { return nil }
    return string(
      dictionary(environments[environmentPopup.indexOfSelectedItem]["environment"] as Any),
      "current_revision_id")
  }

  private func updateSettings(scope: String) {
    let variables: String
    if environmentPopup.indexOfSelectedItem >= 0
      && environmentPopup.indexOfSelectedItem < environments.count
    {
      variables = dictionaries(
        environments[environmentPopup.indexOfSelectedItem]["variables"] as Any
      )
      .map {
        "\(string($0, "name"))\(($0["secret_backed"] as? Bool) == true ? " (Keychain)" : " (literal)")"
      }.joined(separator: ", ")
    } else {
      variables = "none"
    }
    settings.stringValue =
      "version=\(state.selectedVersionID ?? "none") · environment-revision=\(environmentRevisionID() ?? "none") · variables=\(variables) · host=local-development-host · shell=/bin/bash --noprofile --norc -i (\(shellVersion)) · initial-cwd=\(cwdField.stringValue) · cwd-source=\(InitialCWDSource.label(value: cwdField.stringValue, clientSuggestion: clientSuggestedCWD).lowercased()) · current-cwd=\(currentCWD) · timeout=none · approval=\(scope)"
  }

  private func prepareAndApprove(_ scope: ApprovalScope) {
    guard let versionID = state.selectedVersionID, let environmentID = environmentRevisionID()
    else {
      status.stringValue = "Select a version and environment first"
      return
    }
    let snapshot = ApprovalSnapshot(
      versionID: versionID, environmentRevisionID: environmentID, initialCWD: cwdField.stringValue,
      shell: "/bin/bash --noprofile --norc -i", scope: scope)
    state.recordApproval(snapshot)
    state.startRun()
    manual.state = .off
    manual.setAccessibilityValue(state.manualAccessibilityLabel)
    resume.isEnabled = false
    updateSettings(scope: scope.label)
    request([
      "type": "prepare_run", "version_id": versionID, "environment_revision_id": environmentID,
      "initial_cwd": cwdField.stringValue,
    ]) { [weak self] value in
      guard let self else { return }
      let run = dictionary(value)
      activeRunID = string(run, "id")
      selectedHistoryRunID = activeRunID
      activeRunIsLive = true
      currentCWD = cwdField.stringValue
      terminal.feed(
        text: "\r\n--- run \(activeRunID ?? "") prepared; waiting for exact approval ---\r\n")
      var request: [String: Any] = [
        "type": "approve", "run_id": activeRunID!, "operator_id": NSUserName(),
      ]
      switch scope {
      case .one(let id): request["scope"] = ["scope": "one", "step_id": id]
      case .selected(let ids): request["scope"] = ["scope": "selected", "step_ids": ids]
      case .all: request["scope"] = ["scope": "all"]
      }
      self.request(request) { _ in
        self.status.stringValue = "Approved \(scope.label); execution controller owns advancement"
        self.loadRuns()
      }
    }
  }

  @objc private func approveOne() {
    let row = max(0, stepsTable.selectedRow)
    guard row < steps.count else { return }
    prepareAndApprove(.one(string(steps[row], "step_id")))
  }
  @objc private func approveSelected() {
    let ids = stepsTable.selectedRowIndexes.compactMap {
      $0 < steps.count ? string(steps[$0], "step_id") : nil
    }
    guard !ids.isEmpty else {
      status.stringValue = "Select one or more exact steps"
      return
    }
    prepareAndApprove(.selected(ids))
  }
  @objc private func approveAll() { prepareAndApprove(.all(steps.map { string($0, "step_id") })) }

  private func sendIntent(_ action: String) {
    guard let runID = activeRunID else {
      status.stringValue = "No active run"
      return
    }
    request(["type": "intent", "run_id": runID, "action": action]) { [weak self] _ in
      self?.status.stringValue = "Operator intent accepted: \(action)"
    }
  }
  @objc private func skip() { sendIntent("skip") }
  @objc private func continueRun() { sendIntent("continue") }
  @objc private func cancel() { sendIntent("cancel") }
  @objc private func terminate() { sendIntent("terminate") }
  @objc private func forceKill() { sendIntent("force_kill") }
  @objc private func finish() { sendIntent("finish") }
  @objc private func retry() {
    guard let runID = activeRunID, stepsTable.selectedRow >= 0 else { return }
    request([
      "type": "retry", "run_id": runID, "operator_id": NSUserName(),
      "step_id": string(steps[stepsTable.selectedRow], "step_id"),
    ])
  }
  @objc private func restart() {
    guard let approval = state.approval else {
      status.stringValue = "Approve a scope before restarting as a new run"
      return
    }
    prepareAndApprove(approval.scope)
  }

  @objc private func manualChanged() {
    let enabled = manual.state == .on
    state.setManualInput(enabled)
    manual.setAccessibilityValue(state.manualAccessibilityLabel)
    resume.isEnabled = !enabled
    sendIntent(enabled ? "manual_on" : "manual_off")
    status.stringValue = state.manualAccessibilityLabel
  }
  @objc private func resumeAutomation() {
    state.confirmResume()
    resume.isEnabled = false
    sendIntent("resume")
    status.stringValue = state.manualAccessibilityLabel
  }

  private func sendHumanInput(_ bytes: [UInt8]) {
    guard state.acceptsKeyboardOrPaste, let runID = activeRunID else {
      status.stringValue = "Keyboard/paste blocked: manual off-script input is not enabled"
      return
    }
    request([
      "type": "human_input", "run_id": runID, "bytes_base64": Data(bytes).base64EncodedString(),
    ])
  }

  private func poll() {
    guard state.serviceAvailable else { return }
    if Date().timeIntervalSince(lastCatalogRefresh) >= 2 {
      refreshCatalogNow()
    }
    request(["type": "poll", "milliseconds": 0], reportErrors: false)
    request(["type": "live_runs"], reportErrors: false) { [weak self] value in
      self?.state.setLiveRuns(value as? [String] ?? [])
    }
    guard let runID = activeRunID else { return }
    request(["type": "live_output", "run_id": runID], reportErrors: false) { [weak self] value in
      guard let self else { return }
      let batch = dictionary(value)
      if let encoded = batch["bytes_base64"] as? String, let data = Data(base64Encoded: encoded),
        !data.isEmpty
      {
        terminal.feed(byteArray: Array(data)[...])
      }
      if batch["older_bytes_dropped_from_live_view"] as? Bool == true {
        status.stringValue = "Live view bounded: older bytes dropped; capture history retained"
      }
    }
    request(["type": "run_detail", "run_id": runID], reportErrors: false) { [weak self] value in
      self?.renderRunState(dictionary(value))
    }
  }

  private func boundedHistory(_ text: String) -> String {
    let limit = 2 * 1_024 * 1_024
    guard text.utf8.count > limit else { return text }
    let prefix = String(text.prefix(limit))
    return prefix
      + "\n\n[History view bounded at 2 MiB; immutable records remain in local storage.]"
  }

  private func renderRunState(_ detail: [String: Any]) {
    let run = dictionary(detail["run"] as Any)
    let attempts = dictionaries(detail["attempts"] as Any)
    let intervals = dictionaries(detail["manual_intervals"] as Any)
    let lifecycle = string(run, "lifecycle")
    let advancement = string(run, "advancement")
    let capture = string(run, "capture_state")
    let incomplete = capture == "failed" || capture == "incomplete"
    state.setCaptureState(capture, incomplete: incomplete)
    historyLabel.stringValue =
      "run=\(string(run, "id").prefix(8)) state=\(lifecycle)/\(advancement) attempts=\(attempts.count) manual-intervals=\(intervals.count) · \(state.captureLabel)"
    currentCWD = attempts.last.flatMap { $0["cwd_at_start"] as? String } ?? cwdField.stringValue
    shellVersion = string(dictionary(run["settings"] as Any), "shell_version")
    activeRunIsLive = lifecycle != "finished" && lifecycle != "interrupted"
    updateSettings(scope: state.approval?.scope.label ?? "Not yet approved")
  }

  @objc private func addAnnotation() {
    guard let runID = selectedHistoryRunID ?? activeRunID,
      !annotationField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    else { return }
    request([
      "type": "add_annotation", "run_id": runID, "operator_id": NSUserName(),
      "body": annotationField.stringValue,
    ]) { [weak self] _ in
      self?.annotationField.stringValue = ""
      self?.loadHistory()
    }
  }

  private func environmentForm(
    title: String, defaultName: String = "", descriptors: [[String: Any]] = [],
    editing: Bool = false
  ) -> (String, [[String: Any]])? {
    let alert = NSAlert()
    alert.messageText = title
    alert.informativeText =
      editing
      ? "Editing creates one new immutable revision of the complete collection. Current literal values appear as placeholders; Keychain values remain occluded. Enter every replacement value."
      : "Create a named runtime environment containing all variables needed to construct its shell."
    alert.addButton(withTitle: "Save")
    alert.addButton(withTitle: "Cancel")
    let editor = EnvironmentVariablesEditor(
      name: defaultName, descriptors: descriptors, nameEditable: !editing)
    alert.accessoryView = editor.view
    while alert.runModal() == .alertFirstButtonReturn {
      if let message = editor.validationMessage {
        let invalid = NSAlert()
        invalid.alertStyle = .warning
        invalid.messageText = "Environment cannot be saved"
        invalid.informativeText = message
        invalid.runModal()
        continue
      }
      return (
        editor.environmentName.stringValue.trimmingCharacters(in: .whitespacesAndNewlines),
        editor.payload
      )
    }
    return nil
  }

  @objc private func createEnvironment() {
    guard projectPopup.indexOfSelectedItem >= 0,
      let form = environmentForm(title: "New environment")
    else { return }
    let projectID = string(projects[projectPopup.indexOfSelectedItem], "id")
    request([
      "type": "create_environment", "project_id": projectID, "name": form.0, "entries": form.1,
    ]) { [weak self] _ in self?.loadEnvironments(projectID) }
  }
  @objc private func editEnvironment() {
    guard environmentPopup.indexOfSelectedItem >= 0, projectPopup.indexOfSelectedItem >= 0 else {
      return
    }
    let item = environments[environmentPopup.indexOfSelectedItem]
    let environment = dictionary(item["environment"] as Any)
    let environmentID = string(environment, "id")
    let projectID = string(projects[projectPopup.indexOfSelectedItem], "id")
    guard
      let form = environmentForm(
        title: "New environment revision", defaultName: string(environment, "name"),
        descriptors: dictionaries(item["variables"] as Any), editing: true)
    else { return }
    request([
      "type": "edit_environment", "environment_id": environmentID, "entries": form.1,
    ]) { [weak self] _ in
      self?.loadEnvironments(projectID, selecting: environmentID)
    }
  }
  @objc private func duplicateEnvironment() {
    guard environmentPopup.indexOfSelectedItem >= 0 else { return }
    let environment = dictionary(
      environments[environmentPopup.indexOfSelectedItem]["environment"] as Any)
    let alert = NSAlert()
    alert.messageText = "Duplicate environment"
    alert.addButton(withTitle: "Duplicate")
    alert.addButton(withTitle: "Cancel")
    let name = NSTextField(string: string(environment, "name") + " copy")
    name.frame = NSRect(x: 0, y: 0, width: 320, height: 24)
    alert.accessoryView = name
    guard alert.runModal() == .alertFirstButtonReturn else { return }
    request([
      "type": "duplicate_environment", "environment_id": string(environment, "id"),
      "name": name.stringValue,
    ]) { [weak self] _ in
      guard let self, projectPopup.indexOfSelectedItem >= 0 else { return }
      loadEnvironments(string(projects[projectPopup.indexOfSelectedItem], "id"))
    }
  }
  @objc private func deleteEnvironment() {
    guard environmentPopup.indexOfSelectedItem >= 0 else { return }
    let environment = dictionary(
      environments[environmentPopup.indexOfSelectedItem]["environment"] as Any)
    request(["type": "plan_delete_environment", "environment_id": string(environment, "id")]) {
      [weak self] value in
      guard let self else { return }
      let plan = dictionary(value)
      let alert = NSAlert()
      alert.alertStyle = .warning
      alert.messageText = "Delete \(string(environment, "name"))?"
      alert.informativeText =
        "Dependency references: \(plan["reference_count"] ?? 0). Referenced environments will be refused by the service."
      alert.addButton(withTitle: "Delete")
      alert.addButton(withTitle: "Keep")
      guard alert.runModal() == .alertFirstButtonReturn else { return }
      request([
        "type": "confirm_delete_environment",
        "confirmation_token": string(plan, "confirmation_token"),
      ]) { _ in
        guard self.projectPopup.indexOfSelectedItem >= 0 else { return }
        self.loadEnvironments(string(self.projects[self.projectPopup.indexOfSelectedItem], "id"))
      }
    }
  }

  private func setActionControlsEnabled(_ enabled: Bool) {
    for control in window.contentView?.subviewsRecursive.compactMap({ $0 as? NSControl }) ?? [] {
      control.isEnabled = enabled
    }
  }

  func numberOfRows(in tableView: NSTableView) -> Int {
    tableView === versionsTable ? versions.count : steps.count
  }
  func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView?
  {
    let cell = NSTextField(labelWithString: "")
    cell.translatesAutoresizingMaskIntoConstraints = false
    cell.lineBreakMode = .byTruncatingMiddle
    if tableView === versionsTable {
      let version = versions[row]
      let reviewed = version["reviewed"] as? Bool == true
      cell.stringValue =
        "\(reviewed ? "✓" : "●") \(string(version, "created_at"))  \(string(version, "id").prefix(8))"
      cell.setAccessibilityLabel(
        "\(reviewed ? "Reviewed" : "Awaiting review") version \(string(version, "id"))")
    } else {
      let step = steps[row]
      cell.stringValue = "\(row + 1). \(string(step, "step_id"))"
      cell.maximumNumberOfLines = 1
      cell.setAccessibilityLabel("Step \(row + 1), \(string(step, "step_id"))")
    }
    let container = NSView()
    container.addSubview(cell)
    NSLayoutConstraint.activate([
      cell.leadingAnchor.constraint(equalTo: container.leadingAnchor, constant: 6),
      cell.trailingAnchor.constraint(equalTo: container.trailingAnchor, constant: -6),
      cell.centerYAnchor.constraint(equalTo: container.centerYAnchor),
      cell.topAnchor.constraint(greaterThanOrEqualTo: container.topAnchor, constant: 3),
      cell.bottomAnchor.constraint(lessThanOrEqualTo: container.bottomAnchor, constant: -3),
    ])
    return container
  }
  func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
    CompactSelectionRowView()
  }
  func tableViewSelectionDidChange(_ notification: Notification) {
    guard notification.object as? NSTableView === versionsTable else { return }
    loadVersion(versionsTable.selectedRow)
  }

  func send(source: TerminalView, data: ArraySlice<UInt8>) {
    guard let runID = activeRunID else { return }
    request([
      "type": "protocol_reply", "run_id": runID, "bytes_base64": Data(data).base64EncodedString(),
    ])
  }
  func sizeChanged(source: TerminalView, newCols: Int, newRows: Int) {
    guard let runID = activeRunID, newCols > 0, newRows > 0 else { return }
    request(["type": "resize", "run_id": runID, "rows": newRows, "columns": newCols])
  }
  func clipboardCopy(source: TerminalView, content: Data) {
    appClipboard = content
    status.stringValue = "Copied \(content.count) bytes to app-local clipboard"
  }
  func clipboardRead(source: TerminalView) -> Data? { appClipboard }
  func setTerminalTitle(source: TerminalView, title: String) {}
  func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}
  func scrolled(source: TerminalView, position: Double) {}
  func rangeChanged(source: TerminalView, startY: Int, endY: Int) {}

  func windowShouldClose(_ sender: NSWindow) -> Bool {
    let active = activeRunIsLive ? [activeRunID].compactMap { $0 } : []
    let knownLiveRuns = Set(state.liveRunIDs + active)
    if closingAfterEndingRuns || knownLiveRuns.isEmpty {
      settingsWindow?.close()
      bridge.stop()
      return true
    }
    let alert = NSAlert()
    alert.alertStyle = .warning
    alert.messageText = "Runs are still live"
    alert.informativeText =
      "Closing the window does not silently abandon or kill approved work. End all live runs, or keep the operator open."
    alert.addButton(withTitle: "Keep Open")
    alert.addButton(withTitle: "End Runs and Quit")
    guard alert.runModal() == .alertSecondButtonReturn else { return false }
    closingAfterEndingRuns = true
    for runID in knownLiveRuns {
      request(["type": "intent", "run_id": runID, "action": "cancel"])
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [weak self] in
      self?.window.performClose(nil)
    }
    return false
  }
}

extension NSView {
  fileprivate var subviewsRecursive: [NSView] { subviews + subviews.flatMap(\.subviewsRecursive) }
}

let application = NSApplication.shared
let delegate = OperatorApp()
application.delegate = delegate
application.setActivationPolicy(.regular)
application.run()
