import SwiftUI
#if os(macOS)
import AppKit
#endif
import UniformTypeIdentifiers
#if os(iOS)
import UIKit
#endif
import UniformTypeIdentifiers

struct MeView: View {
    var body: some View {
        GeometryReader { geo in
            ScrollView {
                Masonry(columns: geo.size.width > 1100 ? 3 : geo.size.width > 600 ? 2 : 1) {
                    ProfileSection()
                    LookSection()
                    EnvironmentSection()
                    AssistantSection()
                    LayoutSection()
                    GoalsPrefsSection()
                    TrackersSection()
                    BackupSection()
                    #if os(macOS)
                    WidgetsHelpSection()   // iPhone widgets need an App Group (a paid developer team)
                    #endif
                }
                .padding(.horizontal, sidePadding).padding(.bottom, 28)
            }
            .scrollIndicators(.never)
        }
    }
}

private struct Row<Content: View>: View {
    @Environment(\.theme) private var t
    let label: String
    @ViewBuilder var content: Content
    var body: some View {
        HStack {
            Text(label).font(Fonts.body(13)).foregroundStyle(t.text.opacity(0.85))
            Spacer()
            content
        }
    }
}

struct ProfileSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        Card(title: "You", icon: "person.fill") {
            Text("Your name shows in the greeting.").font(Fonts.body(11)).foregroundStyle(t.muted)
            InlineField(placeholder: "Your name", value: model.data.profile.name, font: Fonts.display(34)) { v in
                model.updateProfile { $0.name = v }
            }
        }
    }
}

struct LookSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let p = model.lookPrefs
        Card(title: "Look", icon: "paintpalette.fill", trailing: { Text("8 looks + custom") }) {
            Toggle(isOn: Binding(get: { model.device.look != nil }, set: { model.setOwnLook($0) })) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Use a different look on this \(deviceWord)").font(Fonts.body(13, .semibold))
                    Text(model.device.look != nil ? "Changes here stay on this \(deviceWord). Your other devices keep their own look."
                                                  : "Off: every signed-in device shares the same look.")
                        .font(Fonts.body(11)).foregroundStyle(t.muted)
                }
            }
            .toggleStyle(.switch).tint(t.accent)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4), spacing: 8) {
                ForEach(Themes.presets) { preset in
                    Button { model.updateLook { $0.themeId = preset.id } } label: {
                        VStack(spacing: 5) {
                            ZStack(alignment: .bottomTrailing) {
                                RoundedRectangle(cornerRadius: 9).fill(Color(hex: preset.colors.bg))
                                RoundedRectangle(cornerRadius: 5).fill(Color(hex: preset.colors.surface)).padding(6).padding(.trailing, 14)
                                Circle().fill(Color(hex: preset.colors.accent)).frame(width: 12, height: 12).padding(6)
                            }
                            .frame(height: 44)
                            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(p.themeId == preset.id ? t.accent : t.stroke, lineWidth: p.themeId == preset.id ? 2 : 1))
                            Text(preset.name).font(Fonts.body(10, .semibold)).foregroundStyle(p.themeId == preset.id ? t.text : t.muted)
                        }
                    }
                    .buttonStyle(.plain)
                }
            }
            Divider().overlay(t.stroke)
            let c = Themes.colors(p)
            Text("CUSTOM COLORS").font(Fonts.label(9)).tracking(1.5).foregroundStyle(t.muted)
            HStack(spacing: 14) {
                colorPicker("Background", c.bg) { $0.bg = $1 }
                colorPicker("Cards", c.surface) { $0.surface = $1 }
                colorPicker("Text", c.text) { $0.text = $1 }
                colorPicker("Accent", c.accent) { $0.accent = $1 }
            }
            Row(label: "Glass") {
                Slider(value: Binding(get: { p.glass }, set: { v in model.updateLook { $0.glass = v } }), in: 0...0.25).frame(width: 160)
            }
            Row(label: "Corners") {
                Slider(value: Binding(get: { p.corner }, set: { v in model.updateLook { $0.corner = v } }), in: 4...32).frame(width: 160)
            }
        }
    }

    /// Editing any color switches to the "custom" look, starting from the current colors.
    func colorPicker(_ label: String, _ hex: String, _ set: @escaping (inout ThemeColors, String) -> Void) -> some View {
        VStack(spacing: 4) {
            ColorPicker("", selection: Binding(get: { Color(hex: hex) }, set: { color in
                model.updateLook { p in
                    var c = Themes.colors(p)
                    set(&c, color.hex)
                    p.custom = c; p.themeId = "custom"
                }
            }), supportsOpacity: false).labelsHidden()
            Text(label).font(Fonts.body(10)).foregroundStyle(t.muted)
        }
    }
}

