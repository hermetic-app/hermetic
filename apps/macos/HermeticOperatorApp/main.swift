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

private final class NavigationNode: NSObject {
  enum Kind { case section, project, session, runbook, run }
  let title: String
  let kind: Kind
  let id: String?
  var children: [NavigationNode]

  init(_ title: String, kind: Kind, id: String? = nil, children: [NavigationNode] = []) {
    self.title = title
    self.kind = kind
    self.id = id
    self.children = children
  }
}

extension NSToolbarItem.Identifier {
  fileprivate static let sidebarToggle = Self("HermeticSidebarToggle")
  fileprivate static let reviewMode = Self("HermeticReviewMode")
  fileprivate static let refreshCatalog = Self("HermeticRefresh")
  fileprivate static let terminalToggle = Self("HermeticTerminalToggle")
  fileprivate static let inspectorToggle = Self("HermeticInspectorToggle")
  fileprivate static let approval = Self("HermeticApproval")
}

private final class CompactSelectionRowView: NSTableRowView {
  override func drawSelection(in dirtyRect: NSRect) {
    guard selectionHighlightStyle != .none else { return }
    let color: NSColor =
      isEmphasized ? .selectedContentBackgroundColor : .unemphasizedSelectedContentBackgroundColor
    color.setFill()
    NSBezierPath(
      roundedRect: bounds.insetBy(dx: 2, dy: 1), xRadius: 1, yRadius: 1
    ).fill()
  }
}

