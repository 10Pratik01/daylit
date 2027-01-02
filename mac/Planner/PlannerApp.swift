import SwiftUI
import UserNotifications

#if os(macOS)
@main
struct PlannerApp: App {
    @State private var model = AppModel()
    @State private var tab: Tab = {
        #if DEBUG
        // PLANNER_TAB=week opens a tab at launch (screenshots of a test profile)
        if let v = ProcessInfo.processInfo.environment["PLANNER_TAB"], let t = Tab.allCases.first(where: { "\($0)" == v }) { return t }
        #endif
        return .today
    }()

    private let alarmDelegate = AlarmDelegate()

    var body: some Scene {
        WindowGroup("Daylit") {
            RootView(tab: $tab)
                .onAppear {
                    alarmDelegate.model = model
                    UNUserNotificationCenter.current().delegate = alarmDelegate
                    model.onSettled = { Alarms.sync($0) }
                    Alarms.sync(model)
                }
                .environment(model)
                .environment(\.theme, model.theme)
                .frame(minWidth: 980, minHeight: 680)
                .preferredColorScheme(model.theme.isLight ? .light : .dark)
                .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
                    model.now = Date()
                    model.reloadFromDisk()
                }
                .onReceive(NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)) { _ in
                    model.saveNow()
                }
                .onOpenURL { url in
                    // planner://today etc. — used by widgets
                    if let t = Tab(rawValue: url.host() ?? "") { tab = t }
                }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1380, height: 900)
        .commands {
            CommandGroup(after: .sidebar) {
                ForEach(Array(Tab.allCases.enumerated()), id: \.element) { i, t in
                    Button(t.title(model.data.planYear)) { tab = t }
                        .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: .command)
                }
            }
        }
    }
}

#endif

enum Tab: String, CaseIterable {
    case today, week, habits, year, notes, me
    func title(_ year: Int) -> String {
        switch self { case .today: "Today"; case .week: "Week"; case .habits: "Habits"; case .year: String(year); case .notes: "Notes"; case .me: "Me" }
    }
    var icon: String {
        switch self {
        case .today: "sun.max"; case .week: "calendar"; case .habits: "checkmark.square"; case .year: "target"; case .notes: "doc.text"; case .me: "person"
        }
    }
}

struct RootView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @Binding var tab: Tab

    var body: some View {
        VStack(spacing: 0) {
            Header(tab: $tab)
                .padding(.horizontal, 22).padding(.top, 30).padding(.bottom, 14)
            Group {
                switch tab {
                case .today: TodayView()
                case .week: WeekView()
                case .habits: HabitsView()
                case .year: YearView()
                case .notes: NotesView()
                case .me: MeView()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .background(Backdrop())
        .foregroundStyle(t.text)
        .tint(t.accent)
        .ignoresSafeArea()
    }
}

struct Backdrop: View {
    @Environment(\.theme) private var t
    var body: some View {
        ZStack {
            t.bg
            RadialGradient(colors: [t.accent.opacity(t.isLight ? 0.18 : 0.32), .clear], center: .topLeading, startRadius: 0, endRadius: 900)
            RadialGradient(colors: [t.accent.opacity(t.isLight ? 0.08 : 0.14), .clear], center: .bottomTrailing, startRadius: 0, endRadius: 700)
        }
        .ignoresSafeArea()
    }
}

struct Header: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @Binding var tab: Tab
    @Namespace private var pill

    var body: some View {
        HStack(spacing: 16) {
            HStack(spacing: 10) {
                Image(systemName: "sparkle")
                    .font(.system(size: 15, weight: .black))
                    .foregroundStyle(t.onAccent)
                    .frame(width: 32, height: 32)
                    .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(t.accent))
                    .shadow(color: t.accent.opacity(0.6), radius: 10)
                Text("DAYLIT").font(Fonts.display(22)).tracking(0.5)
            }
            Spacer()
            HStack(spacing: 2) {
                ForEach(Tab.allCases, id: \.self) { item in
                    Button { withAnimation(.snappy(duration: 0.25)) { tab = item } } label: {
                        HStack(spacing: 6) {
                            Image(systemName: item.icon).font(.system(size: 11, weight: .semibold))
                            Text(item.title(model.data.planYear)).font(Fonts.body(12, .semibold))
                            if item == .week, model.data.hasCollision(inWeekOf: model.today) {
                                Image(systemName: "exclamationmark.triangle.fill").font(.system(size: 10, weight: .bold)).foregroundStyle(.red)
                                    .accessibilityLabel("Collisions this week")
                            }
                        }
                        .foregroundStyle(tab == item ? (t.isLight ? Color.white : Color.black) : t.text.opacity(0.75))
                        .padding(.horizontal, 14).padding(.vertical, 8)
                        .background {
                            if tab == item {
                                Capsule().fill(t.isLight ? Color.black : Color.white).matchedGeometryEffect(id: "pill", in: pill)
                            }
                        }
                        .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(4)
            .background(Capsule().fill(t.surface.opacity(0.7)))
            .overlay(Capsule().strokeBorder(t.stroke))
            Spacer()
            HStack(spacing: 12) {
                if model.device.syncEnabled {
                    Image(systemName: model.syncStatus == "Synced" ? "checkmark.icloud" : "icloud")
                        .foregroundStyle(t.muted).help(model.syncStatus)
                }
                VStack(alignment: .trailing, spacing: 1) {
                    Text(model.now, format: .dateTime.hour().minute()).font(Fonts.label(12)).foregroundStyle(t.text)
                    Text(model.now, format: .dateTime.weekday(.abbreviated).month(.abbreviated).day()).font(Fonts.label(10)).foregroundStyle(t.muted)
                }
                ThemeMenu()
            }
        }
    }
}

struct ThemeMenu: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        Menu {
            ForEach(Themes.presets) { p in
                Button { model.updateLook { $0.themeId = p.id } } label: {
                    Label(p.name, systemImage: model.lookPrefs.themeId == p.id ? "checkmark" : "circle.fill")
                }
            }
        } label: {
            Image(systemName: "paintpalette").font(.system(size: 13, weight: .semibold))
                .frame(width: 32, height: 32)
                .background(Circle().fill(t.surface.opacity(0.8)))
                .overlay(Circle().strokeBorder(t.stroke))
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden)
        .fixedSize()
        .help("Theme")
    }
}