struct LayoutSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let order = Cards.ordered(model.data)
        let hidden = Set(model.data.prefs.hiddenCards)
        Card(title: "Today layout", icon: "square.grid.2x2.fill", trailing: { Text("show · hide · Arrange on Today") }) {
            ForEach(Array(order.enumerated()), id: \.element) { i, id in
                HStack(spacing: 8) {
                    Toggle("", isOn: Binding(get: { !hidden.contains(id) }, set: { on in
                        model.updatePrefs { p in
                            p.hiddenCards.removeAll { $0 == id }
                            if !on { p.hiddenCards.append(id) }
                        }
                    }))
                    .toggleStyle(.switch).controlSize(.mini).labelsHidden()
                    Text(name(id)).font(Fonts.body(12, .medium)).foregroundStyle(hidden.contains(id) ? t.muted : t.text)
                    Spacer()
                    Button { move(order, i, -1) } label: { Image(systemName: "chevron.up") }.buttonStyle(.plain).disabled(i == 0)
                        .accessibilityLabel("Move \(name(id)) up")
                    Button { move(order, i, 1) } label: { Image(systemName: "chevron.down") }.buttonStyle(.plain).disabled(i == order.count - 1)
                        .accessibilityLabel("Move \(name(id)) down")
                }
                .font(.system(size: 10, weight: .bold))
                .foregroundStyle(t.muted)
            }
            Button("Reset layout") { model.updatePrefs { Cards.resetLayout(&$0) } }
                .buttonStyle(.plain).font(Fonts.body(11)).foregroundStyle(t.accent)
        }
    }

    func name(_ id: String) -> String { Cards.name(id, model.data) }

    func move(_ order: [String], _ i: Int, _ delta: Int) {
        var o = order
        o.swapAt(i, i + delta)
        model.updatePrefs { $0.cardOrder = o }
    }
}

struct GoalsPrefsSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let p = model.data.prefs
        Card(title: "Daily goals", icon: "target") {
            Row(label: "Water") { Stepper("\(p.waterGoal) glasses", value: Binding(get: { p.waterGoal }, set: { v in model.updatePrefs { $0.waterGoal = v } }), in: 1...20) }
            Row(label: "Sleep") { Stepper(String(format: "%.1f h", p.sleepGoal), value: Binding(get: { p.sleepGoal }, set: { v in model.updatePrefs { $0.sleepGoal = v } }), in: 4...12, step: 0.5) }
            Row(label: "Move") { Stepper("\(p.moveGoal) min", value: Binding(get: { p.moveGoal }, set: { v in model.updatePrefs { $0.moveGoal = v } }), in: 5...240, step: 5) }
            Row(label: "Reading") { Stepper("\(p.readingGoal) pages", value: Binding(get: { p.readingGoal }, set: { v in model.updatePrefs { $0.readingGoal = v } }), in: 1...200) }
            Row(label: "Plan year") {
                let current = DateKey.cal.component(.year, from: model.now)
                Picker("", selection: Binding(get: { p.planYear ?? 0 }, set: { v in model.updatePrefs { $0.planYear = v == 0 ? nil : v } })) {
                    Text("Automatic").tag(0)
                    ForEach((current - 1)...(current + 2), id: \.self) { Text(String($0)).tag($0) }
                }
                .labelsHidden().frame(width: 130)
            }
        }
        .font(Fonts.body(12))
    }
}