private final class TopAlignedScrollView: NSScrollView {
  override func tile() {
    super.tile()
    guard let documentView else { return }
    let viewportSize = contentSize
    documentView.setFrameSize(
      NSSize(width: viewportSize.width, height: documentView.frame.height))
    documentView.layoutSubtreeIfNeeded()
    documentView.setFrameSize(
      NSSize(
        width: viewportSize.width,
        height: max(viewportSize.height, documentView.fittingSize.height)))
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

  func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
    CompactSelectionRowView()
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
      withTitle: "Hermetic", action: nil, keyEquivalent: "")
    main.setSubmenu(applicationMenu, for: applicationItem)
    applicationMenu.addItem(
      withTitle: "About Hermetic",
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
      withTitle: "Hide Hermetic", action: #selector(NSApplication.hide(_:)),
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
      withTitle: "Quit Hermetic", action: #selector(NSApplication.terminate(_:)),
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
      withTitle: "Reconcile Uncertain Requests…", action: #selector(reconcilePendingEffects),
      keyEquivalent: "")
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
    let sidebar = viewMenu.addItem(
      withTitle: "Toggle Sidebar", action: #selector(toggleSidebar), keyEquivalent: "s")
    sidebar.keyEquivalentModifierMask = [.command, .control]
    let inspector = viewMenu.addItem(
      withTitle: "Toggle Inspector", action: #selector(toggleInspector), keyEquivalent: "i")
    inspector.keyEquivalentModifierMask = [.command, .option]
    let terminal = viewMenu.addItem(
      withTitle: "Toggle Terminal", action: #selector(toggleTerminal), keyEquivalent: "`")
    terminal.keyEquivalentModifierMask = [.control]
    viewMenu.addItem(.separator())
    for reviewMode in ReviewPresentationMode.allCases {
      let item = viewMenu.addItem(
        withTitle: reviewMode.title, action: #selector(selectReviewMode(_:)),
        keyEquivalent: reviewMode.keyEquivalent)
      item.tag = reviewMode.rawValue
    }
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
      withTitle: "Hermetic Help", action: #selector(showHelp), keyEquivalent: "?")
    NSApp.helpMenu = helpMenu
    NSApp.mainMenu = main
  }

  @objc private func newProject() { controller?.createNewProject(nil) }
  @objc private func importRunbook() { controller?.importRunbook() }
  @objc private func exportRun() { controller?.exportResults() }
  @objc private func exportRunbook() { controller?.exportRunbook() }
  @objc private func reconcilePendingEffects() { controller?.reconcilePendingEffects() }
  @objc private func refreshCatalog() { controller?.refreshCatalogNow() }
  @objc private func toggleSidebar() { controller?.toggleSidebar() }
  @objc private func toggleInspector() { controller?.toggleInspector() }
  @objc private func toggleTerminal() { controller?.toggleTerminal() }
  @objc private func selectReviewMode(_ sender: NSMenuItem) {
    controller?.selectReviewMode(sender.tag)
  }
  @objc private func showSettings() { controller?.showSettings() }
  @objc private func showHelp() {
    let alert = NSAlert()
    alert.messageText = "Hermetic Help"
    alert.informativeText =
      "Create a project with File › New Project, then use a paired MCP client to create sessions and submit runbooks. Review and approve immutable versions here before execution."
    alert.runModal()
  }
}

@MainActor
final class OperatorController: NSObject, NSWindowDelegate, NSTableViewDataSource,
  NSTableViewDelegate, NSOutlineViewDataSource, NSOutlineViewDelegate, NSToolbarDelegate,
  NSTextFieldDelegate, NSTabViewDelegate, TerminalViewDelegate
{
  private let bridge = SharedBridgeClient()
  private let window = NSWindow(
    contentRect: NSRect(x: 0, y: 0, width: 1_280, height: 850),
    styleMask: [.titled, .closable, .miniaturizable, .resizable],
    backing: .buffered,
    defer: false)
  private let projectPopup = NSPopUpButton()
  private let sessionPopup = NSPopUpButton()
  private let runbookPopup = NSPopUpButton()
  private let environmentPopup = NSPopUpButton()
  private let privateHome = NSButton(
    checkboxWithTitle: "Use a private HOME for this run", target: nil, action: nil)
  private let toolPathsField = NSTextField(
    string: UserDefaults.standard.string(forKey: "HermeticToolSearchPaths") ?? "")
  private let passthroughField = NSTextField(
    string: UserDefaults.standard.string(forKey: "HermeticHostPassthroughNames") ?? "")
  private let runHistoryPopup = NSPopUpButton()
  private let versionPopup = NSPopUpButton()
  private let markReviewedButton = NSButton(title: "Mark reviewed", target: nil, action: nil)
  private let stepsTable = NSTableView()
  private let projectsOutline = NSOutlineView()
  private let historyOutline = NSOutlineView()
  private let allHistoryOutline = NSOutlineView()
  private let historyTabView = NSTabView()
  private var navigationRoots: [NavigationNode] = []
  private var restoringNavigationSelection = false
  private let reader = NSTextView()
  private let mode = NSSegmentedControl(
    labels: ["Source", "Full diff", "Command diff", "History"], trackingMode: .selectOne,
    target: nil, action: nil)
  private let findings = NSTextField(wrappingLabelWithString: "No version selected")
  private let status = NSTextField(wrappingLabelWithString: "Starting local operator service…")
  private let terminal = TerminalView(frame: .zero)
  private let historicalTranscript = NSTextView()
  private let historicalTranscriptScroll = NSScrollView()
  private let terminalTitleLabel = NSTextField(labelWithString: "Live Terminal")
  private let terminalSizeButton = NSButton(
    image: NSImage(), target: nil, action: nil)
  private var disclosurePreviewWindow: NSWindow?
  private var pendingDisclosureRequest: [String: Any]?
  private var pendingDisclosurePreview: [String: Any]?
  private let manual = NSButton(
    checkboxWithTitle: "Allow manual terminal input", target: nil, action: nil)
  private let resume = NSButton(title: "Continue Automated Run", target: nil, action: nil)
  private let cwdField = NSTextField(string: FileManager.default.currentDirectoryPath)
  private let cwdSourceLabel = NSTextField(labelWithString: "Operator value")
  private let annotationField = NSTextField(string: "")
  private let historyLabel = NSTextField(wrappingLabelWithString: "No run selected")
  private let historyActions = NSStackView()
  private let runStateLabel = NSTextField(wrappingLabelWithString: "No active run")
  private let approvalScopePopup = NSPopUpButton()
  private let approveButton = NSButton(title: "Approve", target: nil, action: nil)
  private let primaryRunAction = NSButton(title: "", target: nil, action: nil)
  private let terminalDiscloseButton = NSButton(title: "Disclose…", target: nil, action: nil)
  private let secondaryRunActions = NSStackView()
  private let moreRunActions = NSPopUpButton()
  private let clientNameField = NSTextField(string: "")
  private let clientPairProjectPopup = NSPopUpButton()
  private let pairedClientPopup = NSPopUpButton()
  private let clientGrantStack = NSStackView()
  private let clientAccessSummary = NSTextField(
    wrappingLabelWithString: "No active client installations are paired.")
  private let saveClientAccessButton = NSButton(
    title: "Save Project Access", target: nil, action: nil)
  private let revokeClientButton = NSButton(title: "Revoke Client…", target: nil, action: nil)
  private let retentionAgeField = NSTextField(string: "")
  private let retentionQuotaField = NSTextField(string: "")
  private let retentionPerRunField = NSTextField(string: "")
  private let retentionFreeSpaceField = NSTextField(string: "")
  private let retentionPressureLabel = NSTextField(
    wrappingLabelWithString: "Loading retention status…")
  private var settingsWindow: NSWindow?
  private var activeMcpClients: [[String: Any]] = []
  private var state = OperatorViewState()
  private var projects: [[String: Any]] = []
  private var sessions: [[String: Any]] = []
  private var runbooks: [[String: Any]] = []
  private var versions: [[String: Any]] = []
  private var environments: [[String: Any]] = []
  private var runs: [[String: Any]] = []
  private var sessionRuns: [[String: Any]] = []
  private var steps: [[String: Any]] = []
  private var selectedVersion: [String: Any] = [:]
  private var comparison: [String: Any] = [:]
  private var activeRunID: String?
  private var terminalDisplayedRunID: String?
  private var showingHistoricalTranscript = false
  private var selectedHistoryRunID: String?
  private var activeRunIsLive = false
  private var observationInFlight = false
  private var manualIntentInFlight = false
  private var terminalAutoRevealState = TerminalAutoRevealState()
  private var clientSuggestedCWD: String?
  private var timer: Timer?
  private var appClipboard: Data?
  private var closingAfterEndingRuns = false
  private var endingRunsBeforeClose = false
  private var mcpSocketPath = ""
  private var mcpExecutablePath = ""
  private var lastCatalogRefresh = Date.distantPast
  private let workspaceSplitController = NSSplitViewController()
  private let reviewSplitController = NSSplitViewController()
  private let inspectorSplitController = NSSplitViewController()
  private let navigationSplitController = NSSplitViewController()
  private var sidebarItem: NSSplitViewItem?
  private var inspectorItem: NSSplitViewItem?
  private var terminalItem: NSSplitViewItem?
  private var terminalPaneMode =
    TerminalPaneMode(
      rawValue: UserDefaults.standard.string(forKey: "HermeticTerminalPaneMode") ?? "")
    ?? .compact
  private var currentPrimaryRunAction: RunAction?
  private var secondaryRunActionByTag: [Int: RunAction] = [:]
  private var overflowRunActions: [RunAction] = []

  private func environmentRoot(support: URL) -> URL {
    if let override = ProcessInfo.processInfo.environment["HERMETIC_OPERATOR_RUNTIME_ROOT"] {
      return URL(fileURLWithPath: override, isDirectory: true)
    }
    return support.appendingPathComponent("Hermetic", isDirectory: true)
  }

  func start() {
    buildWindow()
    let manager = FileManager.default
    let support =
      (try? manager.url(
        for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
      )) ?? URL(fileURLWithPath: NSTemporaryDirectory())
    let root = environmentRoot(support: support)
    try? manager.createDirectory(at: root, withIntermediateDirectories: true)
    let environment = ProcessInfo.processInfo.environment
    let bundledHelpers = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers")
    let bundledBridge = bundledHelpers.appendingPathComponent("operator-bridge").path
    let developmentBridge = URL(fileURLWithPath: manager.currentDirectoryPath)
      .appendingPathComponent("target/debug/operator-bridge").path
    let executable =
      environment["HERMETIC_OPERATOR_BRIDGE"]
      ?? (manager.isExecutableFile(atPath: bundledBridge) ? bundledBridge : developmentBridge)
    mcpSocketPath =
      root.appendingPathComponent("agent-service.sock").path
    let bundledMcp = bundledHelpers.appendingPathComponent("hermetic-mcp").path
    mcpExecutablePath =
      environment["HERMETIC_MCP_EXECUTABLE"]
      ?? (manager.isExecutableFile(atPath: bundledMcp)
        ? bundledMcp
        : URL(fileURLWithPath: manager.currentDirectoryPath)
          .appendingPathComponent("target/debug/hermetic-mcp").path)
    bridge.onTermination = { [weak self] message in
      self?.state.setServiceAvailable(false)
      self?.status.stringValue = message
      self?.setActionControlsEnabled(false)
    }
    do {
      try bridge.start(
        executable: executable, runtimeRoot: root.path,
        fakeSecrets: environment["HERMETIC_OPERATOR_FAKE_SECRETS"] == "1")
      request(["type": "bootstrap_demo"]) { [weak self] _ in
        self?.loadProjects()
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
    window.title = "Hermetic"
    window.delegate = self
    window.setFrameAutosaveName("HermeticOperatorWindow")
    window.minSize = NSSize(
      width: OperatorLayoutContract.minimumWindowWidth,
      height: OperatorLayoutContract.minimumWindowHeight)
    if window.frame.width < window.minSize.width || window.frame.height < window.minSize.height {
      var repairedFrame = window.frame
      let savedTopEdge = repairedFrame.maxY
      repairedFrame.size.width = max(repairedFrame.width, window.minSize.width)
      repairedFrame.size.height = max(repairedFrame.height, window.minSize.height)
      repairedFrame.origin.y = savedTopEdge - repairedFrame.height
      window.setFrame(repairedFrame, display: false)
    }

    projectPopup.target = self
    projectPopup.action = #selector(projectChanged)
    sessionPopup.target = self
    sessionPopup.action = #selector(sessionChanged)
    runbookPopup.target = self
    runbookPopup.action = #selector(runbookChanged)
    let outer = workspaceSplitController
    outer.splitView.isVertical = true
    outer.splitView.dividerStyle = .thin
    outer.splitView.autosaveName = OperatorLayoutContract.workspaceAutosaveName
    let sidebar = NSSplitViewItem(sidebarWithViewController: viewController(sidebarPane()))
    sidebar.minimumThickness = 190
    sidebar.maximumThickness = 320
    sidebar.canCollapse = true
    sidebarItem = sidebar
    outer.addSplitViewItem(sidebar)

    let detail = reviewSplitController
    detail.splitView.isVertical = false
    detail.splitView.dividerStyle = .thin
    detail.splitView.autosaveName = OperatorLayoutContract.reviewTerminalAutosaveName
    let reviewItem = NSSplitViewItem(viewController: viewController(readerPane()))
    reviewItem.minimumThickness = terminalReviewMinimumHeight
    detail.addSplitViewItem(reviewItem)

    terminal.terminalDelegate = self
    terminal.inputSender.replaceDelivery { [weak self] bytes in
      Task { @MainActor in self?.sendHumanInput(Array(bytes)) }
    }
    terminal.setAccessibilityLabel("Masked live terminal output")
    terminal.translatesAutoresizingMaskIntoConstraints = false
    historicalTranscript.isEditable = false
    historicalTranscript.isSelectable = true
    historicalTranscript.isRichText = false
    historicalTranscript.frame = NSRect(x: 0, y: 0, width: 800, height: 400)
    historicalTranscript.minSize = NSSize(width: 0, height: 0)
    historicalTranscript.maxSize = NSSize(
      width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
    historicalTranscript.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
    historicalTranscript.backgroundColor = .black
    historicalTranscript.textColor = .white
    historicalTranscript.textContainerInset = NSSize(width: 8, height: 8)
    historicalTranscript.isVerticallyResizable = true
    historicalTranscript.isHorizontallyResizable = false
    historicalTranscript.autoresizingMask = [.width]
    historicalTranscript.textContainer?.widthTracksTextView = true
    historicalTranscript.setAccessibilityLabel("Read-only masked historical terminal transcript")
    historicalTranscriptScroll.hasVerticalScroller = true
    historicalTranscriptScroll.drawsBackground = true
    historicalTranscriptScroll.backgroundColor = .black
    historicalTranscriptScroll.documentView = historicalTranscript
    historicalTranscriptScroll.isHidden = true
    historicalTranscriptScroll.translatesAutoresizingMaskIntoConstraints = false
    let terminalSurface = NSView()
    terminalSurface.addSubview(terminal)
    terminalSurface.addSubview(historicalTranscriptScroll)
    NSLayoutConstraint.activate([
      terminal.leadingAnchor.constraint(equalTo: terminalSurface.leadingAnchor),
      terminal.trailingAnchor.constraint(equalTo: terminalSurface.trailingAnchor),
      terminal.topAnchor.constraint(equalTo: terminalSurface.topAnchor),
      terminal.bottomAnchor.constraint(equalTo: terminalSurface.bottomAnchor),
      historicalTranscriptScroll.leadingAnchor.constraint(equalTo: terminalSurface.leadingAnchor),
      historicalTranscriptScroll.trailingAnchor.constraint(equalTo: terminalSurface.trailingAnchor),
      historicalTranscriptScroll.topAnchor.constraint(equalTo: terminalSurface.topAnchor),
      historicalTranscriptScroll.bottomAnchor.constraint(equalTo: terminalSurface.bottomAnchor),
    ])
    terminalSizeButton.target = self
    terminalSizeButton.action = #selector(toggleTerminalSize)
    terminalSizeButton.bezelStyle = .texturedRounded
    terminalSizeButton.controlSize = .small
    updateTerminalSizeButton()
    let terminalBody = NSStackView(views: [terminalSurface, buildManualRunToolbar()])
    terminalBody.orientation = .vertical
    terminalBody.spacing = 4
    terminalSurface.setContentHuggingPriority(.defaultLow, for: .vertical)
    terminalSurface.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
    let terminalContainer = labeledPane(
      title: "Live Terminal", content: terminalBody, titleAccessory: terminalSizeButton,
      headingField: terminalTitleLabel)
    let terminalSplitItem = NSSplitViewItem(viewController: viewController(terminalContainer))
    terminalSplitItem.minimumThickness = terminalCompactMinimumHeight
    terminalSplitItem.canCollapse = true
    terminalItem = terminalSplitItem
    detail.addSplitViewItem(terminalSplitItem)
    NotificationCenter.default.addObserver(
      self, selector: #selector(terminalSplitDidResize(_:)),
      name: NSSplitView.didResizeSubviewsNotification, object: detail.splitView)
    terminalSplitItem.isCollapsed = true
    let detailItem = NSSplitViewItem(viewController: detail)
    detailItem.minimumThickness = 430
    outer.addSplitViewItem(detailItem)

    let inspector = NSSplitViewItem(inspectorWithViewController: viewController(buildInspector()))
    inspector.minimumThickness = 280
    inspector.maximumThickness = 390
    inspector.canCollapse = true
    inspectorItem = inspector
    outer.addSplitViewItem(inspector)

    status.drawsBackground = false
    status.font = .systemFont(
      ofSize: CGFloat(OperatorLayoutContract.statusFontSize), weight: .medium)
    status.textColor = .secondaryLabelColor
    status.setAccessibilityLabel("Operator status")
    outer.view.translatesAutoresizingMaskIntoConstraints = false
    status.translatesAutoresizingMaskIntoConstraints = false
    status.setContentHuggingPriority(.required, for: .vertical)
    status.setContentCompressionResistancePriority(.required, for: .vertical)
    let statusBar = NSView()
    statusBar.translatesAutoresizingMaskIntoConstraints = false
    statusBar.addSubview(status)
    let contentView = NSView()
    window.contentView = contentView
    contentView.addSubview(outer.view)
    contentView.addSubview(statusBar)
    NSLayoutConstraint.activate([
      outer.view.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
      outer.view.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
      outer.view.topAnchor.constraint(equalTo: contentView.topAnchor),
      outer.view.bottomAnchor.constraint(equalTo: statusBar.topAnchor),
      statusBar.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
      statusBar.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
      statusBar.bottomAnchor.constraint(equalTo: contentView.bottomAnchor),
      status.leadingAnchor.constraint(
        equalTo: statusBar.leadingAnchor,
        constant: CGFloat(OperatorLayoutContract.statusHorizontalPadding)),
      status.trailingAnchor.constraint(
        equalTo: statusBar.trailingAnchor,
        constant: -CGFloat(OperatorLayoutContract.statusHorizontalPadding)),
      status.topAnchor.constraint(
        greaterThanOrEqualTo: statusBar.topAnchor,
        constant: CGFloat(OperatorLayoutContract.statusVerticalPadding)),
      status.bottomAnchor.constraint(
        lessThanOrEqualTo: statusBar.bottomAnchor,
        constant: -CGFloat(OperatorLayoutContract.statusVerticalPadding)),
      status.centerYAnchor.constraint(equalTo: statusBar.centerYAnchor),
      statusBar.heightAnchor.constraint(
        equalTo: status.heightAnchor,
        constant: CGFloat(2 * OperatorLayoutContract.statusVerticalPadding)),
    ])
    configureToolbar()
    window.center()
    window.makeKeyAndOrderFront(nil)
    DispatchQueue.main.async { [weak self] in
      if self?.activeRunID == nil { self?.terminalItem?.isCollapsed = true }
    }
  }

  private func viewController(_ view: NSView) -> NSViewController {
    let controller = NSViewController()
    controller.view = view
    return controller
  }

  private func labeledPane(
    title: String, content: NSView, titleAccessory: NSView? = nil, titleFontSize: CGFloat = 12,
    headingField: NSTextField? = nil
  ) -> NSView {
    let heading = headingField ?? NSTextField(labelWithString: title)
    heading.stringValue = title
    heading.font = .systemFont(ofSize: titleFontSize, weight: .semibold)
    heading.textColor = .secondaryLabelColor
    let titleView: NSView
    if let titleAccessory {
      let titleRow = NSView()
      heading.translatesAutoresizingMaskIntoConstraints = false
      titleAccessory.translatesAutoresizingMaskIntoConstraints = false
      titleRow.addSubview(heading)
      titleRow.addSubview(titleAccessory)
      NSLayoutConstraint.activate([
        titleRow.heightAnchor.constraint(equalToConstant: 22),
        heading.centerXAnchor.constraint(equalTo: titleRow.centerXAnchor),
        heading.centerYAnchor.constraint(equalTo: titleRow.centerYAnchor),
        heading.leadingAnchor.constraint(greaterThanOrEqualTo: titleRow.leadingAnchor),
        heading.trailingAnchor.constraint(
          lessThanOrEqualTo: titleAccessory.leadingAnchor, constant: -8),
        titleAccessory.trailingAnchor.constraint(equalTo: titleRow.trailingAnchor),
        titleAccessory.centerYAnchor.constraint(equalTo: titleRow.centerYAnchor),
      ])
      titleView = titleRow
    } else {
      titleView = heading
    }
    titleView.setContentHuggingPriority(.required, for: .vertical)
    titleView.setContentCompressionResistancePriority(.required, for: .vertical)
    content.setContentHuggingPriority(.defaultLow, for: .vertical)
    content.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
    let stack = NSStackView(views: [titleView, content])
    stack.orientation = .vertical
    stack.spacing = 5
    stack.edgeInsets = NSEdgeInsets(top: 8, left: 8, bottom: 8, right: 8)
    return stack
  }

  private func sidebarPane() -> NSView {
    let splitController = navigationSplitController
    splitController.splitView.isVertical = false
    splitController.splitView.dividerStyle = .thin
    splitController.splitView.autosaveName = OperatorLayoutContract.navigationAutosaveName
    let projectsItem = NSSplitViewItem(
      viewController: viewController(navigationSection(title: "Projects", outline: projectsOutline))
    )
    projectsItem.minimumThickness = 180
    projectsItem.preferredThicknessFraction = 0.55
    splitController.addSplitViewItem(projectsItem)
    let historyItem = NSSplitViewItem(viewController: viewController(historyNavigationSection()))
    historyItem.minimumThickness = 150
    historyItem.preferredThicknessFraction = 0.45
    splitController.addSplitViewItem(historyItem)
    return splitController.view
  }

  private func navigationSection(title: String, outline: NSOutlineView) -> NSView {
    let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("navigation"))
    outline.addTableColumn(column)
    outline.outlineTableColumn = column
    outline.headerView = nil
    outline.delegate = self
    outline.dataSource = self
    outline.style = .sourceList
    outline.setAccessibilityLabel("\(title) navigation")
    let scroll = NSScrollView()
    scroll.hasVerticalScroller = true
    scroll.documentView = outline
    return labeledPane(title: title, content: scroll, titleFontSize: 13)
  }

  private func historyNavigationSection() -> NSView {
    historyTabView.delegate = self
    historyTabView.tabViewType = .topTabsBezelBorder
    for (title, outline) in [
      ("Session History", historyOutline), ("All History", allHistoryOutline),
    ] {
      let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("navigation-\(title)"))
      outline.addTableColumn(column)
      outline.outlineTableColumn = column
      outline.headerView = nil
      outline.delegate = self
      outline.dataSource = self
      outline.style = .sourceList
      outline.setAccessibilityLabel("\(title) navigation")
      let scroll = NSScrollView()
      scroll.hasVerticalScroller = true
      scroll.documentView = outline
      let item = NSTabViewItem(identifier: title)
      item.label = title
      item.view = scroll
      historyTabView.addTabViewItem(item)
    }
    historyTabView.selectTabViewItem(at: 0)
    return labeledPane(title: "Run History", content: historyTabView, titleFontSize: 13)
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

    findings.drawsBackground = false
    findings.isBezeled = false
    findings.isEditable = false
    findings.isSelectable = true
    findings.alignment = .right
    findings.setAccessibilityLabel("Runbook parser findings")
    findings.translatesAutoresizingMaskIntoConstraints = false
    scroll.translatesAutoresizingMaskIntoConstraints = false
    let sourceView = NSView()
    sourceView.addSubview(scroll)
    sourceView.addSubview(findings, positioned: .above, relativeTo: scroll)
    NSLayoutConstraint.activate([
      scroll.leadingAnchor.constraint(equalTo: sourceView.leadingAnchor),
      scroll.trailingAnchor.constraint(equalTo: sourceView.trailingAnchor),
      scroll.topAnchor.constraint(equalTo: sourceView.topAnchor),
      scroll.bottomAnchor.constraint(equalTo: sourceView.bottomAnchor),
      findings.widthAnchor.constraint(
        equalTo: sourceView.widthAnchor,
        multiplier: OperatorLayoutContract.findingsOverlayWidthFraction),
      findings.trailingAnchor.constraint(
        equalTo: sourceView.trailingAnchor,
        constant: -CGFloat(OperatorLayoutContract.findingsOverlayTrailingInset)),
      findings.bottomAnchor.constraint(equalTo: sourceView.bottomAnchor, constant: -8),
      findings.topAnchor.constraint(greaterThanOrEqualTo: sourceView.topAnchor, constant: 8),
    ])

    markReviewedButton.target = self
    markReviewedButton.action = #selector(markReviewed)
    markReviewedButton.bezelStyle = .rounded
    markReviewedButton.keyEquivalent = "r"
    markReviewedButton.keyEquivalentModifierMask = [.command, .shift]
    markReviewedButton.isEnabled = false
    versionPopup.target = self
    versionPopup.action = #selector(versionChanged)
    versionPopup.setAccessibilityLabel("Immutable runbook version")
    versionPopup.widthAnchor.constraint(greaterThanOrEqualToConstant: 250).isActive = true
    let reviewState = NSStackView(views: [versionPopup, markReviewedButton])
    reviewState.alignment = .centerY
    annotationField.placeholderString = "Add an operator note"
    annotationField.setAccessibilityLabel("Run history annotation")
    historyActions.addArrangedSubview(historyLabel)
    historyActions.addArrangedSubview(annotationField)
    historyActions.addArrangedSubview(button("Add Note", #selector(addAnnotation)))
    historyActions.addArrangedSubview(button("Disclose…", #selector(discloseResults)))
    historyActions.addArrangedSubview(button("Clean Up Run…", #selector(cleanUpSelectedRun)))
    historyActions.spacing = 6
    historyActions.isHidden = true
    historyLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    let stack = NSStackView(views: [reviewState, historyActions, sourceView])
    stack.orientation = .vertical
    stack.spacing = 5
    stack.translatesAutoresizingMaskIntoConstraints = false
    sourceView.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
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
    scroll.widthAnchor.constraint(greaterThanOrEqualToConstant: 225).isActive = true
    return scroll
  }

  private func buildInspector() -> NSView {
    environmentPopup.target = self
    environmentPopup.action = #selector(environmentChanged)
    cwdField.setAccessibilityLabel("Initial working directory")
    cwdField.delegate = self
    cwdField.target = self
    cwdField.action = #selector(initialCWDChanged)
    cwdSourceLabel.textColor = .secondaryLabelColor
    cwdSourceLabel.setAccessibilityLabel("Initial working directory source")

    approvalScopePopup.addItems(withTitles: ["Selected step", "Selected steps", "Whole runbook"])
    approvalScopePopup.target = self
    approvalScopePopup.action = #selector(approvalScopeChanged)
    approvalScopePopup.setAccessibilityLabel("Approval scope")
    approveButton.target = self
    approveButton.action = #selector(approveConfiguredScope)
    approveButton.bezelStyle = .rounded
    approveButton.setAccessibilityLabel("Approve exact selected scope")

    let stepsPane = tablePane(stepsTable, title: "Exact executable steps")
    stepsPane.heightAnchor.constraint(greaterThanOrEqualToConstant: 180).isActive = true
    let environmentRow = NSStackView(views: [label("Environment"), environmentPopup])
    environmentRow.spacing = 6
    let cwdStack = NSStackView(views: [
      label("Initial Working Directory"), cwdField, cwdSourceLabel,
    ])
    cwdStack.orientation = .vertical
    cwdStack.alignment = .leading
    cwdStack.spacing = 4
    cwdField.widthAnchor.constraint(greaterThanOrEqualToConstant: 250).isActive = true
    let approvalRow = NSStackView(views: [approvalScopePopup, approveButton])
    approvalRow.spacing = 6
    let stepSection = inspectorSection(title: "Step", views: [stepsPane, approvalRow])
    let environmentSection = inspectorSection(
      title: "Environment",
      views: [
        environmentRow, button("Manage Environments…", #selector(manageEnvironments)), privateHome,
        cwdStack,
      ])
    let splitController = inspectorSplitController
    splitController.splitView.isVertical = false
    splitController.splitView.dividerStyle = .thin
    splitController.splitView.autosaveName = OperatorLayoutContract.inspectorAutosaveName
    let sections: [(view: NSView, minimum: CGFloat, fraction: CGFloat)] = [
      (stepSection, 180, 0.48),
      (environmentSection, 210, 0.52),
    ]
    for section in sections {
      let item = NSSplitViewItem(viewController: viewController(section.view))
      item.minimumThickness = section.minimum
      item.preferredThicknessFraction = section.fraction
      splitController.addSplitViewItem(item)
    }
    return splitController.view
  }

  private func buildManualRunToolbar() -> NSView {
    manual.target = self
    manual.action = #selector(manualChanged)
    manual.setAccessibilityLabel("Allow manual terminal input, off script")
    manual.controlSize = .small
    resume.target = self
    resume.action = #selector(resumeAutomation)
    resume.isEnabled = false
    resume.controlSize = .small
    primaryRunAction.target = self
    primaryRunAction.action = #selector(performPrimaryRunAction)
    primaryRunAction.bezelStyle = .rounded
    primaryRunAction.controlSize = .small
    primaryRunAction.isHidden = true
    terminalDiscloseButton.target = self
    terminalDiscloseButton.action = #selector(discloseDisplayedRun)
    terminalDiscloseButton.bezelStyle = .rounded
    terminalDiscloseButton.controlSize = .small
    terminalDiscloseButton.isHidden = true
    secondaryRunActions.orientation = .horizontal
    secondaryRunActions.spacing = 6
    moreRunActions.pullsDown = true
    moreRunActions.addItem(withTitle: "More")
    moreRunActions.target = self
    moreRunActions.action = #selector(performMoreRunAction)
    moreRunActions.controlSize = .small
    moreRunActions.isHidden = true
    runStateLabel.font = .systemFont(ofSize: 11, weight: .medium)
    runStateLabel.alignment = .right
    runStateLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)

    let runActions = NSStackView(views: [
      primaryRunAction, terminalDiscloseButton, secondaryRunActions, moreRunActions,
    ])
    runActions.spacing = 8
    runActions.alignment = .centerY
    let headerSpacer = NSView()
    headerSpacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
    headerSpacer.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    let header = NSStackView(views: [manual, headerSpacer, runStateLabel])
    header.orientation = .horizontal
    header.alignment = .centerY
    header.spacing = 30
    let controlsSpacer = NSView()
    controlsSpacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
    controlsSpacer.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    let controls = NSStackView(views: [runActions, controlsSpacer, resume])
    controls.orientation = .horizontal
    controls.alignment = .centerY
    controls.spacing = 16

    let stack = NSStackView(views: [header, controls])
    stack.orientation = .vertical
    stack.alignment = .leading
    stack.spacing = 8
    stack.translatesAutoresizingMaskIntoConstraints = false
    let background = NSVisualEffectView()
    background.material = .headerView
    background.blendingMode = .withinWindow
    background.state = .active
    background.addSubview(stack)
    NSLayoutConstraint.activate([
      background.heightAnchor.constraint(greaterThanOrEqualToConstant: 62),
      stack.leadingAnchor.constraint(equalTo: background.leadingAnchor, constant: 8),
      stack.trailingAnchor.constraint(equalTo: background.trailingAnchor, constant: -8),
      stack.topAnchor.constraint(equalTo: background.topAnchor, constant: 5),
      stack.bottomAnchor.constraint(equalTo: background.bottomAnchor, constant: -5),
      header.widthAnchor.constraint(equalTo: stack.widthAnchor),
      controls.widthAnchor.constraint(equalTo: stack.widthAnchor),
    ])
    return background
  }

  private func showHistoricalTranscript(
    runID: String, text: String, disclosureAvailable: Bool
  ) {
    showingHistoricalTranscript = true
    terminalDisplayedRunID = runID
    terminal.isHidden = true
    historicalTranscriptScroll.isHidden = false
    historicalTranscript.string = text
    historicalTranscript.scrollToBeginningOfDocument(nil)
    terminalTitleLabel.stringValue =
      "Historical Transcript — \(OperatorDisplayFormat.identifier(runID).prefix(8))"
    manual.isEnabled = false
    resume.isEnabled = false
    primaryRunAction.isHidden = true
    for view in secondaryRunActions.arrangedSubviews {
      secondaryRunActions.removeArrangedSubview(view)
      view.removeFromSuperview()
    }
    moreRunActions.isHidden = true
    terminalDiscloseButton.isHidden = !disclosureAvailable
    terminalDiscloseButton.isEnabled = disclosureAvailable
    runStateLabel.stringValue = "Read-only retained transcript"
    runStateLabel.textColor = .secondaryLabelColor
    showTerminalRestoringSize()
  }

  private func showLiveTerminal() {
    showingHistoricalTranscript = false
    terminalDisplayedRunID = activeRunID
    historicalTranscriptScroll.isHidden = true
    terminal.isHidden = false
    terminalTitleLabel.stringValue =
      activeRunID.map {
        "Live Terminal — \(OperatorDisplayFormat.identifier($0).prefix(8))"
      } ?? "Live Terminal"
    manual.isEnabled = false  // Enable only after the selected run snapshot arrives.
  }

  private func inspectorSection(title: String, views: [NSView]) -> NSView {
    let heading = NSTextField(labelWithString: title)
    heading.font = .systemFont(ofSize: 13, weight: .semibold)
    heading.textColor = .secondaryLabelColor
    let stack = NSStackView()
    stack.orientation = .vertical
    stack.setViews([heading] + views, in: .top)
    stack.alignment = .leading
    stack.spacing = 9
    stack.edgeInsets = NSEdgeInsets(top: 10, left: 10, bottom: 10, right: 10)
    let scroll = TopAlignedScrollView()
    scroll.hasVerticalScroller = true
    scroll.documentView = stack
    return scroll
  }

  private func button(_ title: String, _ action: Selector) -> NSButton {
    let value = NSButton(title: title, target: self, action: action)
    value.bezelStyle = .rounded
    return value
  }
  private func label(_ text: String) -> NSTextField { NSTextField(labelWithString: text) }

  private func configureToolbar() {
    let toolbar = NSToolbar(identifier: "HermeticOperatorToolbar")
    toolbar.delegate = self
    toolbar.displayMode = .iconOnly
    toolbar.allowsUserCustomization = true
    toolbar.autosavesConfiguration = true
    window.toolbarStyle = .unified
    window.toolbar = toolbar
  }

  func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
    [
      .sidebarToggle, .reviewMode, .refreshCatalog, .flexibleSpace, .terminalToggle,
      .inspectorToggle,
    ]
  }

  func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
    [
      .sidebarToggle, .reviewMode, .flexibleSpace, .refreshCatalog, .terminalToggle,
      .inspectorToggle,
    ]
  }

  func toolbar(
    _ toolbar: NSToolbar, itemForItemIdentifier identifier: NSToolbarItem.Identifier,
    willBeInsertedIntoToolbar flag: Bool
  ) -> NSToolbarItem? {
    let item = NSToolbarItem(itemIdentifier: identifier)
    switch identifier {
    case .sidebarToggle:
      item.label = "Sidebar"
      item.image = NSImage(systemSymbolName: "sidebar.left", accessibilityDescription: "Sidebar")
      item.target = self
      item.action = #selector(toggleSidebar)
    case .reviewMode:
      item.label = "Review Mode"
      item.view = mode
      mode.widthAnchor.constraint(greaterThanOrEqualToConstant: 320).isActive = true
    case .refreshCatalog:
      item.label = "Refresh"
      item.image = NSImage(systemSymbolName: "arrow.clockwise", accessibilityDescription: "Refresh")
      item.target = self
      item.action = #selector(refreshCatalogFromToolbar)
    case .terminalToggle:
      item.label = "Terminal"
      item.image = NSImage(systemSymbolName: "terminal", accessibilityDescription: "Terminal")
      item.target = self
      item.action = #selector(toggleTerminal)
    case .inspectorToggle:
      item.label = "Inspector"
      item.image = NSImage(systemSymbolName: "sidebar.right", accessibilityDescription: "Inspector")
      item.target = self
      item.action = #selector(toggleInspector)
    default: return nil
    }
    return item
  }

  @objc func toggleSidebar() { sidebarItem?.isCollapsed.toggle() }
  @objc func toggleInspector() { inspectorItem?.isCollapsed.toggle() }
  @objc func toggleTerminal() {
    guard let terminalItem else { return }
    if terminalItem.isCollapsed {
      showTerminalRestoringSize()
    } else {
      terminalItem.isCollapsed = true
    }
  }

  @objc private func toggleTerminalSize() {
    terminalPaneMode = terminalPaneMode.toggled
    UserDefaults.standard.set(terminalPaneMode.rawValue, forKey: "HermeticTerminalPaneMode")
    updateTerminalSizeButton()
    showTerminalRestoringSize()
  }

  private var terminalLineHeight: CGFloat {
    ceil(
      (terminal.font.ascender - terminal.font.descender + terminal.font.leading)
        * terminal.lineSpacing)
  }

  private var terminalChromeHeight: CGFloat { 8 + 22 + 5 + 62 + 8 }
  private var reviewChromeHeight: CGFloat { 31 }
  private var terminalCompactMinimumHeight: CGFloat {
    terminalChromeHeight + (4 * terminalLineHeight)
  }
  private var terminalReviewMinimumHeight: CGFloat {
    reviewChromeHeight + (4 * terminalLineHeight)
  }

  private func savedTerminalHeight(for mode: TerminalPaneMode) -> Double? {
    let key =
      mode == .compact ? "HermeticTerminalCompactHeight" : "HermeticTerminalExpandedHeight"
    guard UserDefaults.standard.object(forKey: key) != nil else { return nil }
    return UserDefaults.standard.double(forKey: key)
  }

  private func showTerminalRestoringSize() {
    guard let terminalItem else { return }
    terminalItem.isCollapsed = false
    DispatchQueue.main.async { [weak self] in self?.applyTerminalPaneHeight() }
  }

  private func applyTerminalPaneHeight() {
    let splitView = reviewSplitController.splitView
    splitView.layoutSubtreeIfNeeded()
    let availableHeight = splitView.bounds.height
    guard availableHeight > 0 else { return }
    let targetHeight = TerminalPaneSizing.targetHeight(
      mode: terminalPaneMode, availableHeight: availableHeight, lineHeight: terminalLineHeight,
      terminalChromeHeight: terminalChromeHeight, reviewChromeHeight: reviewChromeHeight,
      dividerThickness: splitView.dividerThickness,
      savedCompactHeight: savedTerminalHeight(for: .compact),
      savedExpandedHeight: savedTerminalHeight(for: .expanded))
    splitView.setPosition(
      availableHeight - splitView.dividerThickness - targetHeight, ofDividerAt: 0)
  }

  private func updateTerminalSizeButton() {
    let actionName = terminalPaneMode == .compact ? "Expand" : "Compact"
    let symbolName =
      terminalPaneMode == .compact
      ? "arrow.up.left.and.arrow.down.right" : "arrow.down.right.and.arrow.up.left"
    terminalSizeButton.image = NSImage(
      systemSymbolName: symbolName, accessibilityDescription: "\(actionName) Live Terminal")
    terminalSizeButton.toolTip = "\(actionName) Live Terminal"
    terminalSizeButton.setAccessibilityLabel("\(actionName) Live Terminal")
  }

  @objc private func terminalSplitDidResize(_ notification: Notification) {
    guard terminalItem?.isCollapsed == false,
      NSApp.currentEvent?.type == .leftMouseDragged,
      let height = terminalItem?.viewController.view.frame.height,
      height > 0
    else { return }
    let key =
      terminalPaneMode == .compact
      ? "HermeticTerminalCompactHeight" : "HermeticTerminalExpandedHeight"
    UserDefaults.standard.set(Double(height), forKey: key)
  }
  func selectReviewMode(_ index: Int) {
    mode.selectedSegment = index
    readerModeChanged()
  }
  @objc private func refreshCatalogFromToolbar() { refreshCatalogNow() }

  @objc private func manageEnvironments() {
    let menu = NSMenu()
    menu.addItem(
      withTitle: "New Environment…", action: #selector(createEnvironment), keyEquivalent: "")
    menu.addItem(withTitle: "Edit Selected…", action: #selector(editEnvironment), keyEquivalent: "")
    menu.addItem(
      withTitle: "Duplicate Selected…", action: #selector(duplicateEnvironment), keyEquivalent: "")
    menu.addItem(.separator())
    menu.addItem(
      withTitle: "Delete Selected…", action: #selector(deleteEnvironment), keyEquivalent: "")
    for item in menu.items { item.target = self }
    menu.popUp(
      positioning: nil, at: window.mouseLocationOutsideOfEventStream,
      in: window.contentView)
  }

  private func rebuildNavigation() {
    var selectedIDs = navigationOutlines.map { outline -> String? in
      guard outline.selectedRow >= 0,
        let node = outline.item(atRow: outline.selectedRow) as? NavigationNode
      else { return nil }
      return node.id
    }
    if let selectedHistoryRunID {
      selectedIDs[1] =
        sessionRuns.contains(where: { string($0, "id") == selectedHistoryRunID })
        ? selectedHistoryRunID : nil
      selectedIDs[2] =
        runs.contains(where: { string($0, "id") == selectedHistoryRunID })
        ? selectedHistoryRunID : nil
    }
    let projectNodes = projects.map { project in
      let projectID = string(project, "id")
      let sessionNodes: [NavigationNode] =
        selectedID(projectPopup, in: projects) == projectID
        ? sessions.map { session in
          let sessionID = string(session, "id")
          let runbookNodes: [NavigationNode] =
            selectedID(sessionPopup, in: sessions) == sessionID
            ? runbooks.map {
              NavigationNode(string($0, "title"), kind: .runbook, id: string($0, "id"))
            } : []
          return NavigationNode(
            string(session, "title"), kind: .session, id: sessionID, children: runbookNodes)
        } : []
      return NavigationNode(
        string(project, "name"), kind: .project, id: projectID, children: sessionNodes)
    }
    let sessionRunNodes = sessionRuns.prefix(12).map {
      NavigationNode(
        "\(OperatorDisplayFormat.identifier(string($0, "id")).prefix(8)) · \(string($0, "lifecycle"))",
        kind: .run,
        id: string($0, "id"))
    }
    let allRunNodes = runs.prefix(12).map {
      NavigationNode(
        "\(OperatorDisplayFormat.identifier(string($0, "id")).prefix(8)) · \(string($0, "lifecycle"))",
        kind: .run,
        id: string($0, "id"))
    }
    navigationRoots = [
      NavigationNode("Projects", kind: .section, children: projectNodes),
      NavigationNode("Session History", kind: .section, children: sessionRunNodes),
      NavigationNode("All History", kind: .section, children: allRunNodes),
    ]
    restoringNavigationSelection = true
    defer { restoringNavigationSelection = false }
    for (index, outline) in navigationOutlines.enumerated() {
      outline.reloadData()
      if let root = navigationRoot(for: outline) {
        for child in root.children { outline.expandItem(child, expandChildren: true) }
        if let selectedID = selectedIDs[index],
          let selectedNode = navigationNode(withID: selectedID, in: root.children)
        {
          let row = outline.row(forItem: selectedNode)
          if row >= 0 { outline.selectRowIndexes([row], byExtendingSelection: false) }
        }
      }
    }
  }

  private func navigationNode(withID id: String, in nodes: [NavigationNode]) -> NavigationNode? {
    for node in nodes {
      if node.id == id { return node }
      if let child = navigationNode(withID: id, in: node.children) { return child }
    }
    return nil
  }

  private var navigationOutlines: [NSOutlineView] {
    [projectsOutline, historyOutline, allHistoryOutline]
  }

  private func navigationRoot(for outline: NSOutlineView) -> NavigationNode? {
    guard let index = navigationOutlines.firstIndex(where: { $0 === outline }),
      navigationRoots.indices.contains(index)
    else { return nil }
    return navigationRoots[index]
  }

  func outlineView(
    _ outlineView: NSOutlineView, numberOfChildrenOfItem item: Any?
  ) -> Int {
    (item as? NavigationNode)?.children.count ?? navigationRoot(for: outlineView)?.children.count
      ?? 0
  }

  func outlineView(_ outlineView: NSOutlineView, child index: Int, ofItem item: Any?) -> Any {
    if let node = item as? NavigationNode { return node.children[index] }
    return navigationRoot(for: outlineView)!.children[index]
  }

  func outlineView(_ outlineView: NSOutlineView, isItemExpandable item: Any) -> Bool {
    guard let node = item as? NavigationNode else { return false }
    return !node.children.isEmpty
  }

  func outlineView(_ outlineView: NSOutlineView, isGroupItem item: Any) -> Bool {
    (item as? NavigationNode)?.kind == .section
  }

  func outlineView(
    _ outlineView: NSOutlineView, viewFor tableColumn: NSTableColumn?, item: Any
  ) -> NSView? {
    guard let node = item as? NavigationNode else { return nil }
    let cell = NSTextField(labelWithString: node.title)
    cell.translatesAutoresizingMaskIntoConstraints = false
    cell.lineBreakMode = .byTruncatingTail
    cell.setAccessibilityLabel(node.title)
    let container = NSView()
    container.addSubview(cell)
    NSLayoutConstraint.activate([
      cell.leadingAnchor.constraint(equalTo: container.leadingAnchor, constant: 4),
      cell.trailingAnchor.constraint(equalTo: container.trailingAnchor, constant: -4),
      cell.centerYAnchor.constraint(equalTo: container.centerYAnchor),
      cell.topAnchor.constraint(greaterThanOrEqualTo: container.topAnchor, constant: 2),
      cell.bottomAnchor.constraint(lessThanOrEqualTo: container.bottomAnchor, constant: -2),
    ])
    return container
  }

  func outlineView(_ outlineView: NSOutlineView, rowViewForItem item: Any) -> NSTableRowView? {
    CompactSelectionRowView()
  }

  func outlineViewSelectionDidChange(_ notification: Notification) {
    guard !restoringNavigationSelection else { return }
    guard let outline = notification.object as? NSOutlineView,
      outline.selectedRow >= 0,
      let node = outline.item(atRow: outline.selectedRow) as? NavigationNode
    else { return }
    for otherOutline in navigationOutlines where otherOutline !== outline {
      otherOutline.deselectAll(nil)
    }
    switch node.kind {
    case .project:
      select(node.id, in: projectPopup, objects: projects)
      projectChanged()
    case .session:
      select(node.id, in: sessionPopup, objects: sessions)
      sessionChanged()
    case .runbook:
      select(node.id, in: runbookPopup, objects: runbooks)
      runbookChanged()
    case .run:
      selectedHistoryRunID = node.id
      updateTerminalForHistorySelection()
      selectReviewMode(3)
    default: break
    }
  }

  func tabView(_ tabView: NSTabView, didSelect tabViewItem: NSTabViewItem?) {
    guard tabView === historyTabView else { return }
    reconcileHistorySelection(with: visibleHistoryRuns)
    rebuildNavigation()
  }

  private var visibleHistoryRuns: [[String: Any]] {
    selectedHistoryTabIndex == 0 ? sessionRuns : runs
  }

  private var selectedHistoryTabIndex: Int {
    guard let selected = historyTabView.selectedTabViewItem else { return 0 }
    return historyTabView.indexOfTabViewItem(selected)
  }

  private func updateTerminalForHistorySelection() {
    guard let runID = selectedHistoryRunID else { return }
    let selectedRun =
      runs.first(where: { string($0, "id") == runID })
      ?? sessionRuns.first(where: { string($0, "id") == runID })
    if let selectedRun, string(selectedRun, "lifecycle") == "active" {
      if activeRunID != runID {
        activeRunID = runID
        activeRunIsLive = true
        state.synchronizeManualInput(enabled: false, resumeRequired: false)
        manual.state = .off
        terminal.feed(byteArray: [0x1B, 0x63][...])  // Reset the previous run's screen.
      }
      showLiveTerminal()
    } else {
      if activeRunID == runID {
        activeRunID = nil
        activeRunIsLive = false
      }
      showHistoricalTranscript(
        runID: runID, text: "Loading retained transcript…", disclosureAvailable: false)
    }
  }

  func showSettings() {
    if settingsWindow == nil { settingsWindow = buildSettingsWindow() }
    refreshClientProjectChoices()
    loadMcpClientSettings()
    loadRetentionPolicy()
    settingsWindow?.center()
    settingsWindow?.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
  }

  private func buildSettingsWindow() -> NSWindow {
    let settingsWindow = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 620, height: 620),
      styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
    settingsWindow.title = "Settings"
    settingsWindow.isReleasedWhenClosed = false
    settingsWindow.minSize = NSSize(width: 620, height: 540)
    settingsWindow.setFrameAutosaveName("HermeticOperatorSettingsWindow")

    let explanation = NSTextField(
      wrappingLabelWithString:
        "Pair each MCP client installation separately. Credentials remain concealed in owner-only files, and each client can access only the projects checked below."
    )
    explanation.textColor = .secondaryLabelColor
    explanation.widthAnchor.constraint(equalToConstant: 540).isActive = true
    let pairHeading = label("Pair a client")
    pairHeading.font = .systemFont(ofSize: 13, weight: .semibold)
    clientNameField.placeholderString = "Client installation name"
    clientNameField.setAccessibilityLabel("MCP client installation name")
    clientPairProjectPopup.setAccessibilityLabel("Initial project access")
    func clientRow(_ title: String, _ control: NSView) -> NSStackView {
      let titleLabel = label(title)
      titleLabel.alignment = .left
      titleLabel.widthAnchor.constraint(equalToConstant: 160).isActive = true
      control.widthAnchor.constraint(equalToConstant: 364).isActive = true
      let row = NSStackView(views: [titleLabel, control])
      row.orientation = .horizontal
      row.alignment = .centerY
      row.spacing = 16
      return row
    }
    let pairingTable = NSStackView(views: [
      clientRow("Installation name", clientNameField),
      clientRow("Initial project", clientPairProjectPopup),
    ])
    pairingTable.orientation = .vertical
    pairingTable.alignment = .leading
    pairingTable.spacing = 10
    let pair = button("Pair Client", #selector(pairMcpClient))
    let separator = NSBox()
    separator.boxType = .separator
    separator.widthAnchor.constraint(equalToConstant: 540).isActive = true
    let accessHeading = label("Manage project access")
    accessHeading.font = .systemFont(ofSize: 13, weight: .semibold)
    clientAccessSummary.textColor = .secondaryLabelColor
    clientAccessSummary.widthAnchor.constraint(equalToConstant: 540).isActive = true
    pairedClientPopup.setAccessibilityLabel("Active paired MCP clients")
    pairedClientPopup.target = self
    pairedClientPopup.action = #selector(pairedClientChanged)
    pairedClientPopup.widthAnchor.constraint(equalToConstant: 540).isActive = true
    clientGrantStack.orientation = .vertical
    clientGrantStack.alignment = .leading
    clientGrantStack.spacing = 6
    clientGrantStack.edgeInsets = NSEdgeInsets(top: 8, left: 8, bottom: 8, right: 8)
    let grantScroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 540, height: 120))
    grantScroll.hasVerticalScroller = true
    grantScroll.borderType = .bezelBorder
    grantScroll.documentView = clientGrantStack
    grantScroll.widthAnchor.constraint(equalToConstant: 540).isActive = true
    grantScroll.heightAnchor.constraint(equalToConstant: 120).isActive = true
    saveClientAccessButton.target = self
    saveClientAccessButton.action = #selector(saveMcpClientAccess)
    revokeClientButton.target = self
    revokeClientButton.action = #selector(revokeMcpClient)
    let clientActions = NSStackView(views: [saveClientAccessButton, revokeClientButton])
    clientActions.spacing = 8
    clientActions.alignment = .centerY

    let clientsStack = NSStackView(views: [
      explanation, pairHeading, pairingTable, pair, separator, accessHeading,
      clientAccessSummary, pairedClientPopup, grantScroll, clientActions,
    ])
    clientsStack.orientation = .vertical
    clientsStack.alignment = .leading
    clientsStack.spacing = 10
    clientsStack.setCustomSpacing(18, after: explanation)
    clientsStack.setCustomSpacing(18, after: pair)
    clientsStack.setCustomSpacing(18, after: separator)
    clientsStack.setCustomSpacing(16, after: pairedClientPopup)
    clientsStack.setCustomSpacing(16, after: grantScroll)
    clientsStack.edgeInsets = NSEdgeInsets(top: 22, left: 24, bottom: 22, right: 24)
    let clientsController = viewController(clientsStack)
    clientsController.title = "Clients"

    let storageText = NSTextField(
      wrappingLabelWithString:
        "Application-wide retention limits warn about storage pressure; Hermetic never deletes automatically. Clean up an individual retained run from its History actions."
    )
    storageText.textColor = .secondaryLabelColor
    retentionPressureLabel.textColor = .secondaryLabelColor
    retentionPressureLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    storageText.widthAnchor.constraint(equalToConstant: 540).isActive = true
    retentionPressureLabel.widthAnchor.constraint(equalToConstant: 540).isActive = true
    retentionAgeField.placeholderString = "Blank disables age warnings"
    retentionAgeField.setAccessibilityLabel("Maximum retention age in days")
    retentionQuotaField.setAccessibilityLabel("Transcript soft quota kilobytes")
    retentionPerRunField.setAccessibilityLabel("Per-run warning kilobytes")
    retentionFreeSpaceField.setAccessibilityLabel("Free-space warning kilobytes")
    let saveRetention = button("Save Retention Policy", #selector(saveRetentionPolicy))
    func retentionRow(_ title: String, _ field: NSTextField) -> NSStackView {
      let titleLabel = label(title)
      titleLabel.alignment = .left
      titleLabel.widthAnchor.constraint(equalToConstant: 210).isActive = true
      let row = NSStackView(views: [titleLabel, field])
      row.orientation = .horizontal
      row.alignment = .centerY
      row.spacing = 16
      return row
    }
    let retentionTable = NSStackView(views: [
      retentionRow("Maximum age in days", retentionAgeField),
      retentionRow("Transcript soft quota (KB)", retentionQuotaField),
      retentionRow("Per-run warning (KB)", retentionPerRunField),
      retentionRow("Free-space warning (KB)", retentionFreeSpaceField),
    ])
    retentionTable.orientation = .vertical
    retentionTable.alignment = .leading
    retentionTable.spacing = 10
    let storageStack = NSStackView(views: [
      storageText, retentionPressureLabel, retentionTable, saveRetention,
    ])
    storageStack.orientation = .vertical
    storageStack.alignment = .leading
    storageStack.spacing = 12
    storageStack.setCustomSpacing(20, after: retentionPressureLabel)
    storageStack.setCustomSpacing(20, after: retentionTable)
    storageStack.edgeInsets = NSEdgeInsets(top: 22, left: 24, bottom: 22, right: 24)
    for field in [
      retentionAgeField, retentionQuotaField, retentionPerRunField, retentionFreeSpaceField,
    ] {
      field.widthAnchor.constraint(equalToConstant: 300).isActive = true
    }
    let storageController = viewController(storageStack)
    storageController.title = "Storage"

    let executionText = NSTextField(
      wrappingLabelWithString:
        "Hermetic uses the macOS account home by default, a private per-run temporary directory, and /bin/bash without startup files. Add absolute tool directories and selected host variable names when required."
    )
    executionText.textColor = .secondaryLabelColor
    executionText.widthAnchor.constraint(equalToConstant: 540).isActive = true
    toolPathsField.placeholderString = "/custom/tools/bin, /another/bin"
    toolPathsField.setAccessibilityLabel("Additional tool search paths")
    passthroughField.placeholderString = "SSH_AUTH_SOCK, KUBECONFIG"
    passthroughField.setAccessibilityLabel("Host variables to pass through")
    let saveExecution = button("Save Execution Context", #selector(saveExecutionContext))
    func executionRow(_ title: String, _ field: NSTextField) -> NSStackView {
      let titleLabel = label(title)
      titleLabel.alignment = .left
      titleLabel.widthAnchor.constraint(equalToConstant: 210).isActive = true
      let row = NSStackView(views: [titleLabel, field])
      row.orientation = .horizontal
      row.alignment = .centerY
      row.spacing = 16
      return row
    }
    let executionTable = NSStackView(views: [
      executionRow("Additional tool search paths", toolPathsField),
      executionRow("Pass through host variables", passthroughField),
    ])
    executionTable.orientation = .vertical
    executionTable.alignment = .leading
    executionTable.spacing = 10
    let executionStack = NSStackView(views: [
      executionText, executionTable, saveExecution,
    ])
    executionStack.orientation = .vertical
    executionStack.alignment = .leading
    executionStack.spacing = 12
    executionStack.setCustomSpacing(20, after: executionText)
    executionStack.setCustomSpacing(20, after: executionTable)
    executionStack.edgeInsets = NSEdgeInsets(top: 22, left: 24, bottom: 22, right: 24)
    toolPathsField.widthAnchor.constraint(equalToConstant: 300).isActive = true
    passthroughField.widthAnchor.constraint(equalToConstant: 300).isActive = true
    let executionController = viewController(executionStack)
    executionController.title = "Execution"

    let tabs = NSTabViewController()
    tabs.tabStyle = .toolbar
    tabs.addChild(clientsController)
    tabs.addChild(storageController)
    tabs.addChild(executionController)
    tabs.tabViewItems[0].image = NSImage(
      systemSymbolName: "person.2", accessibilityDescription: "Clients")
    tabs.tabViewItems[1].image = NSImage(
      systemSymbolName: "externaldrive", accessibilityDescription: "Storage")
    tabs.tabViewItems[2].image = NSImage(
      systemSymbolName: "terminal", accessibilityDescription: "Execution")
    settingsWindow.contentViewController = tabs
    return settingsWindow
  }

  @objc private func saveExecutionContext() {
    UserDefaults.standard.set(toolPathsField.stringValue, forKey: "HermeticToolSearchPaths")
    UserDefaults.standard.set(passthroughField.stringValue, forKey: "HermeticHostPassthroughNames")
    status.stringValue = "Saved execution context for future run preparation"
  }

  private func refreshClientProjectChoices() {
    let selectedProjectID: String? =
      projectPopup.indexOfSelectedItem >= 0 && projectPopup.indexOfSelectedItem < projects.count
      ? string(projects[projectPopup.indexOfSelectedItem], "id") : nil
    clientPairProjectPopup.removeAllItems()
    for project in projects {
      clientPairProjectPopup.addItem(withTitle: string(project, "name"))
    }
    if let selectedProjectID,
      let index = projects.firstIndex(where: { string($0, "id") == selectedProjectID })
    {
      clientPairProjectPopup.selectItem(at: index)
    }
    clientPairProjectPopup.isEnabled = !projects.isEmpty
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

  func reconcilePendingEffects() {
    let summary = bridge.pendingEffectSummary()
    guard summary != "No unresolved AppKit effects." else {
      status.stringValue = summary
      return
    }
    let alert = NSAlert()
    alert.alertStyle = .warning
    alert.messageText = "Reconcile uncertain operator requests"
    alert.informativeText =
      "Inspect the current run and version history before allowing a new effect identity. A request may have acted even if its reply was lost.\n\n\(summary)"
    alert.addButton(withTitle: "Keep Pending")
    alert.addButton(withTitle: "I Inspected; Clear Pending")
    if alert.runModal() == .alertSecondButtonReturn {
      do {
        try bridge.acknowledgePendingAfterInspection()
        status.stringValue =
          "Pending request identities cleared after inspection; refresh durable state"
        loadRuns()
      } catch {
        status.stringValue = error.localizedDescription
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
      rebuildNavigation()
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
    alert.beginSheetModal(for: window) { [weak self] response in
      guard let self, response == .alertFirstButtonReturn else { return }
      let name = nameField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
      guard !name.isEmpty else {
        self.status.stringValue = "Project name cannot be empty"
        return
      }
      self.request(["type": "create_project", "name": name]) { [weak self] value in
        guard let self else { return }
        let project = dictionary(value)
        loadProjects(selecting: string(project, "id"))
        status.stringValue = "Created project “\(string(project, "name"))”"
      }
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
    loadRuns()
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
      reloadVersionPopup(selecting: selectedVersionID)
      let row =
        selectedVersionID.flatMap { id in
          versions.firstIndex(where: { string($0, "id") == id })
        } ?? (versions.isEmpty ? nil : 0)
      if let row {
        versionPopup.selectItem(at: row)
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

  private func reloadVersionPopup(selecting versionID: String? = nil) {
    versionPopup.removeAllItems()
    for version in versions {
      let reviewState = version["reviewed"] as? Bool == true ? "Reviewed" : "Awaiting review"
      versionPopup.addItem(
        withTitle:
          "\(reviewState) · \(string(version, "created_at")) · \(OperatorDisplayFormat.versionID(string(version, "id")).prefix(8))"
      )
    }
    let index =
      versionID.flatMap { id in versions.firstIndex(where: { string($0, "id") == id }) }
      ?? (versions.isEmpty ? nil : 0)
    if let index { versionPopup.selectItem(at: index) }
  }

  @objc private func projectChanged() {
    guard projectPopup.indexOfSelectedItem >= 0, projectPopup.indexOfSelectedItem < projects.count
    else {
      clearProjectDependents()
      return
    }
    let projectID = string(projects[projectPopup.indexOfSelectedItem], "id")
    selectedHistoryRunID = nil
    runs = []
    sessionRuns = []
    runHistoryPopup.removeAllItems()
    rebuildNavigation()
    refreshClientProjectChoices()
    request(["type": "sessions", "project_id": projectID]) { [weak self] value in
      guard let self else { return }
      sessions = dictionaries(value)
      fill(sessionPopup, objects: sessions, nameKey: "title")
      if sessions.isEmpty { clearSessionDependents() } else { sessionChanged() }
      rebuildNavigation()
    }
    loadEnvironments(projectID)
    loadRuns()
  }

  @objc private func sessionChanged() {
    guard sessionPopup.indexOfSelectedItem >= 0, sessionPopup.indexOfSelectedItem < sessions.count
    else {
      clearSessionDependents()
      return
    }
    loadSessionRuns()
    request([
      "type": "runbooks", "session_id": string(sessions[sessionPopup.indexOfSelectedItem], "id"),
    ]) { [weak self] value in
      guard let self else { return }
      runbooks = dictionaries(value)
      fill(runbookPopup, objects: runbooks, nameKey: "title")
      if runbooks.isEmpty { clearRunbookDependents() } else { runbookChanged() }
      rebuildNavigation()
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
      reloadVersionPopup()
      if !versions.isEmpty {
        versionPopup.selectItem(at: 0)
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
    sessionRuns = []
    if selectedHistoryTabIndex == 0 {
      reconcileHistorySelection(with: sessionRuns)
    }
    runbooks = []
    runbookPopup.removeAllItems()
    clearRunbookDependents()
  }

  private func clearRunbookDependents() {
    versions = []
    versionPopup.removeAllItems()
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
    updateMarkReviewedButton()
  }

  private func loadVersion(_ row: Int) {
    guard row >= 0, row < versions.count else { return }
    let id = string(versions[row], "id")
    state.selectVersion(id)
    updateMarkReviewedButton()
    request(["type": "version", "version_id": id]) { [weak self] value in
      guard let self else { return }
      guard state.selectedVersionID == id else { return }
      selectedVersion = dictionary(value)
      clientSuggestedCWD = selectedVersion["suggested_initial_cwd"] as? String
      cwdField.stringValue =
        clientSuggestedCWD ?? FileManager.default.currentDirectoryPath
      updateCWDSourceLabel()
      steps = dictionaries(selectedVersion["steps"] as Any)
      stepsTable.reloadData()
      if !steps.isEmpty { stepsTable.selectRowIndexes([0], byExtendingSelection: false) }
      approvalScopePopup.selectItem(at: 0)
      updateApprovalControls()
      readerModeChanged()
      renderFindings()
      loadComparison()
    }
  }

  @objc private func versionChanged() {
    loadVersion(versionPopup.indexOfSelectedItem)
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
      findings.textColor = .systemGray
      return
    }
    findings.stringValue = items.map {
      "\(string($0, "severity").uppercased()): \(string($0, "message"))"
    }.joined(separator: "\n")
    findings.textColor = .systemRed
  }

  @objc private func readerModeChanged() {
    historyActions.isHidden = mode.selectedSegment != 3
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
    guard let runID = selectedHistoryRunID else {
      historyLabel.stringValue = "No run selected"
      renderPlainReader("No retained run is available.")
      if showingHistoricalTranscript {
        terminalDisplayedRunID = nil
        historicalTranscript.string = "Select a retained run to view its masked transcript."
        terminalTitleLabel.stringValue = "Historical Transcript"
        terminalDiscloseButton.isHidden = true
        terminalDiscloseButton.isEnabled = false
      }
      return
    }
    request(["type": "run_detail", "run_id": runID]) { [weak self] value in
      guard let self, selectedHistoryRunID == runID else { return }
      let detail = dictionary(value)
      let run = dictionary(detail["run"] as Any)
      let attempts = dictionaries(detail["attempts"] as Any)
      let intervals = dictionaries(detail["manual_intervals"] as Any)
      let disclosureAvailable = attempts.contains { $0["ended_at"] is String }
      let capture = string(run, "capture_state")
      let captureIncomplete = capture == "failed" || capture == "incomplete"
      let captureLabel =
        captureIncomplete ? "Capture \(capture), transcript incomplete" : "Capture \(capture)"
      let eventLimitLabel =
        detail["events_truncated"] as? Bool == true
        ? " · event page limit reached" : ""
      historyLabel.stringValue =
        "run=\(OperatorDisplayFormat.identifier(string(run, "id")).prefix(8)) state=\(string(run, "lifecycle"))/\(string(run, "advancement")) attempts=\(attempts.count) manual-intervals=\(intervals.count) · \(captureLabel)\(eventLimitLabel)"
      let displayedDetail = OperatorDisplayFormat.uppercasingSystemIdentifiers(in: detail)
      let data = try? JSONSerialization.data(
        withJSONObject: displayedDetail, options: [.prettyPrinted, .sortedKeys])
      let history = data.flatMap { String(data: $0, encoding: .utf8) } ?? "History unavailable"
      self.renderPlainReader(self.boundedHistory(history))
      self.request(["type": "masked_transcript", "run_id": runID], reportErrors: false) { value in
        guard self.selectedHistoryRunID == runID else { return }
        let encoded = dictionary(value)["bytes_base64"] as? String
        let bytes = encoded.flatMap { Data(base64Encoded: $0) } ?? Data()
        let truncated = dictionary(value)["truncated"] as? Bool == true
        let prefix = truncated ? "[Earlier retained bytes omitted from this bounded view.]\n" : ""
        let transcript = prefix + String(decoding: bytes, as: UTF8.self)
        if runID != self.activeRunID {
          self.showHistoricalTranscript(
            runID: runID,
            text: prefix + HistoricalTranscriptFormat.readable(Array(bytes)),
            disclosureAvailable: disclosureAvailable)
        }
        self.renderPlainReader(
          self.boundedHistory(
            history + "\n\n--- MASKED TRANSCRIPT (best effort exact known values) ---\n"
              + transcript))
      }
    }
  }

  private func loadRuns() {
    guard let projectID = selectedID(projectPopup, in: projects) else {
      selectedHistoryRunID = nil
      runs = []
      sessionRuns = []
      runHistoryPopup.removeAllItems()
      rebuildNavigation()
      return
    }
    request(["type": "runs", "project_id": projectID], reportErrors: false) { [weak self] value in
      guard let self else { return }
      guard selectedID(projectPopup, in: projects) == projectID else { return }
      let previousSelection = selectedHistoryRunID
      let previousLifecycles = Dictionary(
        uniqueKeysWithValues: runs.map { (string($0, "id"), string($0, "lifecycle")) })
      runs = dictionaries(value)
      runHistoryPopup.removeAllItems()
      for run in runs {
        runHistoryPopup.addItem(withTitle: runHistoryTitle(run))
      }
      if selectedHistoryTabIndex == 1 {
        reconcileHistorySelection(with: runs)
      } else if let selectedHistoryRunID,
        let index = runs.firstIndex(where: { string($0, "id") == selectedHistoryRunID })
      {
        runHistoryPopup.selectItem(at: index)
      }
      let selectedLifecycleChanged =
        selectedHistoryRunID.flatMap { id in
          runs.first(where: { string($0, "id") == id }).map {
            previousLifecycles[id] != string($0, "lifecycle")
          }
        } ?? false
      if mode.selectedSegment == 3
        && (previousSelection != selectedHistoryRunID || selectedLifecycleChanged)
      {
        loadHistory()
      }
      rebuildNavigation()
      loadSessionRuns()
    }
  }

  private func loadSessionRuns() {
    guard let projectID = selectedID(projectPopup, in: projects),
      let sessionID = selectedID(sessionPopup, in: sessions)
    else {
      sessionRuns = []
      if selectedHistoryTabIndex == 0 {
        reconcileHistorySelection(with: sessionRuns)
      }
      rebuildNavigation()
      return
    }
    request(
      [
        "type": "runs", "project_id": projectID, "session_id": sessionID,
      ], reportErrors: false
    ) { [weak self] value in
      guard let self,
        selectedID(projectPopup, in: projects) == projectID,
        selectedID(sessionPopup, in: sessions) == sessionID
      else { return }
      sessionRuns = dictionaries(value)
      if selectedHistoryTabIndex == 0 {
        reconcileHistorySelection(with: sessionRuns)
      }
      rebuildNavigation()
    }
  }

  private func reconcileHistorySelection(with visibleRuns: [[String: Any]]) {
    let previousSelection = selectedHistoryRunID
    if let selectedHistoryRunID,
      visibleRuns.contains(where: { string($0, "id") == selectedHistoryRunID })
    {
      // Preserve the current selection when it remains within the visible history scope.
    } else if previousSelection == nil, let first = visibleRuns.first {
      selectedHistoryRunID = string(first, "id")
    } else {
      selectedHistoryRunID = nil
    }
    if let selectedHistoryRunID,
      let index = runs.firstIndex(where: { string($0, "id") == selectedHistoryRunID })
    {
      runHistoryPopup.selectItem(at: index)
    } else {
      runHistoryPopup.select(nil)
    }
    if previousSelection != selectedHistoryRunID {
      updateTerminalForHistorySelection()
    }
    if mode.selectedSegment == 3, previousSelection != selectedHistoryRunID { loadHistory() }
  }

  private func runHistoryTitle(_ run: [String: Any]) -> String {
    "\(OperatorDisplayFormat.identifier(string(run, "id")).prefix(8)) · \(string(run, "lifecycle")) · version \(OperatorDisplayFormat.versionID(string(run, "version_id")).prefix(8))"
  }

  private func updateCachedRunLifecycle(runID: String, lifecycle: String) {
    guard let index = runs.firstIndex(where: { string($0, "id") == runID }),
      string(runs[index], "lifecycle") != lifecycle
    else { return }
    runs[index]["lifecycle"] = lifecycle
    if let sessionIndex = sessionRuns.firstIndex(where: { string($0, "id") == runID }) {
      sessionRuns[sessionIndex]["lifecycle"] = lifecycle
    }
    if runHistoryPopup.itemArray.indices.contains(index) {
      runHistoryPopup.item(at: index)?.title = runHistoryTitle(runs[index])
    }
    rebuildNavigation()
    if mode.selectedSegment == 3, selectedHistoryRunID == runID { loadHistory() }
  }

  @objc private func historyRunChanged() {
    guard runHistoryPopup.indexOfSelectedItem >= 0,
      runHistoryPopup.indexOfSelectedItem < runs.count
    else { return }
    selectedHistoryRunID = string(runs[runHistoryPopup.indexOfSelectedItem], "id")
    updateTerminalForHistorySelection()
    if mode.selectedSegment == 3 { loadHistory() }
  }

  @objc private func markReviewed() {
    guard let id = state.selectedVersionID else { return }
    request([
      "type": "mark_reviewed", "version_id": id, "operator_id": NSUserName(),
      "expected_version": versionBinding(),
    ]) {
      [weak self] _ in
      guard let self else { return }
      if versionPopup.indexOfSelectedItem >= 0,
        versionPopup.indexOfSelectedItem < versions.count
      {
        versions[versionPopup.indexOfSelectedItem]["reviewed"] = true
      }
      updateMarkReviewedButton()
      status.stringValue = "Immutable version marked reviewed"
      runbookChanged()
    }
  }

  private func updateMarkReviewedButton() {
    let row = versionPopup.indexOfSelectedItem
    let hasSelection = state.selectedVersionID != nil && row >= 0 && row < versions.count
    let reviewed = hasSelection && versions[row]["reviewed"] as? Bool == true
    markReviewedButton.isEnabled = VersionReviewAction.isEnabled(
      serviceAvailable: state.serviceAvailable, hasSelection: hasSelection, reviewed: reviewed)
  }

  @objc private func pairMcpClient() {
    let name = clientNameField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !name.isEmpty else {
      status.stringValue = "Enter a client installation name before pairing"
      return
    }
    let projectIndex = clientPairProjectPopup.indexOfSelectedItem
    guard projectIndex >= 0, projectIndex < projects.count else {
      status.stringValue = "Create a project before pairing an MCP client"
      return
    }
    request([
      "type": "pair_client", "display_name": name,
      "project_ids": [string(projects[projectIndex], "id")],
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
      result.beginSheetModal(for: settingsWindow ?? window) { [weak self] _ in
        self?.settingsWindow?.makeKeyAndOrderFront(nil)
      }
      clientNameField.stringValue = ""
      status.stringValue =
        "Paired MCP client; credential remains concealed in its owner-only file"
      loadMcpClientSettings()
    }
  }

  private func loadMcpClientSettings(selecting clientID: String? = nil) {
    request(["type": "clients"]) { [weak self] value in
      guard let self else { return }
      let previousID =
        clientID
        ?? {
          let index = pairedClientPopup.indexOfSelectedItem
          guard index >= 0, index < activeMcpClients.count else { return nil }
          return string(activeMcpClients[index], "id")
        }()
      activeMcpClients = dictionaries(value).filter { $0["revoked"] as? Bool != true }
      pairedClientPopup.removeAllItems()
      for client in activeMcpClients {
        let grants = (client["project_ids"] as? [String] ?? []).count
        pairedClientPopup.addItem(
          withTitle:
            "\(string(client, "display_name")) · \(OperatorDisplayFormat.identifier(string(client, "id")).prefix(8)) · \(grants) project grant(s)"
        )
      }
      if let previousID,
        let index = activeMcpClients.firstIndex(where: { string($0, "id") == previousID })
      {
        pairedClientPopup.selectItem(at: index)
      }
      pairedClientChanged()
    }
  }

  @objc private func pairedClientChanged() {
    while let view = clientGrantStack.arrangedSubviews.first {
      clientGrantStack.removeArrangedSubview(view)
      view.removeFromSuperview()
    }
    let selectedIndex = pairedClientPopup.indexOfSelectedItem
    guard selectedIndex >= 0, selectedIndex < activeMcpClients.count else {
      clientAccessSummary.stringValue = "No active client installations are paired."
      pairedClientPopup.isEnabled = false
      saveClientAccessButton.isEnabled = false
      revokeClientButton.isEnabled = false
      let empty = label("Pair a client above to manage its project access.")
      empty.textColor = .secondaryLabelColor
      clientGrantStack.addArrangedSubview(empty)
      clientGrantStack.frame = NSRect(x: 0, y: 0, width: 520, height: 100)
      return
    }
    let client = activeMcpClients[selectedIndex]
    let existing = Set(client["project_ids"] as? [String] ?? [])
    clientAccessSummary.stringValue =
      "Checked projects are available to future MCP requests from this client. Changes do not affect live runs or retract information already received."
    pairedClientPopup.isEnabled = true
    saveClientAccessButton.isEnabled = true
    revokeClientButton.isEnabled = true
    for (index, project) in projects.enumerated() {
      let checkbox = NSButton(
        checkboxWithTitle: string(project, "name"), target: nil, action: nil)
      checkbox.tag = index
      checkbox.state = existing.contains(string(project, "id")) ? .on : .off
      checkbox.setAccessibilityLabel("Grant access to project \(string(project, "name"))")
      clientGrantStack.addArrangedSubview(checkbox)
    }
    clientGrantStack.frame = NSRect(
      x: 0, y: 0, width: 520, height: max(100, CGFloat(projects.count * 28 + 16)))
  }

  @objc private func saveMcpClientAccess() {
    let selectedIndex = pairedClientPopup.indexOfSelectedItem
    guard selectedIndex >= 0, selectedIndex < activeMcpClients.count else { return }
    let projectIDs = clientGrantStack.arrangedSubviews.compactMap { view -> String? in
      guard let checkbox = view as? NSButton, checkbox.state == .on,
        checkbox.tag >= 0, checkbox.tag < projects.count
      else { return nil }
      return string(projects[checkbox.tag], "id")
    }
    let clientID = string(activeMcpClients[selectedIndex], "id")
    request([
      "type": "update_client_grants", "client_id": clientID,
      "project_ids": projectIDs,
    ]) { [weak self] _ in
      guard let self else { return }
      status.stringValue =
        "Updated MCP project access to \(projectIDs.count) project(s); live runs were not affected"
      loadMcpClientSettings(selecting: clientID)
    }
  }

  @objc private func revokeMcpClient() {
    let selectedIndex = pairedClientPopup.indexOfSelectedItem
    guard selectedIndex >= 0, selectedIndex < activeMcpClients.count else { return }
    let client = activeMcpClients[selectedIndex]
    let alert = NSAlert()
    alert.alertStyle = .warning
    alert.messageText = "Revoke \(string(client, "display_name"))?"
    alert.informativeText =
      "Future requests from this installation will be rejected and its local credential file will be removed. Live runs and information already received are unaffected."
    alert.addButton(withTitle: "Revoke Client")
    alert.addButton(withTitle: "Keep Client")
    alert.beginSheetModal(for: settingsWindow ?? window) { [weak self] response in
      guard let self else { return }
      settingsWindow?.makeKeyAndOrderFront(nil)
      guard response == .alertFirstButtonReturn else { return }
      self.request(["type": "revoke_client", "client_id": string(client, "id")]) { [weak self] _ in
        guard let self else { return }
        status.stringValue = "MCP client revoked; live runs were not affected"
        loadMcpClientSettings()
      }
    }
  }

  @objc private func discloseResults() {
    guard let runID = selectedHistoryRunID ?? activeRunID else {
      status.stringValue = "Select a retained run before releasing results"
      return
    }
    beginDisclosure(for: runID)
  }

  @objc private func discloseDisplayedRun() {
    guard let runID = terminalDisplayedRunID else {
      status.stringValue = "No terminal run is available to disclose"
      return
    }
    beginDisclosure(for: runID)
  }

  private func beginDisclosure(for runID: String) {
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
        scopePopup.selectItem(at: attempts.count)
        scopePopup.setAccessibilityLabel("Disclosure attempt or bundle scope")
        let clientLabel = self.label("Client")
        let attemptLabel = self.label("Attempt")
        clientLabel.widthAnchor.constraint(equalToConstant: 60).isActive = true
        attemptLabel.widthAnchor.constraint(equalToConstant: 60).isActive = true
        clientPopup.widthAnchor.constraint(equalToConstant: 420).isActive = true
        scopePopup.widthAnchor.constraint(equalToConstant: 420).isActive = true
        let clientRow = NSStackView(views: [clientLabel, clientPopup])
        clientRow.spacing = 8
        clientRow.alignment = .centerY
        let attemptRow = NSStackView(views: [attemptLabel, scopePopup])
        attemptRow.spacing = 8
        attemptRow.alignment = .centerY
        let stack = NSStackView(views: [clientRow, attemptRow])
        stack.orientation = .vertical
        stack.spacing = 8
        stack.edgeInsets = NSEdgeInsets(top: 12, left: 0, bottom: 12, right: 0)
        stack.frame = NSRect(x: 0, y: 0, width: 500, height: 82)
        alert.accessoryView = stack
        alert.beginSheetModal(for: self.window) { [weak self] response in
          guard let self else { return }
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
            let exact =
              data.flatMap { String(data: $0, encoding: .utf8) } ?? "Preview unavailable"
            self.presentDisclosurePreview(
              exact, preview: preview, disclosureRequest: disclosureRequest)
          }
        }
      }
    }
  }

  private func presentDisclosurePreview(
    _ exact: String, preview: [String: Any], disclosureRequest: [String: Any]
  ) {
    pendingDisclosurePreview = preview
    pendingDisclosureRequest = disclosureRequest

    let previewWindow = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 780, height: 560),
      styleMask: [.titled, .resizable], backing: .buffered, defer: false)
    previewWindow.title = "Disclosure Preview"
    previewWindow.minSize = NSSize(width: 560, height: 360)
    disclosurePreviewWindow = previewWindow

    let heading = NSTextField(
      wrappingLabelWithString:
        "Release exactly this content to " + string(preview, "destination_display_name") + "?")
    heading.font = .systemFont(ofSize: 15, weight: .semibold)
    let detail = NSTextField(
      wrappingLabelWithString:
        "Snapshot SHA-256: " + string(preview, "payload_sha256"))
    detail.textColor = .secondaryLabelColor

    let editor = NSTextView(frame: NSRect(x: 0, y: 0, width: 740, height: 410))
    editor.isEditable = false
    editor.isSelectable = true
    editor.isRichText = false
    editor.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
    editor.string = exact
    editor.isVerticallyResizable = true
    editor.isHorizontallyResizable = true
    editor.autoresizingMask = [.width]
    editor.textContainer?.containerSize = NSSize(
      width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
    editor.textContainer?.widthTracksTextView = false
    editor.setAccessibilityLabel("Exact sanitized disclosure preview")
    let scroll = NSScrollView()
    scroll.hasVerticalScroller = true
    scroll.hasHorizontalScroller = true
    scroll.autohidesScrollers = true
    scroll.borderType = .bezelBorder
    scroll.documentView = editor

    let keep = button("Keep Withheld", #selector(keepDisclosureWithheld))
    keep.keyEquivalent = "\u{1b}"
    let release = button("Release Snapshot", #selector(releaseDisclosurePreview))
    release.keyEquivalent = "\r"
    let actions = NSStackView(views: [keep, release])
    actions.spacing = 8

    let content = NSView()
    for view in [heading, detail, scroll, actions] {
      view.translatesAutoresizingMaskIntoConstraints = false
      content.addSubview(view)
    }
    NSLayoutConstraint.activate([
      heading.topAnchor.constraint(equalTo: content.topAnchor, constant: 20),
      heading.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 20),
      heading.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -20),
      detail.topAnchor.constraint(equalTo: heading.bottomAnchor, constant: 8),
      detail.leadingAnchor.constraint(equalTo: heading.leadingAnchor),
      detail.trailingAnchor.constraint(equalTo: heading.trailingAnchor),
      scroll.topAnchor.constraint(equalTo: detail.bottomAnchor, constant: 14),
      scroll.leadingAnchor.constraint(equalTo: heading.leadingAnchor),
      scroll.trailingAnchor.constraint(equalTo: heading.trailingAnchor),
      actions.topAnchor.constraint(equalTo: scroll.bottomAnchor, constant: 14),
      actions.trailingAnchor.constraint(equalTo: heading.trailingAnchor),
      actions.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: -18),
      scroll.heightAnchor.constraint(greaterThanOrEqualToConstant: 220),
    ])
    previewWindow.contentView = content
    window.beginSheet(previewWindow)
  }

  @objc private func keepDisclosureWithheld() {
    guard let previewWindow = disclosurePreviewWindow else { return }
    window.endSheet(previewWindow)
    disclosurePreviewWindow = nil
    pendingDisclosureRequest = nil
    pendingDisclosurePreview = nil
  }

  @objc private func releaseDisclosurePreview() {
    guard let previewWindow = disclosurePreviewWindow,
      let disclosureRequest = pendingDisclosureRequest,
      let preview = pendingDisclosurePreview
    else { return }
    window.endSheet(previewWindow)
    disclosurePreviewWindow = nil
    pendingDisclosureRequest = nil
    pendingDisclosurePreview = nil
    request([
      "type": "release_disclosure", "request": disclosureRequest,
      "preview_digest": string(preview, "preview_digest"),
    ]) { [weak self] releasedValue in
      guard let self else { return }
      let released = dictionary(releasedValue)
      let disclosureID = string(released, "id")
      status.stringValue =
        "Released fixed " + string(released, "kind") + " snapshot "
        + OperatorDisplayFormat.identifier(disclosureID)
      let completion = NSAlert()
      completion.messageText = "Snapshot released to the paired client"
      completion.informativeText =
        "Disclosure ID:\n" + disclosureID
        + "\n\nThe paired client can now discover this snapshot through MCP."
      completion.addButton(withTitle: "Copy Disclosure ID")
      completion.addButton(withTitle: "Done")
      completion.beginSheetModal(for: window) { response in
        guard response == .alertFirstButtonReturn else { return }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(disclosureID, forType: .string)
        self.status.stringValue = "Copied complete disclosure ID " + disclosureID
      }
    }
  }

  private func beginDisclosureManagementSheet(
    _ alert: NSAlert,
    completion: @escaping (NSApplication.ModalResponse) -> Void = { _ in }
  ) {
    var escapeMonitor: Any?
    escapeMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) {
      [weak self, weak alert] event in
      guard event.keyCode == 53, let self, let alert,
        alert.window.sheetParent === self.window
      else { return event }
      self.window.endSheet(alert.window, returnCode: .alertFirstButtonReturn)
      return nil
    }
    alert.beginSheetModal(for: window) { response in
      if let escapeMonitor { NSEvent.removeMonitor(escapeMonitor) }
      completion(response)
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
        let done = alert.addButton(withTitle: "Done")
        done.keyEquivalent = "\r"
        alert.window.defaultButtonCell = done.cell as? NSButtonCell
        self.beginDisclosureManagementSheet(alert)
        return
      }
      alert.informativeText =
        "Revocation denies later fetches but cannot retract content already received."
      let done = alert.addButton(withTitle: "Done")
      done.keyEquivalent = "\r"
      alert.addButton(withTitle: "Revoke Selected")
      alert.window.defaultButtonCell = done.cell as? NSButtonCell
      let popup = NSPopUpButton()
      for disclosure in available {
        popup.addItem(
          withTitle:
            string(disclosure, "kind") + " · "
            + OperatorDisplayFormat.identifier(string(disclosure, "id")) + " · "
            + String(describing: disclosure["payload_bytes"] ?? 0) + " bytes")
      }
      popup.selectItem(at: 0)
      popup.setAccessibilityLabel("Released result snapshots")
      popup.widthAnchor.constraint(equalToConstant: 500).isActive = true
      let popupContainer = NSStackView(views: [popup])
      popupContainer.orientation = .vertical
      popupContainer.edgeInsets = NSEdgeInsets(top: 10, left: 0, bottom: 10, right: 0)
      popupContainer.frame = NSRect(x: 0, y: 0, width: 500, height: 46)
      alert.accessoryView = popupContainer
      self.beginDisclosureManagementSheet(alert) { [weak self] response in
        guard let self, response == .alertSecondButtonReturn else { return }
        let selectedIndex = popup.indexOfSelectedItem
        guard selectedIndex >= 0, selectedIndex < available.count else {
          self.status.stringValue = "Select a released snapshot before revoking it"
          return
        }
        self.request([
          "type": "revoke_disclosure",
          "disclosure_id": string(available[selectedIndex], "id"),
        ]) { _ in self.status.stringValue = "Disclosure revoked for future retrieval" }
      }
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
      alert.beginSheetModal(for: self.window) { [weak self] response in
        guard let self, response == .alertFirstButtonReturn else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue =
          "hermetic-run-" + String(OperatorDisplayFormat.identifier(runID).prefix(8)) + ".md"
        panel.canCreateDirectories = true
        panel.beginSheetModal(for: self.window) { [weak self] response in
          guard let self, response == .OK, let url = panel.url else { return }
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
      alert.beginSheetModal(for: self.window) { [weak self] response in
        guard let self, response == .alertFirstButtonReturn else { return }
        let panel = NSSavePanel()
        let runbookTitle = self.runbookPopup.titleOfSelectedItem ?? "runbook"
        let safeTitle = runbookTitle.replacingOccurrences(of: "/", with: "-")
        panel.nameFieldStringValue = safeTitle + ".md"
        panel.canCreateDirectories = true
        panel.beginSheetModal(for: self.window) { [weak self] response in
          guard let self, response == .OK, let url = panel.url else { return }
          self.request([
            "type": "write_runbook_export", "version_id": versionID, "path": url.path,
            "preview_sha256": string(preview, "sha256"),
          ]) { written in
            self.status.stringValue =
              "Wrote runbook export (" + String(describing: written) + " bytes) to "
              + url.lastPathComponent
          }
        }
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
    panel.beginSheetModal(for: window) { [weak self] response in
      guard let self, response == .OK, let url = panel.url else { return }
      let content: String
      do {
        content = try String(contentsOf: url, encoding: .utf8)
      } catch {
        self.status.stringValue = "Could not read import: \(error.localizedDescription)"
        return
      }
      self.request([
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
  }

  private func loadRetentionPolicy() {
    request(["type": "retention_settings"]) { [weak self] settingsValue in
      guard let self else { return }
      let current = dictionary(settingsValue)
      retentionAgeField.stringValue =
        (current["maximum_age_days"] as? NSNumber)?.stringValue ?? ""
      func kilobytes(_ key: String) -> String {
        let bytes = (current[key] as? NSNumber)?.uint64Value ?? 0
        return String(bytes / 1_024 + (bytes % 1_024 == 0 ? 0 : 1))
      }
      retentionQuotaField.stringValue = kilobytes("transcript_soft_limit_bytes")
      retentionPerRunField.stringValue = kilobytes("per_run_warning_bytes")
      retentionFreeSpaceField.stringValue = kilobytes("free_space_warning_bytes")
      request(["type": "retention_pressure"]) { [weak self] pressureValue in
        guard let self else { return }
        let pressure = dictionary(pressureValue)
        let cleanupRequired = (pressure["cleanup_required"] as? Bool) ?? false
        let transcriptBytes = (pressure["transcript_bytes"] as? NSNumber)?.uint64Value ?? 0
        let transcriptKilobytes = Double(transcriptBytes) / 1_024
        retentionPressureLabel.stringValue =
          String(
            format: "Stored size: %.1f KB\n\nCleanup required: %@", transcriptKilobytes,
            cleanupRequired ? "Yes" : "No")
      }
    }
  }

  @objc private func saveRetentionPolicy() {
    let ageText = retentionAgeField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
    let sizeFields = [
      (retentionQuotaField, "transcript soft quota", "transcript_soft_limit_bytes"),
      (retentionPerRunField, "per-run warning", "per_run_warning_bytes"),
      (retentionFreeSpaceField, "free-space warning", "free_space_warning_bytes"),
    ]
    guard ageText.isEmpty || (UInt64(ageText) ?? 0) > 0 else {
      status.stringValue = "Maximum retention age must be blank or a positive whole number"
      return
    }
    var byteValues: [String: UInt64] = [:]
    for (field, name, key) in sizeFields {
      let text = field.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
      guard let kilobytes = UInt64(text), kilobytes > 0 else {
        status.stringValue = "The \(name) must be a positive whole number of kilobytes"
        return
      }
      let (bytes, overflow) = kilobytes.multipliedReportingOverflow(by: 1_024)
      guard !overflow else {
        status.stringValue = "The \(name) is too large"
        return
      }
      byteValues[key] = bytes
    }
    let updated: [String: Any] = [
      "maximum_age_days": ageText.isEmpty ? NSNull() : UInt64(ageText)!,
      "transcript_soft_limit_bytes": byteValues["transcript_soft_limit_bytes"]!,
      "per_run_warning_bytes": byteValues["per_run_warning_bytes"]!,
      "free_space_warning_bytes": byteValues["free_space_warning_bytes"]!,
    ]
    request(["type": "update_retention_settings", "settings": updated]) { [weak self] _ in
      guard let self else { return }
      status.stringValue = "Saved application-wide retention policy"
      loadRetentionPolicy()
    }
  }

  @objc func cleanUpSelectedRun() {
    guard let runID = selectedHistoryRunID ?? activeRunID else {
      status.stringValue = "Select a retained run before planning cleanup"
      return
    }
    let alert = NSAlert()
    alert.messageText = "Clean up selected run"
    alert.informativeText =
      "Choose what to remove from this run. Hermetic will preview the exact protected dependencies and estimated effect before deletion."
    alert.addButton(withTitle: "Preview Cleanup")
    alert.addButton(withTitle: "Cancel")
    let mode = NSPopUpButton()
    mode.addItems(withTitles: ["Output only", "Full run record"])
    mode.setAccessibilityLabel("Cleanup deletion mode")
    let snapshots = NSButton(
      checkboxWithTitle: "Delete disclosed snapshot content", target: nil, action: nil)
    snapshots.setAccessibilityLabel("Delete disclosed snapshot content")
    let modeLabel = label("Mode")
    let snapshotIndent = NSView()
    modeLabel.widthAnchor.constraint(equalToConstant: 60).isActive = true
    snapshotIndent.widthAnchor.constraint(equalToConstant: 60).isActive = true
    mode.widthAnchor.constraint(equalToConstant: 420).isActive = true
    snapshots.widthAnchor.constraint(equalToConstant: 420).isActive = true
    let modeRow = NSStackView(views: [modeLabel, mode])
    modeRow.spacing = 8
    modeRow.alignment = .centerY
    let snapshotRow = NSStackView(views: [snapshotIndent, snapshots])
    snapshotRow.spacing = 8
    snapshotRow.alignment = .centerY
    let stack = NSStackView(views: [modeRow, snapshotRow])
    stack.orientation = .vertical
    stack.spacing = 8
    stack.edgeInsets = NSEdgeInsets(top: 12, left: 0, bottom: 12, right: 0)
    stack.frame = NSRect(x: 0, y: 0, width: 500, height: 82)
    alert.accessoryView = stack
    alert.beginSheetModal(for: window) { [weak self] response in
      guard let self, response == .alertFirstButtonReturn else { return }
      let item: [String: Any] = [
        "run_id": runID,
        "mode": mode.indexOfSelectedItem == 0 ? "output_only" : "full_record",
        "delete_disclosures": snapshots.state == .on,
      ]
      self.previewCleanup(["items": [item]])
    }
  }

  private func previewCleanup(_ cleanupRequest: [String: Any]) {
    request(["type": "plan_cleanup", "request": cleanupRequest]) { [weak self] planValue in
      guard let self else { return }
      let plan = dictionary(planValue)
      let itemPreview = dictionaries(plan["items"] as Any).first ?? [:]
      let confirmation = NSAlert()
      confirmation.alertStyle = .warning
      confirmation.messageText = "Confirm this exact cleanup plan?"
      confirmation.informativeText =
        "Review the exact cleanup scope and protected dependencies before confirming deletion."
      @MainActor func summaryRow(_ title: String, _ value: String) -> NSStackView {
        let titleLabel = label(title)
        titleLabel.textColor = .secondaryLabelColor
        titleLabel.widthAnchor.constraint(equalToConstant: 180).isActive = true
        let valueLabel = label(value)
        valueLabel.widthAnchor.constraint(equalToConstant: 420).isActive = true
        let row = NSStackView(views: [titleLabel, valueLabel])
        row.orientation = .horizontal
        row.alignment = .firstBaseline
        row.spacing = 12
        return row
      }
      let rawMode = string(itemPreview, "mode")
      let displayMode = rawMode == "output_only" ? "Output only" : "Full run record"
      let activeProtected = (itemPreview["active_protected"] as? Bool) ?? false
      let versionPreserved = (itemPreview["version_preserved"] as? Bool) ?? true
      let estimatedBytes = (plan["estimated_reclaimable_bytes"] as? NSNumber)?.int64Value ?? 0
      let estimatedSize = ByteCountFormatter.string(
        fromByteCount: estimatedBytes, countStyle: .file)
      let digestValue = NSTextField(wrappingLabelWithString: string(plan, "plan_digest"))
      digestValue.isSelectable = true
      digestValue.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
      digestValue.lineBreakMode = .byCharWrapping
      digestValue.widthAnchor.constraint(equalToConstant: 420).isActive = true
      let digestTitle = label("Plan digest")
      digestTitle.textColor = .secondaryLabelColor
      digestTitle.widthAnchor.constraint(equalToConstant: 180).isActive = true
      let digestRow = NSStackView(views: [digestTitle, digestValue])
      digestRow.orientation = .horizontal
      digestRow.alignment = .top
      digestRow.spacing = 12
      let caveat = NSTextField(
        wrappingLabelWithString:
          "Deletion is not secure physical erasure and cannot erase backups. External Keychain entries are never deleted."
      )
      caveat.textColor = .secondaryLabelColor
      caveat.widthAnchor.constraint(equalToConstant: 612).isActive = true
      let summary = NSStackView(views: [
        summaryRow("Cleanup mode", displayMode),
        summaryRow("Active run protected", activeProtected ? "Yes" : "No"),
        summaryRow(
          "Transcript chunks", String(describing: itemPreview["transcript_chunks"] ?? 0)),
        summaryRow(
          "Disclosed snapshots", String(describing: itemPreview["disclosure_count"] ?? 0)),
        summaryRow(
          "Secure references preserved",
          String(describing: itemPreview["secure_reference_count"] ?? 0)),
        summaryRow("Estimated space reclaimed", estimatedSize),
        summaryRow("Runbook version preserved", versionPreserved ? "Yes" : "No"),
        digestRow, caveat,
      ])
      summary.orientation = .vertical
      summary.alignment = .leading
      summary.spacing = 8
      summary.edgeInsets = NSEdgeInsets(top: 14, left: 0, bottom: 14, right: 0)
      summary.setCustomSpacing(16, after: digestRow)
      summary.frame = NSRect(x: 0, y: 0, width: 612, height: 286)
      confirmation.accessoryView = summary
      let confirmButton = confirmation.addButton(withTitle: "Confirm Deletion")
      confirmation.addButton(withTitle: "Keep Everything")
      if activeProtected {
        confirmButton.title = "Active Run Protected"
        confirmButton.isEnabled = false
      }
      confirmation.beginSheetModal(for: window) { [weak self] response in
        guard let self, response == .alertFirstButtonReturn else { return }
        self.request([
          "type": "confirm_cleanup", "request": cleanupRequest,
          "plan_digest": string(plan, "plan_digest"),
        ]) { jobValue in
          let job = dictionary(jobValue)
          self.status.stringValue =
            "Cleanup job "
            + String(OperatorDisplayFormat.identifier(string(job, "id")).prefix(8)) + ": "
            + string(job, "state")
          self.loadRuns()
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
    updateApprovalControls()
  }

  @objc private func initialCWDChanged() {
    updateCWDSourceLabel()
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

  private func versionBinding() -> [String: Any] {
    [
      "source_sha256": string(selectedVersion, "source_sha256"),
      "ordered_steps": steps.map {
        ["step_id": string($0, "step_id"), "execution_sha256": string($0, "execution_sha256")]
      },
    ]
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
    terminalDiscloseButton.isHidden = true
    manual.state = .off
    manual.setAccessibilityValue(state.manualAccessibilityLabel)
    resume.isEnabled = false
    request([
      "type": "prepare_run", "version_id": versionID, "environment_revision_id": environmentID,
      "expected_version": versionBinding(),
      "initial_cwd": cwdField.stringValue,
      "private_home": privateHome.state == .on,
      "tool_search_paths": toolPathsField.stringValue.split(whereSeparator: {
        $0 == "," || $0.isNewline
      }).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty },
      "host_passthrough_names": passthroughField.stringValue.split(whereSeparator: {
        $0 == "," || $0.isNewline
      }).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty },
    ]) { [weak self] value in
      guard let self else { return }
      let run = dictionary(value)
      activeRunID = string(run, "id")
      showLiveTerminal()
      selectedHistoryRunID = activeRunID
      activeRunIsLive = true
      terminal.feed(
        text:
          "\r\n--- run \(activeRunID.map(OperatorDisplayFormat.identifier) ?? "") prepared; waiting for exact approval ---\r\n"
      )
      var request: [String: Any] = [
        "type": "approve", "run_id": activeRunID!, "operator_id": NSUserName(),
        "expected_run_revision": run["revision"] ?? 0,
        "expected_version_id": versionID,
        "expected_settings": run["settings"] ?? [:],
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

  @objc private func approvalScopeChanged() { updateApprovalControls() }

  @objc private func approveConfiguredScope() {
    guard let choice = ApprovalScopeChoice(rawValue: approvalScopePopup.indexOfSelectedItem),
      let scope = choice.scope(
        stepIDs: steps.map { string($0, "step_id") },
        selectedIndexes: stepsTable.selectedRowIndexes)
    else { return }
    if let selectedHistoryRunID,
      let prepared = runs.first(where: {
        string($0, "id") == selectedHistoryRunID
          && string($0, "lifecycle") == "created"
          && string($0, "version_id") == state.selectedVersionID
      })
    {
      approveExistingPreparedRun(prepared, scope: scope)
    } else {
      prepareAndApprove(scope)
    }
  }

  private func approveExistingPreparedRun(_ run: [String: Any], scope: ApprovalScope) {
    let settings = dictionary(run["settings"] as Any)
    let runID = string(run, "id")
    let versionID = string(run, "version_id")
    let alert = NSAlert()
    alert.alertStyle = .warning
    alert.messageText = "Approve an existing prepared run?"
    alert.informativeText =
      "Run \(OperatorDisplayFormat.identifier(runID)) was prepared in another window. Confirm the inspected version, environment, cwd, shell, and scope before approval.\n\nVersion: \(versionID)\nEnvironment: \(string(settings, "environment_revision_id"))\nCwd: \(string(settings, "initial_cwd"))\nShell: \(string(settings, "shell_path")) \((settings["shell_flags"] as? [String] ?? []).joined(separator: " "))\nScope: \(scope.label)"
    alert.addButton(withTitle: "Approve Exact Scope")
    alert.addButton(withTitle: "Cancel")
    guard alert.runModal() == .alertFirstButtonReturn else { return }
    var payload: [String: Any] = [
      "type": "approve", "run_id": runID, "operator_id": NSUserName(),
      "expected_run_revision": run["revision"] ?? 0,
      "expected_version_id": versionID, "expected_settings": settings,
    ]
    switch scope {
    case .one(let id): payload["scope"] = ["scope": "one", "step_id": id]
    case .selected(let ids): payload["scope"] = ["scope": "selected", "step_ids": ids]
    case .all: payload["scope"] = ["scope": "all"]
    }
    request(payload) { [weak self] _ in
      guard let self else { return }
      state.recordApproval(
        ApprovalSnapshot(
          versionID: versionID,
          environmentRevisionID: string(settings, "environment_revision_id"),
          initialCWD: string(settings, "initial_cwd"),
          shell: string(settings, "shell_path") + " "
            + (settings["shell_flags"] as? [String] ?? []).joined(separator: " "),
          scope: scope))
      state.startRun()
      activeRunID = runID
      selectedHistoryRunID = runID
      activeRunIsLive = true
      showLiveTerminal()
      status.stringValue = "Approved prepared run; controller owns advancement"
      loadRuns()
    }
  }

  private func updateApprovalControls() {
    let selectedCount = stepsTable.selectedRowIndexes.count
    let titles = ApprovalScopeChoice.titles(stepCount: steps.count, selectedCount: selectedCount)
    for (index, title) in titles.enumerated() {
      approvalScopePopup.item(at: index)?.title = title
    }
    approveButton.title = "Approve"
    let scopeAvailable =
      ApprovalScopeChoice(rawValue: approvalScopePopup.indexOfSelectedItem)?
      .scope(
        stepIDs: steps.map { string($0, "step_id") },
        selectedIndexes: stepsTable.selectedRowIndexes) != nil
    approveButton.isEnabled =
      state.serviceAvailable && state.selectedVersionID != nil
      && environmentRevisionID() != nil
      && scopeAvailable
  }

  private func sendIntent(_ action: String, onAccepted: (() -> Void)? = nil) {
    guard let runID = activeRunID else {
      status.stringValue = "No active run"
      return
    }
    request(["type": "intent", "run_id": runID, "action": action]) { [weak self] _ in
      self?.status.stringValue = "Operator intent accepted: \(action)"
      onAccepted?()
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

  private func title(for action: RunAction) -> String {
    switch action {
    case .cancelStep: "Cancel Step"
    case .retryStep: "Retry Step"
    case .continueRun: "Continue"
    case .skipStep: "Skip Step"
    case .resumeAutomation: "Continue Automated Run"
    case .finishRun: "Finish Run"
    case .restartRun: "Restart Run"
    case .terminateShell: "Terminate Shell"
    case .forceKill: "Force Kill"
    }
  }

  private func perform(_ action: RunAction) {
    switch action {
    case .cancelStep: cancel()
    case .retryStep: retry()
    case .continueRun: continueRun()
    case .skipStep: skip()
    case .resumeAutomation: resumeAutomation()
    case .finishRun: finish()
    case .restartRun: restart()
    case .terminateShell: terminate()
    case .forceKill: forceKill()
    }
  }

  @objc private func performPrimaryRunAction() {
    guard let action = currentPrimaryRunAction else { return }
    perform(action)
  }

  @objc private func performSecondaryRunAction(_ sender: NSButton) {
    guard let action = secondaryRunActionByTag[sender.tag] else { return }
    perform(action)
  }

  @objc private func performMoreRunAction() {
    let index = moreRunActions.indexOfSelectedItem - 1
    guard index >= 0, index < overflowRunActions.count else { return }
    perform(overflowRunActions[index])
    moreRunActions.selectItem(at: 0)
  }

  private func renderRunActions(_ availability: RunActionAvailability) {
    if showingHistoricalTranscript { return }
    runStateLabel.stringValue = availability.status
    runStateLabel.textColor =
      availability.status.contains("off script") ? .systemOrange : .secondaryLabelColor
    let primaryPresentation = PrimaryRunActionPresentation(
      available: availability.primary, previous: currentPrimaryRunAction,
      manualInput: state.manualInput)
    if let action = primaryPresentation.action {
      primaryRunAction.title = title(for: action)
      currentPrimaryRunAction = action
    } else {
      currentPrimaryRunAction = nil
    }
    primaryRunAction.isHidden = !primaryPresentation.isVisible
    primaryRunAction.isEnabled = primaryPresentation.isEnabled
    terminalDiscloseButton.isHidden = !availability.disclosureAvailable
    terminalDiscloseButton.isEnabled = availability.disclosureAvailable && activeRunID != nil
    for view in secondaryRunActions.arrangedSubviews {
      secondaryRunActions.removeArrangedSubview(view)
      view.removeFromSuperview()
    }
    secondaryRunActionByTag = [:]
    for (index, action) in availability.secondary.enumerated() {
      let control = button(title(for: action), #selector(performSecondaryRunAction(_:)))
      control.controlSize = .small
      control.tag = index
      secondaryRunActionByTag[index] = action
      secondaryRunActions.addArrangedSubview(control)
    }
    moreRunActions.removeAllItems()
    moreRunActions.addItem(withTitle: "More")
    overflowRunActions = availability.overflow
    for action in availability.overflow {
      moreRunActions.addItem(withTitle: title(for: action))
    }
    moreRunActions.isHidden = availability.overflow.isEmpty
  }

  @objc private func manualChanged() {
    let enabled = manual.state == .on
    guard let runID = activeRunID else { return }
    manualIntentInFlight = true
    manual.isEnabled = false
    status.stringValue = enabled ? "Requesting manual input…" : "Disabling manual input…"
    bridge.request([
      "type": "intent", "run_id": runID, "action": enabled ? "manual_on" : "manual_off",
    ]) { [weak self] result in
      guard let self else { return }
      manualIntentInFlight = false
      guard activeRunID == runID else { return }
      switch result {
      case .success:
        status.stringValue =
          enabled ? "Manual input enabled by service" : "Manual input disabled by service"
        bridge.request(["type": "run_snapshot", "run_id": runID]) { [weak self] snapshot in
          guard let self, activeRunID == runID,
            case .success(let value) = snapshot
          else { return }
          renderRunState(dictionary(value))
        }
      case .failure(let error):
        manual.state = state.acceptsKeyboardOrPaste ? .on : .off
        manual.isEnabled = activeRunIsLive && state.serviceAvailable
        status.stringValue = error.localizedDescription
      }
    }
  }
  @objc private func resumeAutomation() {
    state.confirmResume()
    resume.isEnabled = false
    sendIntent("resume") { [weak self] in
      guard let self, currentPrimaryRunAction != nil else { return }
      primaryRunAction.isHidden = false
      primaryRunAction.isEnabled = true
    }
    status.stringValue = state.manualAccessibilityLabel
  }

  private func suspendPrimaryRunActionForManualInput() {
    guard currentPrimaryRunAction != nil else { return }
    primaryRunAction.isHidden = false
    primaryRunAction.isEnabled = false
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
    guard state.serviceAvailable, !observationInFlight else { return }
    if Date().timeIntervalSince(lastCatalogRefresh) >= 2 {
      refreshCatalogNow()
    }
    observationInFlight = true
    bridge.request(["type": "live_runs"]) { [weak self] result in
      guard let self else { return }
      if case .success(let value) = result { state.setLiveRuns(value as? [String] ?? []) }
      guard let runID = activeRunID else {
        observationInFlight = false
        return
      }
      bridge.request(["type": "live_output", "run_id": runID]) { [weak self] output in
        guard let self else { return }
        if activeRunID == runID, case .success(let value) = output {
          let batch = dictionary(value)
          if let encoded = batch["bytes_base64"] as? String,
            let data = Data(base64Encoded: encoded), !data.isEmpty
          {
            terminal.feed(byteArray: Array(data)[...])
          }
          if batch["older_bytes_dropped_from_live_view"] as? Bool == true {
            status.stringValue = "Live view bounded: older bytes dropped; capture history retained"
          }
        }
        bridge.request(["type": "run_snapshot", "run_id": runID]) { [weak self] snapshot in
          guard let self else { return }
          observationInFlight = false
          if activeRunID == runID, case .success(let value) = snapshot {
            renderRunState(dictionary(value))
          }
        }
      }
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
    updateCachedRunLifecycle(runID: string(run, "id"), lifecycle: lifecycle)
    let advancement = string(run, "advancement")
    let capture = string(run, "capture_state")
    let incomplete = capture == "failed" || capture == "incomplete"
    state.setCaptureState(capture, incomplete: incomplete)
    historyLabel.stringValue =
      "run=\(OperatorDisplayFormat.identifier(string(run, "id")).prefix(8)) state=\(lifecycle)/\(advancement) attempts=\(attempts.count) manual-intervals=\(intervals.count) · \(state.captureLabel)"
    activeRunIsLive = lifecycle != "finished" && lifecycle != "interrupted"
    manual.isEnabled = activeRunIsLive && state.serviceAvailable && !manualIntentInFlight
    let readiness = string(run, "controller_readiness")
    let attemptRunning = attempts.contains { string($0, "lifecycle") == "running" }
    let manualEnabled = run["manual_enabled"] as? Bool == true
    let manualResumeRequired = advancement == "paused_manual" && !manualEnabled
    state.synchronizeManualInput(
      enabled: manualEnabled, resumeRequired: manualResumeRequired)
    manual.state = manualEnabled ? .on : .off
    manual.setAccessibilityValue(state.manualAccessibilityLabel)
    resume.isEnabled = manualResumeRequired
    renderRunActions(
      RunActionAvailability(
        lifecycle: lifecycle, advancement: advancement, readiness: readiness,
        attemptRunning: attemptRunning, manualEnabled: manualEnabled))
    if terminalAutoRevealState.shouldReveal(
      runID: string(run, "id"), isLive: activeRunIsLive)
    {
      showTerminalRestoringSize()
    }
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

  private func presentEnvironmentForm(
    title: String, defaultName: String = "", descriptors: [[String: Any]] = [],
    editing: Bool = false, completion: @escaping ((String, [[String: Any]])?) -> Void
  ) {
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
    func present() {
      alert.beginSheetModal(for: window) { [weak self] response in
        guard let self else { return }
        guard response == .alertFirstButtonReturn else {
          completion(nil)
          return
        }
        if let message = editor.validationMessage {
          let invalid = NSAlert()
          invalid.alertStyle = .warning
          invalid.messageText = "Environment cannot be saved"
          invalid.informativeText = message
          invalid.beginSheetModal(for: window) { _ in present() }
          return
        }
        completion(
          (
            editor.environmentName.stringValue.trimmingCharacters(in: .whitespacesAndNewlines),
            editor.payload
          ))
      }
    }
    present()
  }

  @objc private func createEnvironment() {
    guard projectPopup.indexOfSelectedItem >= 0 else { return }
    let projectID = string(projects[projectPopup.indexOfSelectedItem], "id")
    presentEnvironmentForm(title: "New environment") { [weak self] form in
      guard let self, let form else { return }
      request([
        "type": "create_environment", "project_id": projectID, "name": form.0, "entries": form.1,
      ]) { [weak self] _ in self?.loadEnvironments(projectID) }
    }
  }
  @objc private func editEnvironment() {
    guard environmentPopup.indexOfSelectedItem >= 0, projectPopup.indexOfSelectedItem >= 0 else {
      return
    }
    let item = environments[environmentPopup.indexOfSelectedItem]
    let environment = dictionary(item["environment"] as Any)
    let environmentID = string(environment, "id")
    let projectID = string(projects[projectPopup.indexOfSelectedItem], "id")
    presentEnvironmentForm(
      title: "New environment revision", defaultName: string(environment, "name"),
      descriptors: dictionaries(item["variables"] as Any), editing: true
    ) { [weak self] form in
      guard let self, let form else { return }
      request([
        "type": "edit_environment", "environment_id": environmentID, "entries": form.1,
      ]) { [weak self] _ in
        self?.loadEnvironments(projectID, selecting: environmentID)
      }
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
    alert.window.initialFirstResponder = name
    alert.beginSheetModal(for: window) { [weak self] response in
      guard let self, response == .alertFirstButtonReturn else { return }
      self.request([
        "type": "duplicate_environment", "environment_id": string(environment, "id"),
        "name": name.stringValue,
      ]) { [weak self] _ in
        guard let self, projectPopup.indexOfSelectedItem >= 0 else { return }
        loadEnvironments(string(projects[projectPopup.indexOfSelectedItem], "id"))
      }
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
      alert.beginSheetModal(for: self.window) { [weak self] response in
        guard let self, response == .alertFirstButtonReturn else { return }
        self.request([
          "type": "confirm_delete_environment",
          "confirmation_token": string(plan, "confirmation_token"),
        ]) { _ in
          guard self.projectPopup.indexOfSelectedItem >= 0 else { return }
          self.loadEnvironments(string(self.projects[self.projectPopup.indexOfSelectedItem], "id"))
        }
      }
    }
  }

  private func setActionControlsEnabled(_ enabled: Bool) {
    for control in window.contentView?.subviewsRecursive.compactMap({ $0 as? NSControl }) ?? [] {
      control.isEnabled = enabled
    }
    if enabled {
      updateMarkReviewedButton()
    } else {
      markReviewedButton.isEnabled = false
    }
  }

  func numberOfRows(in tableView: NSTableView) -> Int { steps.count }
  func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView?
  {
    let cell = NSTextField(labelWithString: "")
    cell.translatesAutoresizingMaskIntoConstraints = false
    cell.lineBreakMode = .byTruncatingMiddle
    let step = steps[row]
    cell.stringValue = "\(row + 1). \(string(step, "step_id"))"
    cell.maximumNumberOfLines = 1
    cell.setAccessibilityLabel("Step \(row + 1), \(string(step, "step_id"))")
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
    guard let table = notification.object as? NSTableView else { return }
    if table === stepsTable { updateApprovalControls() }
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
    if endingRunsBeforeClose { return false }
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
      "The supervised service can keep approved runs alive after this window closes. Choose whether to leave them running or request cancellation."
    alert.addButton(withTitle: "Keep Open")
    alert.addButton(withTitle: "Quit; Keep Runs Running")
    alert.addButton(withTitle: "Request Cancellation and Quit")
    let choice = alert.runModal()
    if choice == .alertSecondButtonReturn {
      settingsWindow?.close()
      bridge.stop()
      return true
    }
    guard choice == .alertThirdButtonReturn else { return false }
    endingRunsBeforeClose = true
    var remaining = knownLiveRuns.count
    var failure: String?
    for runID in knownLiveRuns {
      bridge.request(["type": "intent", "run_id": runID, "action": "cancel"]) {
        [weak self] result in
        guard let self else { return }
        if case .failure(let error) = result { failure = error.localizedDescription }
        remaining -= 1
        guard remaining == 0 else { return }
        endingRunsBeforeClose = false
        if let failure {
          status.stringValue = "Cancellation was not confirmed: \(failure)"
        } else {
          closingAfterEndingRuns = true
          window.performClose(nil)
        }
      }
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