struct TrackersSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var editing: Tracker?
    var body: some View {
        Card(title: "Custom cards", icon: "plus.square.on.square") {
            Text("Make your own: e.g. a weekly checklist with two items, a daily counter, a monthly number.")
                .font(Fonts.body(11)).foregroundStyle(t.muted)
            ForEach(model.data.liveTrackers) { tr in
                HStack {
                    Text(tr.name).font(Fonts.body(13, .semibold))
                    Text("\(tr.kind.rawValue) · \(tr.period == .day ? "daily" : tr.period.rawValue + "ly")").font(Fonts.body(11)).foregroundStyle(t.muted)
                    Spacer()
                    Button("Edit") { editing = tr }.buttonStyle(.plain).font(Fonts.body(11)).foregroundStyle(t.accent)
                }
            }
            AccentButton(title: "New custom card", icon: "plus") { editing = Tracker() }
        }
        .sheet(item: $editing) { TrackerEditor(tracker: $0) }
    }
}

struct EnvironmentSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var username = ""
    @State private var password = ""
    @State private var error = ""
    @State private var busy = false

    var body: some View {
        let dev = model.device
        let signedIn = !dev.username.isEmpty
        Card(title: "Account & sync", icon: "arrow.triangle.2.circlepath.circle.fill") {
            Picker("", selection: Binding(get: { dev.mode }, set: { model.setMode($0) })) {
                Text("Separate").tag(DeviceSettings.Mode.separate)
                Text("Combined").tag(DeviceSettings.Mode.combined)
            }
            .pickerStyle(.segmented).labelsHidden()
            Text(dev.mode == .separate
                 ? "This \(deviceWord) has its own planner (“\(model.device.env)”). The website can show it on its own."
                 : "This \(deviceWord) shares one planner with your other devices and the website (“combined”), stored in your account's database.")
                .font(Fonts.body(11)).foregroundStyle(t.muted)
            Divider().overlay(t.stroke)
            if signedIn {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Account name").font(Fonts.body(10)).foregroundStyle(t.muted)
                        InlineField(placeholder: "Account name", value: dev.displayName, font: Fonts.body(16, .semibold)) { v in
                            Task { do { try await model.sync.setAccountName(v); error = "" } catch { self.error = error.localizedDescription } }
                        }
                        Text("@\(dev.username)").font(Fonts.label(10)).foregroundStyle(t.muted)
                    }
                    Spacer()
                    Button("Sign out") { model.sync.signOut() }.buttonStyle(.plain).font(Fonts.body(12, .semibold)).foregroundStyle(t.muted)
                }
                HStack {
                    AccentButton(title: "Sync now", icon: "arrow.clockwise") { model.sync.syncNow() }
                    Spacer()
                    VStack(alignment: .trailing, spacing: 2) {
                        Text(model.syncStatus).font(Fonts.body(11)).foregroundStyle(t.text.opacity(0.8))
                        if let last = dev.lastSync {
                            Text("Last sync ") .font(Fonts.body(10)).foregroundStyle(t.muted)
                            + Text(Date(timeIntervalSince1970: Double(last) / 1000), style: .relative).font(Fonts.body(10)).foregroundStyle(t.muted)
                        }
                    }
                }
                Text("Works offline: changes are kept on this \(deviceWord) and sent when you're back online.").font(Fonts.body(10)).foregroundStyle(t.muted)
            } else {
                Text("Sign in to sync. Create your account on the website first.").font(Fonts.body(11)).foregroundStyle(t.muted)
                TextField("Username", text: $username).textFieldStyle(.roundedBorder).textContentType(.username)
                SecureField("Password", text: $password).textFieldStyle(.roundedBorder).textContentType(.password)
                    .onSubmit(signIn)
                HStack {
                    AccentButton(title: busy ? "Signing in…" : "Sign in", icon: "person.crop.circle.badge.checkmark", action: signIn)
                        .disabled(busy || username.isEmpty || password.isEmpty)
                    Spacer()
                    Text("Off: everything stays on this \(deviceWord).").font(Fonts.body(10)).foregroundStyle(t.muted)
                }
            }
            if !error.isEmpty { Text(error).font(Fonts.body(11)).foregroundStyle(.red) }
        }
    }

    func signIn() {
        guard !busy else { return }
        busy = true; error = ""
        Task {
            defer { busy = false }
            do { try await model.sync.signIn(username: username, password: password); password = "" }
            catch { self.error = error.localizedDescription }
        }
    }
}

struct BackupSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var pending: PlannerData?
    @State private var message = ""
    @State private var confirmReset = false
    @State private var exporting = false
    @State private var importing = false

    var body: some View {
        Card(title: "Backup", icon: "externaldrive.fill") {
            Text("Everything is saved on this device. Save a backup file whenever you like.").font(Fonts.body(11)).foregroundStyle(t.muted)
            HStack(spacing: 8) {
                AccentButton(title: "Save backup", icon: "square.and.arrow.down") { export() }
                AccentButton(title: "Restore…", icon: "square.and.arrow.up", filled: false) { pick() }
            }
            if !message.isEmpty { Text(message).font(Fonts.body(11)).foregroundStyle(t.accent) }
            Button("Erase everything in this environment…") { confirmReset = true }
                .buttonStyle(.plain).font(Fonts.body(11)).foregroundStyle(.red.opacity(0.8))
        }
        #if os(iOS)
        .fileExporter(isPresented: $exporting, document: BackupFile(data: (try? model.data.encoded(pretty: true)) ?? Data()),
                      contentType: .json, defaultFilename: "planner-backup-\(model.today).json") { r in
            if case .success(let url) = r { message = "Saved \(url.lastPathComponent)." }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { r in
            guard case .success(let url) = r else { return }
            let open = url.startAccessingSecurityScopedResource(); defer { if open { url.stopAccessingSecurityScopedResource() } }
            do { pending = try PlannerData.load(from: Data(contentsOf: url)) } catch { message = "That file isn't a planner backup." }
        }
        #endif
        .confirmationDialog("Restore this backup?", isPresented: Binding(get: { pending != nil }, set: { if !$0 { pending = nil } })) {
            Button("Merge with what's here") {
                if let p = pending { model.mutate { $0 = Merge.data($0, p) }; message = "Backup merged." }
            }
            Button("Replace everything", role: .destructive) {
                if let p = pending { model.replaceAll(with: p); message = "Backup restored." }
            }
        } message: { Text("Merge keeps the newest version of each item. Replace overwrites this environment.") }
        .confirmationDialog("Erase everything in “\(model.device.env)”?", isPresented: $confirmReset) {
            Button("Erase", role: .destructive) { model.replaceAll(with: Seed.initial()); message = "Erased." }
        } message: { Text("This can't be undone unless you saved a backup.") }
    }

    #if os(macOS)
    func export() {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.json]
        panel.nameFieldStringValue = "planner-backup-\(model.today).json"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do { try model.data.encoded(pretty: true).write(to: url, options: .atomic); message = "Saved \(url.lastPathComponent)." }
        catch { message = "Could not save: \(error.localizedDescription)" }
    }

    func pick() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do { pending = try PlannerData.load(from: Data(contentsOf: url)) }
        catch { message = "That file isn't a planner backup." }
    }
    #else
    func export() { exporting = true }
    func pick() { importing = true }
    #endif
}

struct WidgetsHelpSection: View {
    @Environment(\.theme) private var t
    var body: some View {
        Card(title: "Widgets", icon: "rectangle.3.group.fill") {
            Text("Right-click the desktop → Edit Widgets → search “Daylit”. Today, Water, Habits and Up next are available; Water and Habits work right from the widget.")
                .font(Fonts.body(12)).foregroundStyle(t.text.opacity(0.8))
        }
    }
}

#if os(iOS)
/// A backup as a document for the iPhone's Save to Files sheet.
struct BackupFile: FileDocument {
    static var readableContentTypes: [UTType] { [.json] }
    var data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}
#endif

/// What to call this device in sentences ("this Mac", "this iPhone").
#if os(iOS)
let deviceWord = UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone"
#else
let deviceWord = "Mac"
#endif
